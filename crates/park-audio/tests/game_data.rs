//! Plays the player's sounds and music through the offline renderer. Skipped when no game
//! directory is found (`$SIMPARK_DIR`, or `SIMPARK/` at the workspace root).

use std::fs::File;
use std::path::Path;

use park_audio::{Config, DwdStream, EndReason, Offline, PlayParams, Sound, SoundBank};
use park_formats::game_dir::{ArchiveName, GameDir};
use park_formats::spd::{Archive, ResourceType};

fn game_dir() -> Option<GameDir> {
    let workspace_copy = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../SIMPARK");
    GameDir::locate(None).or_else(|_| GameDir::new(workspace_copy)).ok()
}

macro_rules! require_game_dir {
    () => {
        match game_dir() {
            Some(dir) => dir,
            None => {
                eprintln!("skipped: no SimPark files found");
                return;
            }
        }
    };
}

#[expect(clippy::unwrap_used, reason = "test helper: failing is the point")]
fn bank(dir: &GameDir, name: ArchiveName, kind: ResourceType) -> SoundBank {
    let archive = Archive::open(&dir.archive(name).unwrap()).unwrap();
    SoundBank::new(archive, kind)
}

/// Queues every sound of `bank`, keeping all voices busy but never stealing, and checks each
/// plays to its end. Returns the number of sounds and the peak output sample.
#[expect(clippy::unwrap_used, reason = "test helper: failing is the point")]
fn play_all(bank: &mut SoundBank, rate: u32) -> (usize, i16) {
    let mut config = Config::new(rate);
    config.max_voices = 32;
    let mut offline = Offline::new(&config, 2);
    let mut pending = bank.numbers().into_iter();
    let (mut started, mut finished, mut peak) = (0, 0, 0i16);
    loop {
        while offline.audio().playing() < config.max_voices {
            let Some(number) = pending.next() else { break };
            let sound = bank.sound(number).unwrap().unwrap();
            assert_eq!(sound.rate(), park_audio::GAME_RATE, "sound {number}");
            offline.audio().play(&sound, PlayParams::default());
            started += 1;
        }
        if offline.audio().playing() == 0 {
            break;
        }
        let out = offline.render(4096);
        peak = out.iter().fold(peak, |p, &s| p.max(s.saturating_abs()));
        for end in offline.audio().update() {
            assert_eq!(end.reason, EndReason::Finished, "{end:?}");
            finished += 1;
        }
    }
    let stats = offline.audio().stats();
    assert_eq!((stats.stolen(), stats.rejected(), stats.audio_thread_frees()), (0, 0, 0));
    assert_eq!(started, finished);
    (started, peak)
}

#[test]
fn every_sound_in_soundz_plays() {
    let dir = require_game_dir!();
    let mut sounds = bank(&dir, ArchiveName::Sounds, ResourceType::SOUND);
    let (count, peak) = play_all(&mut sounds, 48_000);
    assert_eq!(count, 122);
    assert!(peak > 10_000, "peak {peak}");
}

#[test]
fn every_rizzo_sound_plays() {
    let dir = require_game_dir!();
    for (kind, expected) in [(ResourceType::SOUND, 101), (ResourceType::RIZZO_VOICE, 430)] {
        let mut sounds = bank(&dir, ArchiveName::Rizzo, kind);
        let (count, peak) = play_all(&mut sounds, 22_050);
        assert_eq!(count, expected, "{kind}");
        assert!(peak > 1000, "{kind}: peak {peak}");
    }
}

#[test]
fn interface_sounds_named_in_the_spec_exist() {
    let dir = require_game_dir!();
    let sounds = bank(&dir, ArchiveName::Sounds, ResourceType::SOUND);
    let named = [
        4003, 20001, 20010, 20011, 20013, 20014, 20015, 20022, 20023, 20024, 20025, 20026, 20027,
        20029, 20043, 20044, 20065, 20068, 20069, 20072, 20073, 20074, 20084,
    ];
    for number in named {
        assert!(sounds.bytes(number).is_some(), "sound {number}");
    }
    assert_eq!(sounds.locate(20061).map(|_| sounds.bytes(20061)), Some(None)); // empty slot
}

/// At the game's own rate the mixer is the identity, so the streamed music must match the
/// whole-file decode sample for sample, through the loop seam.
#[test]
fn background_music_streams_exactly() {
    let dir = require_game_dir!();
    let path = dir.resolve("BACKGND.DWD").unwrap();
    let whole = Sound::parse_dwd(&std::fs::read(&path).unwrap()).unwrap();
    let stream = DwdStream::new(File::open(&path).unwrap()).unwrap();
    assert_eq!(stream.frames(), u64::try_from(whole.frames()).unwrap());

    let mut offline = Offline::new(&Config::new(park_audio::GAME_RATE), 1);
    offline.audio().play_music(Box::new(stream), 0).unwrap();
    let out = offline.render(whole.frames() + 5000);
    let (pass, again) = out.split_at(whole.frames());
    assert_eq!(pass, whole.samples());
    assert_eq!(again, &whole.samples()[..5000]);
    assert_eq!(offline.audio().stats().music_underruns(), 0);
}
