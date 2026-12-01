//! A headless run through the menus into the park view with the player's files, checking the
//! screens, the sounds and the commands sent to the sim. Skipped when no game directory is
//! found (`$SIMPARK_DIR`, or `SIMPARK/` at the workspace root).

use std::path::Path;
use std::sync::Arc;

use park_assets::GameData;
use park_formats::game_dir::GameDir;
use park_formats::object_table::Category;
use park_game::common::{Common, Options};
use park_game::headless::Headless;
use park_game::park::Overlay;
use park_game::park::compass::{Dir8, try_step};
use park_game::park::tools::Tool;
use park_game::screen::Screen;
use park_game::shell::Shell;
use park_platform::Size;
use park_sim::{Climate, Command, Difficulty};

#[expect(clippy::expect_used, reason = "test helper: failing is the point")]
fn data() -> Option<Arc<GameData>> {
    let workspace_copy = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../SIMPARK");
    let dir = GameDir::locate(None).or_else(|_| GameDir::new(workspace_copy)).ok()?;
    Some(Arc::new(GameData::load(dir).expect("game data loads")))
}

macro_rules! require_data {
    () => {
        match data() {
            Some(data) => data,
            None => {
                eprintln!("skipped: no SimPark files found");
                return;
            }
        }
    };
}

fn run(data: Arc<GameData>) -> Headless {
    let options = Options { seed: Some(1), ..Options::default() };
    Headless::new(Shell::new(Common::new(data, None, options)), Size::DEFAULT)
}

#[expect(clippy::panic, reason = "test helper: failing is the point")]
fn park(h: &Headless) -> &park_game::park::ParkScreen {
    match &h.shell.screen {
        Screen::Park(p) => p,
        other => panic!("expected the park view, got {}", other.name()),
    }
}

/// From the logo to the park view, as `docs/research/observations/README.md`'s example
/// session does it in the original.
fn into_park(h: &mut Headless) {
    assert_eq!(h.shell.screen.name(), "logo");
    h.sleep(1_900);
    assert_eq!(h.shell.screen.name(), "logo");
    h.sleep(2_000);
    assert_eq!(h.shell.screen.name(), "main-menu");
    h.click(212, 185, 40);
    assert_eq!(h.shell.screen.name(), "name");
    assert!(h.shell.common.sounds.log().is_empty(), "the main menu is silent");
    h.type_text("Tess");
    h.click(323, 263, 40);
    h.click(512, 388, 40);
    assert_eq!(h.shell.screen.name(), "location");
    h.click(330, 200, 40);
    assert_eq!(h.shell.common.setup.climate, Climate::ContinentalWarm);
    h.click(512, 388, 40);
    assert_eq!(h.shell.screen.name(), "map-choice");
    h.click(503, 247, 40);
    h.click(515, 385, 40);
    assert_eq!(h.shell.screen.name(), "park");
}

#[test]
fn menus_into_the_park_view() {
    let data = require_data!();
    let mut h = run(data);
    into_park(&mut h);
    let c = &h.shell.common;
    assert_eq!(
        c.sounds.log(),
        [20072, 20072, 20072, 20072, 20068, 20043, 20073, 20043, 20074, 20043]
    );
    assert_eq!(c.commands[0], Command::NewMap);
    assert_eq!(c.commands[1], Command::NewMap, "New map");
    assert_eq!(
        c.commands[2],
        Command::NewPark {
            name: "Ranger Tess".into(),
            difficulty: Difficulty::Medium,
            climate: Climate::ContinentalWarm
        }
    );
    assert_eq!(c.sim.view().money.0, 10_000);
}

#[test]
fn a_key_during_the_logo_skips_the_intro() {
    let data = require_data!();
    let mut h = run(data);
    h.sleep(500);
    h.type_text("x");
    assert_eq!(h.shell.screen.name(), "title");
    h.click(300, 300, 40);
    h.sleep(3_000);
    assert_eq!(h.shell.screen.name(), "main-menu");
}

