//! Plays archive sounds or the background music, out loud or offline to a WAV file.
//!
//! ```text
//! cargo run -p park-audio --features cpal --example play -- 20010 20023
//! cargo run -p park-audio --features cpal --example play -- --music --seconds 20
//! cargo run -p park-audio --features cpal --example play -- --archive rizzo --voice 28102
//! cargo run -p park-audio --features cpal --example play -- --wav out.wav 20001 --loop --seconds 3
//! cargo run -p park-audio --features cpal --example play -- --list
//! ```
//!
//! Sounds are addressed like the game does: group ID + entry index (`SOUNDZ.SPD` 4003 is
//! group 4000, entry 3). Several sounds play one after another, or all at once with
//! `--together`.

use std::fs::File;
use std::io::{self, Write};
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use clap::{Parser, ValueEnum};
use park_audio::{
    Audio, Config, CpalOutput, DwdStream, Looping, Offline, PlayParams, SoundBank, Volume, wav,
};
use park_formats::game_dir::{ArchiveName, GameDir};
use park_formats::spd::{Archive, ResourceType};

#[derive(Debug, Clone, Copy, ValueEnum)]
enum ArchiveArg {
    Soundz,
    Rizzo,
    Main,
    Pda,
}

#[derive(Debug, Parser)]
#[expect(clippy::struct_excessive_bools, reason = "command-line flags")]
#[command(about = "Play SimPark sounds or music")]
struct Args {
    /// Sound numbers (group ID + entry index).
    sounds: Vec<u32>,
    /// The game directory (default: `$SIMPARK_DIR`, then `./SIMPARK`).
    #[arg(long)]
    game_dir: Option<PathBuf>,
    #[arg(long, value_enum, default_value = "soundz")]
    archive: ArchiveArg,
    /// Rizzo's voice lines (type 10) instead of type-5 sounds.
    #[arg(long)]
    voice: bool,
    /// Play the background music (`BACKGND.DWD`), looping.
    #[arg(long)]
    music: bool,
    /// List the archive's sound numbers and lengths.
    #[arg(long)]
    list: bool,
    /// Loop each sound (stop with --seconds).
    #[arg(long = "loop")]
    looping: bool,
    /// Start all sounds at once instead of one after another.
    #[arg(long)]
    together: bool,
    /// Volume, 0 to 100.
    #[arg(long, default_value_t = 100)]
    volume: u8,
    /// Stop after this long (default: when the sounds end; 10 s for music or loops).
    #[arg(long)]
    seconds: Option<f64>,
    /// Render offline to this WAV file instead of playing.
    #[arg(long)]
    wav: Option<PathBuf>,
    /// Output rate for --wav.
    #[arg(long, default_value_t = 48_000)]
    rate: u32,
}

/// Where the audio goes: the device, or a buffer rendered as time "passes".
enum Sink {
    Live(Box<Audio>, CpalOutput),
    Offline(Box<Offline>, Vec<i16>),
}

impl Sink {
    fn audio(&mut self) -> &mut Audio {
        match self {
            Self::Live(audio, _) => audio,
            Self::Offline(offline, _) => offline.audio(),
        }
    }

    fn rate(&self) -> u32 {
        match self {
            Self::Live(_, output) => output.rate(),
            Self::Offline(offline, _) => offline.rate(),
        }
    }

    /// Lets `ms` milliseconds of audio go by.
    fn advance(&mut self, ms: u32) {
        match self {
            Self::Live(audio, _) => {
                thread::sleep(Duration::from_millis(ms.into()));
                audio.update();
            }
            Self::Offline(offline, out) => {
                let frames = usize::try_from(offline.rate() * ms / 1000).unwrap_or(0);
                out.extend(offline.render(frames));
            }
        }
    }
}

const TICK_MS: u32 = 10;

fn main() -> Result<()> {
    let args = Args::parse();
    let dir = GameDir::locate(args.game_dir.as_deref())?;
    let name = match args.archive {
        ArchiveArg::Soundz => ArchiveName::Sounds,
        ArchiveArg::Rizzo => ArchiveName::Rizzo,
        ArchiveArg::Main => ArchiveName::Main,
        ArchiveArg::Pda => ArchiveName::Pda,
    };
    let kind = if args.voice { ResourceType::RIZZO_VOICE } else { ResourceType::SOUND };
    let path = dir.archive(name).with_context(|| format!("{name:?} archive not found"))?;
    let mut bank = SoundBank::new(Archive::open(&path)?, kind);

    if args.list {
        let mut stdout = io::stdout().lock();
        for number in bank.numbers() {
            match bank.sound(number) {
                Ok(Some(s)) => {
                    writeln!(stdout, "{number}\t{:.2} s\t{} Hz", s.duration(), s.rate())?;
                }
                Ok(None) => {}
                Err(e) => writeln!(stdout, "{number}\terror: {e}")?,
            }
        }
        return Ok(());
    }
    if args.sounds.is_empty() && !args.music {
        bail!("name some sound numbers, or pass --music or --list");
    }

    let config = Config::new(args.rate);
    let mut sink = if args.wav.is_some() {
        Sink::Offline(Box::new(Offline::new(&config, 2)), Vec::new())
    } else {
        let (audio, output) = CpalOutput::open_default(config)?;
        Sink::Live(Box::new(audio), output)
    };
    let rate = sink.rate();
    let limit_ms = args.seconds.or_else(|| (args.music || args.looping).then_some(10.0));
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a time limit")]
    let limit_ms = limit_ms.map(|s| (s.max(0.0) * 1000.0) as u64);

    if args.music {
        let file = dir.resolve("BACKGND.DWD").context("BACKGND.DWD not found")?;
        sink.audio().play_music(Box::new(DwdStream::new(File::open(file)?)?), 0)?;
    }
    let mut params = PlayParams::default().volume(Volume::from_percent(args.volume));
    if args.looping {
        params = params.looping(Looping::Forever);
    }
    let mut queue = args.sounds.iter().copied();
    let mut elapsed: u64 = 0;
    loop {
        let idle = sink.audio().playing() == 0;
        if idle || args.together {
            for number in queue.by_ref() {
                let sound = bank.sound(number)?.with_context(|| format!("no sound {number}"))?;
                sink.audio().play(&sound, params);
                if !args.together {
                    break;
                }
            }
        }
        let busy = sink.audio().playing() > 0 || sink.audio().music_playing();
        if !busy || limit_ms.is_some_and(|limit| elapsed >= limit) {
            break;
        }
        sink.advance(TICK_MS);
        elapsed += u64::from(TICK_MS);
        if let Some(error) = sink.audio().take_music_error() {
            return Err(error).context("reading the music");
        }
    }

    match sink {
        Sink::Live(mut audio, _output) => {
            audio.stop_all(None, 30);
            audio.stop_music(30);
            thread::sleep(Duration::from_millis(60)); // let the fades finish
        }
        Sink::Offline(_, samples) => {
            let path = args.wav.as_deref().unwrap_or_else(|| "out.wav".as_ref());
            wav::save(path, rate, 2, &samples)?;
            let seconds = samples.len() as f64 / 2.0 / f64::from(rate);
            writeln!(io::stdout(), "wrote {} ({seconds:.2} s)", path.display())?;
        }
    }
    Ok(())
}
