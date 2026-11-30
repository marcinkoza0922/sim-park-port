//! Rizzo in the shell with the player's files (task 3G): his videos decode with the sizes,
//! frame counts and transparent backgrounds `rizzo.md` gives, and a headless park shows a
//! peek, a clicked peek's appearance and a dismissal, with the clock stalled meanwhile.
//! Skipped when no game directory is found (`$SIMPARK_DIR`, or `SIMPARK/` at the workspace
//! root).

use std::path::Path;
use std::sync::Arc;

use park_assets::GameData;
use park_formats::game_dir::GameDir;
use park_game::common::{Common, Options};
use park_game::headless::Headless;
use park_game::park::ParkScreen;
use park_game::rizzo::clip::{Clip, TRANSPARENT};
use park_game::rizzo::layout::Video;
use park_game::screen::Screen;
use park_game::shell::Shell;
use park_game::sound::VoiceClip;
use park_platform::Size;
use park_sim::Command;

#[expect(clippy::expect_used, reason = "test helper: failing is the point")]
fn data() -> Option<Arc<GameData>> {
    let workspace_copy = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../SIMPARK");
    let dir = GameDir::locate(None).or_else(|_| GameDir::new(workspace_copy)).ok()?;
    Some(Arc::new(GameData::load(dir).expect("game data loads")))
}

#[expect(clippy::panic, reason = "test helper: failing is the point")]
fn park(h: &Headless) -> &ParkScreen {
    match &h.shell.screen {
        Screen::Park(p) => p,
        other => panic!("expected the park view, got {}", other.name()),
    }
}

#[test]
fn the_videos_have_the_specs_sizes_and_transparent_backgrounds() {
    let Some(data) = data() else {
        eprintln!("skipped: no SimPark files found");
        return;
    };
    let c = Common::new(Arc::clone(&data), None, Options::default());
    for (v, size, frames, frame_ms) in [
        (Video::WaveSide, (80, 156), 24, 125),
        (Video::WaveBottom, (64, 84), 24, 100),
        (Video::HeadPeek, (60, 188), 24, 100),
        (Video::Heave, (196, 84), 5, 100),
        (Video::JumpAway, (364, 380), 8, 100),
        (Video::JumpIn, (192, 312), 3, 100),
        (Video::JumpOut, (192, 312), 3, 100),
        (Video::Body, (192, 312), 16, 0),
        (Video::Head, (96, 64), 15, 0),
        (Video::Pictee, (160, 168), 49, 125),
        (Video::CatchFly, (244, 228), 49, 100),
    ] {
        let path = c.video_path(v.file()).unwrap();
        let clip = Clip::load(&path, &c.palette).unwrap();
        assert_eq!((clip.width, clip.height), size, "{v:?}");
        assert_eq!(clip.len(), frames, "{v:?}");
        if frame_ms > 0 {
            assert_eq!(clip.frame_ms, frame_ms, "{v:?}");
        }
        // The corners are background: the magenta key, transparent.
        let first = &clip.frames[0];
        assert_eq!(first[0], TRANSPARENT, "{v:?}");
        let opaque = first.iter().filter(|&&p| p != TRANSPARENT).count();
        assert!(opaque > 0 && opaque < first.len(), "{v:?}: {opaque}");
    }
}

/// Into the park view (Easy, Semi-Arid), seed 1.
fn start(data: Arc<GameData>) -> Headless {
    let options = Options { seed: Some(1), ..Options::default() };
    let mut h = Headless::new(Shell::new(Common::new(data, None, options)), Size::DEFAULT);
    h.sleep(4_000);
    h.click(212, 185, 40);
    h.type_text("Tess");
    h.click(512, 388, 40);
    h.click(512, 388, 40);
    h.click(515, 385, 40);
    assert_eq!(h.shell.screen.name(), "park");
    h
}

/// Runs the shell 25 ms at a time until `done` holds (at most `limit` ms); the time it took.
fn until(h: &mut Headless, limit: u64, done: impl Fn(&Headless) -> bool) -> u64 {
    let mut t = 0;
    while !done(h) {
        assert!(t < limit, "not within {limit} ms");
        h.sleep(25);
        t += 25;
    }
    t
}

fn peeking(h: &Headless) -> bool {
    park(h).rizzo.peek().is_some()
}

fn voices(h: &Headless) -> Vec<u32> {
    let log = h.shell.common.sounds.voice_log();
    log.iter().filter_map(|v| if let VoiceClip::Rizzo(n) = v { Some(*n) } else { None }).collect()
}

#[test]
fn a_peek_stalls_the_clock_and_a_clicked_one_brings_rizzo() {
    let Some(data) = data() else {
        eprintln!("skipped: no SimPark files found");
        return;
    };
    let mut h = start(data);
    h.sleep(500);
    // Two more evaluations: the third starts the first try at once.
    for _ in 0..2 {
        h.shell.common.apply(Command::Elapsed { ms: 120_000 });
        h.sleep(200);
    }
    until(&mut h, 3_000, peeking);
    let call = *voices(&h).last().unwrap();
    assert!((1000..=1004).contains(&call), "the peek's call: {call}");
    // The clock stands still while it plays.
    let ms = h.shell.common.sim.session().ms;
    let step = h.shell.common.sim.view().calendar;
    h.sleep(1_000);
    assert!(peeking(&h));
    assert_eq!(h.shell.common.sim.session().ms, ms);
    assert_eq!(h.shell.common.sim.view().calendar, step);
    let ((_, _, width, _), frame) = park(&h).rizzo.peek().unwrap();
    assert!(width > 0 && frame >= 8, "frame {frame}");
    // It ends unclicked after 2.2–2.75 s; the sim hears the stall, then the answer.
    let rest = until(&mut h, 3_000, |h| !peeking(h));
    assert!((1_000..=1_800).contains(&rest), "{rest}");
    let cmds = &h.shell.common.commands;
    let n = cmds.len();
    assert!(matches!(cmds[n - 2], Command::Elapsed { ms } if (2_100..=2_800).contains(&ms)));
    assert_eq!(cmds[n - 1], Command::RizzoPeekEnded { clicked: false });
    // The next peek about 6 s after the first; click it.
    let gap = until(&mut h, 6_000, peeking);
    assert!((3_000..=4_200).contains(&gap), "{gap}");
    let ((x, y, width, height), _) = park(&h).rizzo.peek().unwrap();
    h.click(x + width / 2, y + height / 2, 40);
    assert!(h.shell.common.commands.contains(&Command::RizzoPeekEnded { clicked: true }));
    // On the next frame the appearance starts: entry, pause, greeting.
    until(&mut h, 2_000, |h| park(h).rizzo.appearing());
    let ms = h.shell.common.sim.session().ms;
    until(&mut h, 3_000, |h| voices(h).last().is_some_and(|v| (1100..=1103).contains(v)));
    let greeting = *voices(&h).last().unwrap();
    until(&mut h, 1_000, |h| park(h).rizzo.frames().is_some());
    h.sleep(2_000);
    assert_eq!(h.shell.common.sim.session().ms, ms, "no ticks while he speaks");
    // A click dismisses him: the farewell matching the greeting, no exit.
    h.click(320, 300, 40);
    until(&mut h, 3_000, |h| voices(h).last() == Some(&(greeting + 1100)));
    until(&mut h, 4_000, |h| !park(h).rizzo.busy());
    let cmds = &h.shell.common.commands;
    assert_eq!(cmds.last(), Some(&Command::RizzoDone));
    assert!(!voices(&h).iter().any(|v| (1800..=1802).contains(v)), "no exit sound");
}