#[test]
fn category_tools_strip_and_drag_repeat() {
    let data = require_data!();
    let mut h = run(data);
    into_park(&mut h);
    let before = h.shell.common.commands.len();
    h.click(32, 101, 40);
    let p = park(&h);
    assert_eq!(p.tool, Some(Tool::Category(Category::Tree)));
    let strip = p.strip.as_ref().expect("strip open");
    assert_eq!(strip.page_cards().len(), 10);
    assert!(
        matches!(h.shell.common.commands.get(before), Some(Command::CardsShown(t)) if t.len() == 10)
    );
    // Re-clicking the active category drops the tool and closes the strip.
    h.click(32, 101, 40);
    assert_eq!((park(&h).tool, park(&h).strip.is_some()), (None, false));
    // Page down, then pick the second card of page 2.
    h.click(32, 101, 40);
    h.click(41, 461, 40);
    h.click(63 + 54 + 20, 440, 40);
    let selected = park(&h).strip.as_ref().and_then(|s| s.selected_card()).map(|c| c.object_type);
    assert!(selected.is_some());
    // Plant: a press places, and dragging places once per new tile.
    let start = h.shell.common.commands.len();
    h.drag((300, 250), (460, 250));
    let places: Vec<_> = h.shell.common.commands[start..]
        .iter()
        .filter_map(|c| match c {
            Command::Place { object_type, tile } => Some((*object_type, *tile)),
            _ => None,
        })
        .collect();
    assert!(places.len() >= 3, "{places:?}");
    assert!(places.iter().all(|(t, _)| Some(*t) == selected));
    assert!(places.windows(2).all(|w| w[0].1 != w[1].1), "one per tile");
    // The sim answers: planted (20023, money down) or refused for the ground (20065).
    let log = h.shell.common.sounds.log();
    assert!(log.contains(&20023) || log.contains(&20065), "{log:?}");
    if log.contains(&20023) {
        assert!(h.shell.common.sim.view().money.0 < 10_000);
    }
    // The bulldozer repeats on every move, even within a tile.
    h.click(608, 193, 40);
    assert_eq!(park(&h).tool, Some(Tool::Bulldozer));
    assert!(park(&h).strip.is_none());
    let start = h.shell.common.commands.len();
    h.drag((300, 250), (316, 250));
    let n = h.shell.common.commands[start..]
        .iter()
        .filter(|c| matches!(c, Command::Bulldoze { .. }))
        .count();
    assert!(n >= 3, "{n}");
    let log = h.shell.common.sounds.log();
    assert!(log.contains(&20010) && log.contains(&20013) && log.contains(&20014));
}

#[test]
fn compass_eye_map_window_cheats_and_exit() {
    let data = require_data!();
    let mut h = run(data);
    into_park(&mut h);
    // Hold "down" for one second: one step per 125 ms frame from the first frame after the
    // press (R12), so exactly 8 whatever the phase of the frames.
    let start = park(&h).origin;
    h.click(589, 78, 1_000);
    let mut expected = start;
    for _ in 0..8 {
        if let Some(o) = try_step(expected, Dir8::Down, (128, 128)) {
            expected = o;
        }
    }
    assert_eq!(park(&h).origin, expected, "{start:?}: 8 steps straight down");
    assert!(h.shell.common.sounds.log().contains(&20001), "scroll loop");
    // The eye hides the columns and drops the tool.
    h.click(608, 147, 40);
    h.click(589, 50, 40);
    assert!(park(&h).panels_hidden);
    assert_eq!(park(&h).tool, None);
    h.click(608, 147, 40);
    assert_eq!(park(&h).tool, None, "the tool column is disabled");
    h.click(589, 50, 40);
    assert!(!park(&h).panels_hidden);
    // The map: a click in the diamond moves the view, a click outside closes it.
    h.click(608, 285, 40);
    assert!(matches!(park(&h).overlay, Overlay::Map(_)));
    h.click(320, 215, 40);
    let o = park(&h).origin;
    assert!((50..70).contains(&o.0) && (50..70).contains(&o.1), "{o:?}");
    h.click(10, 300, 40);
    assert!(matches!(park(&h).overlay, Overlay::None));
    assert!(matches!(h.shell.common.commands.last(), Some(Command::SetLayers(_))));
    // Cheat words go to the sim.
    h.type_text("warbucks");
    assert_eq!(h.shell.common.commands.last(), Some(&Command::Cheat("WARBUCKS".into())));
    // Park > Exit in the first week asks "Are you sure", and Yes quits.
    h.send(park_game::input::Input::Move(20, 5));
    h.click(20, 5, 40);
    h.click(28, 166, 40);
    assert!(park(&h).dialog_open());
    h.type_text("y");
    assert!(h.shell.quit_requested());
}

