//! The command line of `ref-driver`.

use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};

#[derive(Debug, Parser)]
#[command(about, version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Cmd,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum ButtonArg {
    Left,
    Middle,
    Right,
}

#[derive(Debug, Subcommand)]
pub enum Cmd {
    /// Create or refresh the reference install (`$SIMPARK_REF`, default `~/simpark-reference`).
    Setup {
        /// The player's game files [default: `$SIMPARK_DIR`, then `./SIMPARK`]
        #[arg(long)]
        game_dir: Option<PathBuf>,
        /// Display patcher script [default: ~/simpark-research/display-patch/patch_simpark.py]
        #[arg(long)]
        patcher: Option<PathBuf>,
        /// Overwrite the INI (and with it the game's saved options)
        #[arg(long)]
        reset_ini: bool,
    },
    /// Start the game and wait for its window.
    Start {
        /// Run on the real desktop ($DISPLAY) instead of a headless gamescope
        #[arg(long)]
        desktop: bool,
        /// Seconds to wait for the window
        #[arg(long, default_value_t = 60)]
        timeout: u64,
        /// Play sound on the default output (default: a silent null sink)
        #[arg(long)]
        sound: bool,
    },
    /// Stop the game and every Wine process in the reference prefix.
    Stop,
    /// Show whether a session runs, where the game window is, where its sound goes and
    /// whether it has the input focus.
    Status,
    /// Save the 640×480 game screen as PNG [default: shots/<unix time>.png].
    Shot {
        out: Option<PathBuf>,
        /// Draw the mouse pointer into the picture
        #[arg(long)]
        cursor: bool,
    },
    /// Screenshots in quick succession, for animation checks [default out: bursts/<unix ms>/].
    Burst {
        /// Number of frames (at most 500)
        #[arg(long, default_value_t = 8)]
        count: u32,
        /// Frames per second
        #[arg(long, default_value_t = 8.0, conflicts_with = "interval")]
        fps: f64,
        /// Milliseconds between frames (instead of --fps)
        #[arg(long)]
        interval: Option<u64>,
        /// Draw the mouse pointer into each frame
        #[arg(long)]
        cursor: bool,
        /// Output directory
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Click at game coordinates.
    Click {
        x: u16,
        y: u16,
        #[arg(long, value_enum, default_value_t = ButtonArg::Left)]
        button: ButtonArg,
        /// Number of clicks (2 = double click)
        #[arg(long, default_value_t = 1)]
        count: u8,
        /// Keep the button down this many milliseconds
        #[arg(long, default_value_t = 0)]
        hold: u64,
    },
    /// Move the pointer to game coordinates.
    Move { x: u16, y: u16 },
    /// Drag from (x1, y1) to (x2, y2) in small steps, so the game sees every point between.
    Drag {
        x1: u16,
        y1: u16,
        x2: u16,
        y2: u16,
        /// Longest move between two motion events, in pixels
        #[arg(long, default_value_t = 4)]
        step: u16,
        /// Milliseconds to wait after each motion event
        #[arg(long, default_value_t = 20)]
        delay: u64,
        #[arg(long, value_enum, default_value_t = ButtonArg::Left)]
        button: ButtonArg,
    },
    /// Press key chords in turn, e.g. `Return`, `Escape`, `a`, `ctrl+s`.
    Key {
        #[arg(required = true)]
        chords: Vec<String>,
    },
    /// Type ASCII text.
    Type { text: String },
    /// Take the input focus away from the game (as if the player switched to another program).
    FocusOut,
    /// Give the input focus back to the game.
    FocusIn,
    /// Record the game's sound (its sink's monitor) to a 16-bit WAV
    /// [default out: recordings/<unix ms>.wav].
    Record {
        /// Seconds to record [default: until Ctrl+C, or until `record --stop` with
        /// --background]
        #[arg(long)]
        duration: Option<f64>,
        /// Output file
        #[arg(long)]
        out: Option<PathBuf>,
        /// Sample rate (the game plays 22,050 Hz)
        #[arg(long, default_value_t = 22_050)]
        rate: u32,
        /// Channels (the game plays mono)
        #[arg(long, default_value_t = 1)]
        channels: u16,
        /// Record in the background and return at once; end it with `record --stop`
        #[arg(long, conflicts_with = "stop")]
        background: bool,
        /// Stop the background recording
        #[arg(long, conflicts_with_all = ["duration", "out"])]
        stop: bool,
        /// Stop when this file appears (used by --background)
        #[arg(long, hide = true)]
        stop_file: Option<PathBuf>,
    },
    /// Read the date and money from the park view (screen, or a saved PNG).
    Read {
        /// Read this screenshot instead of the live screen
        #[arg(long)]
        image: Option<PathBuf>,
    },
    /// Read the park view's origin from the open park map's magenta rectangle.
    Origin {
        /// Read this screenshot instead of the live screen
        #[arg(long)]
        image: Option<PathBuf>,
        /// The park's size in tiles
        #[arg(long, default_value_t = 128)]
        map_size: u16,
    },
    /// Learn glyph templates from a park-view screen whose date and money texts you know.
    Learn {
        /// Learn from this screenshot instead of the live screen
        #[arg(long)]
        image: Option<PathBuf>,
        /// The date as shown, e.g. "May '00"
        #[arg(long)]
        date: Option<String>,
        /// The money as shown, e.g. "$10,000"
        #[arg(long)]
        money: Option<String>,
        /// Learn from a list of `screenshot|date|money` lines instead (paths relative to it)
        #[arg(long, conflicts_with_all = ["image", "date", "money"])]
        labels: Option<PathBuf>,
    },
    /// For long runs: a screenshot plus the date and money every `--every` seconds, logged as
    /// CSV to `<out>/samples.csv` [default out: samples/<unix ms>/].
    Sample {
        /// Seconds between samples
        #[arg(long, default_value_t = 15.0)]
        every: f64,
        /// Stop after this many samples
        #[arg(long)]
        count: Option<u64>,
        /// Stop after this many seconds [default: run until the game exits or Ctrl+C]
        #[arg(long)]
        duration: Option<f64>,
        /// Keep every screenshot as <out>/NNNNNN.png (default: log only)
        #[arg(long, conflicts_with = "changed_shots")]
        shots: bool,
        /// Watch a region, `name=x,y,w,h` (repeatable): a column `name` counts the pixels that
        /// changed there since the previous sample
        #[arg(long = "region", value_name = "NAME=X,Y,W,H")]
        regions: Vec<ref_driver::region::Region>,
        /// Keep only the first screenshot and those where a watched region changed
        #[arg(long, requires = "regions")]
        changed_shots: bool,
        /// Output directory
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Park > Save… from the park view: opens the computer, saves as `C:\SIMPARK\NAME.prk`,
    /// closes the computer, and prints the file's path once it is written.
    Save {
        /// File name without `.prk` (letters, digits, `_`, `-`; must not exist yet)
        name: String,
        /// The computer is already open
        #[arg(long)]
        in_computer: bool,
        /// Leave the computer open afterwards
        #[arg(long)]
        stay: bool,
        /// Also copy the saved file into this directory
        #[arg(long)]
        copy_to: Option<PathBuf>,
    },
    /// Pick a computer-screen menu item from the park view: fire, kudzu, dump, aliens,
    /// no-disasters, pause, sound-off, background-off, rizzo-off.
    Menu {
        item: String,
        /// The computer is already open
        #[arg(long)]
        in_computer: bool,
        /// Leave the computer open afterwards
        #[arg(long)]
        stay: bool,
    },
    /// Wait a number of milliseconds (handy in scripts).
    Sleep { ms: u64 },
    /// Wait until the screen stops changing for `quiet` ms (or `timeout` ms passes).
    Settle {
        #[arg(long, default_value_t = 500)]
        quiet: u64,
        #[arg(long, default_value_t = 10_000)]
        timeout: u64,
    },
    /// The session's sound guard (started by `start`; not for direct use).
    #[command(hide = true)]
    Guard {
        #[arg(long)]
        sink: String,
        #[arg(long)]
        leader: u32,
        #[arg(long)]
        default_before: Option<String>,
    },
}

impl Cmd {
    /// Whether the command acts on the game, so it goes into `logs/actions.log`.
    pub fn is_action(&self) -> bool {
        matches!(
            self,
            Self::Start { .. }
                | Self::Stop
                | Self::Click { .. }
                | Self::Move { .. }
                | Self::Drag { .. }
                | Self::Key { .. }
                | Self::Type { .. }
                | Self::FocusOut
                | Self::FocusIn
                | Self::Record { .. }
                | Self::Burst { .. }
                | Self::Save { .. }
                | Self::Menu { .. }
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Cmd, clap::Error> {
        Cli::try_parse_from([&["ref-driver"], args].concat()).map(|c| c.command)
    }

    #[test]
    fn drag_options() {
        let Cmd::Drag { x1, y2, step, delay, .. } = parse(&["drag", "1", "2", "3", "4"]).unwrap()
        else {
            panic!("not a drag");
        };
        assert_eq!((x1, y2, step, delay), (1, 4, 4, 20));
        let cmd = parse(&["drag", "1", "2", "3", "4", "--step", "2", "--delay", "35"]).unwrap();
        assert!(matches!(cmd, Cmd::Drag { step: 2, delay: 35, .. }));
        assert!(cmd.is_action());
    }

    #[test]
    fn record_options() {
        let cmd = parse(&["record", "--duration", "2.5"]).unwrap();
        assert!(
            matches!(cmd, Cmd::Record { duration: Some(d), rate: 22_050, channels: 1, background: false, stop: false, .. } if (d - 2.5).abs() < 1e-9)
        );
        parse(&["record", "--background", "--stop"]).unwrap_err();
        parse(&["record", "--stop", "--duration", "1"]).unwrap_err();
        assert!(matches!(parse(&["record", "--stop"]).unwrap(), Cmd::Record { stop: true, .. }));
    }

    #[test]
    fn burst_and_focus() {
        let cmd = parse(&["burst", "--count", "16", "--fps", "8"]).unwrap();
        assert!(matches!(cmd, Cmd::Burst { count: 16, interval: None, .. }));
        parse(&["burst", "--fps", "8", "--interval", "100"]).unwrap_err();
        assert!(matches!(parse(&["focus-out"]).unwrap(), Cmd::FocusOut));
        assert!(matches!(parse(&["focus-in"]).unwrap(), Cmd::FocusIn));
        assert!(!parse(&["status"]).unwrap().is_action());
    }

    #[test]
    fn save_and_menu() {
        let cmd = parse(&["save", "P1", "--stay", "--copy-to", "/tmp/x"]).unwrap();
        assert!(
            matches!(&cmd, Cmd::Save { name, stay: true, in_computer: false, copy_to: Some(_) } if name == "P1")
        );
        assert!(cmd.is_action());
        let cmd = parse(&["menu", "fire", "--in-computer"]).unwrap();
        assert!(
            matches!(&cmd, Cmd::Menu { item, in_computer: true, stay: false } if item == "fire")
        );
        parse(&["save"]).unwrap_err();
    }
}
