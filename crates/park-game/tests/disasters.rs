//! A headless run of the Disasters menu with the player's files (task 3E): each item starts its
//! disaster with its sound (4000–4003), while paused too; the fire loop (2005) plays while a
//! fire burns; No Disasters toggles the park option. Skipped when no game directory is found
//! (`$SIMPARK_DIR`, or `SIMPARK/` at the workspace root).

use std::path::Path;
use std::sync::Arc;

use park_assets::GameData;
use park_formats::game_dir::GameDir;
use park_game::common::{Common, Options};
use park_game::headless::Headless;
use park_game::shell::Shell;
use park_game::text::{FontId, Fonts};
use park_platform::Size;
use park_sim::{Command, DisasterKind, ObjectType, Tile};

#[expect(clippy::expect_used, reason = "test helper: failing is the point")]
fn data() -> Option<Arc<GameData>> {
    let workspace_copy = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../SIMPARK");
    let dir = GameDir::locate(None).or_else(|_| GameDir::new(workspace_copy)).ok()?;
    Some(Arc::new(GameData::load(dir).expect("game data loads")))
}

/// Into the park view (Easy), with a grove of elms and a meadow placed by command.
fn start(data: Arc<GameData>) -> Headless {
    let options = Options { seed: Some(3), ..Options::default() };
    let mut h = Headless::new(Shell::new(Common::new(data, None, options)), Size::DEFAULT);
    h.sleep(4_000);
    h.click(212, 185, 40);
    h.type_text("Tess");
    h.click(512, 388, 40);
    h.click(512, 388, 40);
    h.click(515, 385, 40);
    assert_eq!(h.shell.screen.name(), "park");
    let c = &mut h.shell.common;
    c.apply(Command::Cheat("WARBUCKS".into()));
    for (t, x0) in [(3u16, 60), (77, 70)] {
        for x in x0..x0 + 6 {
            for tile in (60..66).filter_map(|y| Tile::new(x, y)) {
                c.apply(Command::Place { object_type: ObjectType(t), tile });
            }
        }
    }
    h
}

/// Item `row` of the Disasters menu (0 Fire … 3 Alien Invasion, 4 No Disasters), through the
/// menu bar: the second title, then the item (rows 18 px high, a separator before the last).
fn disasters_item(h: &mut Headless, row: i32) {
    let fonts = Fonts::new();
    let title_x = fonts.width(FontId::Menu, "Park") + 16;
    let x = title_x + 12;
    h.click(x, 5, 40);
    let y = 21 + 18 * row + if row == 4 { 8 } else { 0 } + 9;
    h.click(x, y, 40);
}

fn sounds_since(h: &Headless, from: usize) -> Vec<u32> {
    h.shell.common.sounds.log().get(from..).unwrap_or_default().to_vec()
}

#[test]
fn the_disasters_menu_starts_each_disaster_with_its_sound() {
    let Some(data) = data() else {
        eprintln!("skipped: no SimPark files found");
        return;
    };
    let mut h = start(data);
    // Paused: the menu still works.
    h.shell.common.apply(Command::SetPaused(true));
    let mark = h.shell.common.sounds.log().len();
    disasters_item(&mut h, 0);
    assert!(h.shell.common.sim.any_fire(), "a fire started");
    h.sleep(200);
    let got = sounds_since(&h, mark);
    assert!(got.contains(&4000) && got.contains(&2005), "fire sound and loop: {got:?}");
    assert!(h.shell.common.sounds.fire_playing());

    let mark = h.shell.common.sounds.log().len();
    disasters_item(&mut h, 1);
    assert!(sounds_since(&h, mark).contains(&4003));
    assert!(h.shell.common.sim.disaster_in_progress(DisasterKind::Kudzu));

    let mark = h.shell.common.sounds.log().len();
    disasters_item(&mut h, 2);
    assert!(sounds_since(&h, mark).contains(&4001));
    assert!(h.shell.common.sim.disaster_in_progress(DisasterKind::GarbageDump));

    let mark = h.shell.common.sounds.log().len();
    disasters_item(&mut h, 3);
    assert!(sounds_since(&h, mark).contains(&4002));
    assert!(h.shell.common.sim.disaster_in_progress(DisasterKind::Aliens));

    assert!(!h.shell.common.sim.no_disasters());
    disasters_item(&mut h, 4);
    assert!(h.shell.common.sim.no_disasters());
    disasters_item(&mut h, 4);
    assert!(!h.shell.common.sim.no_disasters());

    // The fire loop stops with the last fire (here: the Background Sounds Off switch).
    h.shell.common.sounds.set_music(false);
    assert!(!h.shell.common.sounds.fire_playing());
}