#[test]
fn trace_lines_show_the_date_money_and_events() {
    let data = require_data!();
    let options = Options { seed: Some(1), log_events: true, ..Options::default() };
    let mut h = Headless::new(Shell::new(Common::new(data, None, options)), Size::DEFAULT);
    into_park(&mut h);
    h.run_script("trace here\nsleep 5000\ntrace", Path::new(".")).unwrap();
    let [here, later] = h.trace.as_slice() else { unreachable!("{:?}", h.trace) };
    assert!(
        here.starts_with("here: ") && here.contains(" park  May '00 s17 w1  $10,000"),
        "{here}"
    );
    assert!(here.contains("ParkStarted"), "{here}");
    assert!(later.contains("May '00 s18 w2"), "{later}");
    assert!(later.contains("DateChanged(Calendar { step: 18 })"), "{later}");
    assert!(!later.contains("ParkStarted"), "only new events: {later}");
    // One line per period of shell time.
    h.trace.clear();
    h.trace_every = Some(1_000);
    h.sleep(3_000);
    assert_eq!(h.trace.len(), 3, "{:?}", h.trace);
}

#[test]
fn map_rectangle_hangs_past_the_image_under_the_buttons() {
    let data = require_data!();
    let mut h = run(data);
    into_park(&mut h);
    // The bottom scroll limit, as O3a had it (m4-comparison.md, difference D).
    if let Screen::Park(p) = &mut h.shell.screen {
        p.origin = (119, 129);
    }
    h.click(608, 285, 40);
    let Overlay::Map(m) = &park(&h).overlay else { unreachable!("the map is open") };
    let geom = m.geom;
    let magenta = park_game::ui::colour::MAGENTA;
    let count = |h: &mut Headless, rows: std::ops::Range<i32>, cols: std::ops::Range<i32>| {
        let (fb, _) = h.frame();
        rows.flat_map(|y| cols.clone().map(move |x| (x, y)))
            .filter(|&(x, y)| fb.get(x, y) == Some(magenta))
            .count()
    };
    let (image, panel) = (geom.map, geom.panel);
    assert_eq!(image.bottom(), 375);
    // Both sides go on past the image's last row, over the panel.
    let gap = usize::try_from(geom.button(0).y - image.bottom()).unwrap();
    assert_eq!(count(&mut h, image.bottom()..geom.button(0).y, panel.x..panel.right()), 2 * gap);
    // The layer buttons are drawn over the rest of it: their pixels are the same as with the
    // rectangle in the middle of the map, except where a button is see-through (the panel).
    let buttons = |h: &mut Headless| -> Vec<u8> {
        let (fb, _) = h.frame();
        let b = (0..7).map(|i| geom.button(i));
        b.flat_map(|b| (b.y..b.bottom()).flat_map(move |y| (b.x..b.right()).map(move |x| (x, y))))
            .map(|(x, y)| fb.get(x, y).unwrap())
            .collect()
    };
    let at_corner = buttons(&mut h);
    assert!(at_corner.contains(&magenta), "the corners show through");
    if let Screen::Park(p) = &mut h.shell.screen {
        p.origin = (60, 60);
    }
    let in_middle = buttons(&mut h);
    let panel_colour = park_game::ui::colour::MAP_PANEL;
    for (corner, middle) in at_corner.into_iter().zip(in_middle) {
        assert!(corner == middle || middle == panel_colour, "{corner} over {middle}");
    }
}

fn week_position(h: &Headless) -> (u32, u32) {
    let sim = &h.shell.common.sim;
    (sim.view().calendar.step, sim.tick_in_week())
}

#[test]
fn frames_stop_while_inactive_or_behind_a_message_box() {
    let data = require_data!();
    let mut h = run(data);
    into_park(&mut h);
    h.sleep(1_000);
    // Focus lost: the date, the sim and the compass stand still, and nothing is caught up.
    let before = week_position(&h);
    h.run_script("focus out", Path::new(".")).unwrap();
    let origin = park(&h).origin;
    h.click(589, 78, 2_000);
    h.sleep(10_000);
    assert_eq!(week_position(&h), before, "no ticks in the background");
    assert_eq!(park(&h).origin, origin, "no compass steps either");
    h.run_script("focus in", Path::new(".")).unwrap();
    h.sleep(1_000);
    let after = week_position(&h);
    assert_eq!(after.0, before.0);
    let ran = after.1 - before.1;
    assert!((7..=8).contains(&ran), "one second's ticks, not eleven: {ran}");
    // A message box (Park > Exit) stops them too.
    h.click(20, 5, 40);
    h.click(28, 166, 40);
    assert!(park(&h).dialog_open());
    let held = week_position(&h);
    h.sleep(6_000);
    assert_eq!(week_position(&h), held, "the clock holds behind the box");
}

#[test]
fn music_plays_only_in_the_park_view_and_restarts_on_open() {
    let data = require_data!();
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("flow-music");
    drop(std::fs::remove_dir_all(&dir));
    std::fs::create_dir_all(&dir).unwrap();
    let options = Options { seed: Some(1), save_dir: Some(dir), ..Options::default() };
    let mut h = Headless::new(Shell::new(Common::new(data, None, options)), Size::DEFAULT);
    h.sleep(3_900);
    h.click(212, 185, 40);
    assert_eq!(h.shell.screen.name(), "name");
    assert!(!h.shell.common.sounds.music_playing(), "silent on the setup screens");
    h.click(512, 388, 40);
    h.click(512, 388, 40);
    h.click(515, 385, 40);
    assert_eq!(h.shell.screen.name(), "park");
    let sounds = |h: &Headless| {
        (h.shell.common.sounds.music_playing(), h.shell.common.sounds.music_starts())
    };
    assert_eq!(sounds(&h), (true, 1));
    // Park > Save opens the file picker (Enter saves), then OK dismisses the saved message.
    h.click(20, 5, 40);
    h.click(28, 92, 40);
    assert!(park(&h).file_dialog().is_some(), "save file picker");
    h.type_text("\r");
    assert!(park(&h).dialog_open(), "the saved message");
    h.type_text("\r");
    // Park > Open opens the file picker with the newest save selected (Enter opens it).
    h.click(20, 5, 40);
    h.click(28, 74, 40);
    assert!(park(&h).file_dialog().is_some(), "open file picker");
    h.type_text("\r");
    assert_eq!(h.shell.screen.name(), "park");
    assert_eq!(sounds(&h), (true, 2));
    // Park > New, Yes: back to the name screen, without music.
    h.click(20, 5, 40);
    h.click(28, 56, 40);
    assert!(park(&h).dialog_open());
    h.type_text("y");
    assert_eq!(h.shell.screen.name(), "name");
    assert_eq!(sounds(&h), (false, 2));
}

#[test]
fn the_session_hears_stalls_screens_presses_and_the_camera() {
    let data = require_data!();
    let mut h = run(data);
    into_park(&mut h);
    h.sleep(500);
    let sent = |h: &Headless, f: &dyn Fn(&Command) -> bool| {
        h.shell.common.commands.iter().filter(|c| f(c)).count()
    };
    assert_eq!(sent(&h, &|c| matches!(c, Command::SetViewRect(_))), 1);
    // Five seconds out of focus: no ticks, then one `Elapsed` when they resume.
    let before = h.shell.common.sim.session().ms;
    h.run_script("focus out", Path::new(".")).unwrap();
    h.sleep(5_000);
    assert_eq!(h.shell.common.sim.session().ms, before);
    h.run_script("focus in", Path::new(".")).unwrap();
    h.sleep(130);
    let elapsed: Vec<u32> = h
        .shell
        .common
        .commands
        .iter()
        .filter_map(|c| match c {
            Command::Elapsed { ms } => Some(*ms),
            _ => None,
        })
        .collect();
    assert_eq!(elapsed.len(), 1);
    assert!((4_900..=5_200).contains(&elapsed[0]), "{elapsed:?}");
    assert!(h.shell.common.sim.session().ms >= before + 5_000);
    // The map window is a screen of its own; a press in the park view is a touch.
    h.click(608, 285, 40);
    assert_eq!(h.shell.common.sim.session().screen, park_sim::Screen::Map);
    h.click(10, 300, 40);
    assert_eq!(h.shell.common.sim.session().screen, park_sim::Screen::ParkView);
    let touches = sent(&h, &|c| matches!(c, Command::Touch));
    h.click(300, 250, 40);
    assert_eq!(sent(&h, &|c| matches!(c, Command::Touch)), touches + 1);
    assert_eq!(h.shell.common.sim.session().idle_ms(), 0);
}
