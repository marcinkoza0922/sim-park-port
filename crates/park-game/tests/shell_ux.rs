//! Integration tests for wave 5C shell UX: menu bar hover highlighting, Arrow/WASD viewport
//! scrolling, `Park > Print...` and PDA page PNG exports, `Options > Settings...` hook,
//! volume bus wiring, and live D6 toggle.
//! Skipped when no game directory is found (`$SIMPARK_DIR`, or `SIMPARK/` at the workspace root).

use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use park_assets::GameData;
use park_audio::{Config as AudioConfig, Sound, channel};
use park_formats::game_dir::GameDir;
use park_game::common::{Common, Options};
use park_game::config::UserConfig;
use park_game::headless::Headless;
use park_game::input::Input;
use park_game::park::compass::Dir8;
use park_game::park::{Overlay, ParkScreen};
use park_game::pda::{PageId, Pda};
use park_game::screen::Screen;
use park_game::shell::{PACING, Shell};
use park_game::sound::{Output, id as sound_id};
use park_game::text::{FontId, Fonts};
use park_platform::{
    Context, Cursor, Event, Game as _, Key, KeyEvent, Modifiers, MouseButton, Point, Size,
};
use park_sim::Money;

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

#[expect(clippy::expect_used, reason = "test helper: failing is the point")]
fn temp_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("shell-ux-{name}"));
    drop(fs::remove_dir_all(&dir));
    fs::create_dir_all(&dir).expect("create test temp dir");
    dir
}

#[expect(clippy::panic, reason = "test helper: failing is the point")]
fn park(h: &Headless) -> &ParkScreen {
    match &h.shell.screen {
        Screen::Park(p) => p,
        other => panic!("expected park screen, got {}", other.name()),
    }
}

fn into_park(h: &mut Headless) {
    h.sleep(4_000);
    assert_eq!(h.shell.screen.name(), "main-menu");
    h.click(212, 185, 40);
    h.type_text("Tess");
    h.click(512, 388, 40);
    h.click(512, 388, 40);
    h.click(515, 385, 40);
    assert_eq!(h.shell.screen.name(), "park");
}

fn send_key(shell: &mut Shell, ctx: &mut Context, key: Key, text: Option<&str>, pressed: bool) {
    shell.event(
        &Event::Key(KeyEvent {
            key,
            pressed,
            repeat: false,
            modifiers: Modifiers::default(),
            text: text.map(str::to_owned),
        }),
        ctx,
    );
}

#[expect(clippy::unwrap_used, reason = "test helper: failing is the point")]
fn read_png_info(path: &Path) -> (u32, u32, Vec<u8>) {
    let decoder = png::Decoder::new(BufReader::new(File::open(path).unwrap()));
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    assert_eq!(info.color_type, png::ColorType::Rgba);
    (info.width, info.height, buf)
}

#[test]
fn arrow_and_wasd_scroll_all_directions_cheats_work_and_modals_clear() {
    let data = require_data!();
    let options = Options { seed: Some(1), ..Options::default() };
    let mut h = Headless::new(Shell::new(Common::new(data, None, options)), Size::DEFAULT);
    into_park(&mut h);
    let mut ctx = Context::new(PACING);
    let initial_sounds = h.shell.common.sounds.log().len();

    // Test all 8 arrow key directions (125 ms = 1 frame step each).
    let arrow_cases: &[(&[Key], Dir8)] = &[
        (&[Key::Up], Dir8::Up),
        (&[Key::Up, Key::Right], Dir8::UpRight),
        (&[Key::Right], Dir8::Right),
        (&[Key::Down, Key::Right], Dir8::DownRight),
        (&[Key::Down], Dir8::Down),
        (&[Key::Down, Key::Left], Dir8::DownLeft),
        (&[Key::Left], Dir8::Left),
        (&[Key::Up, Key::Left], Dir8::UpLeft),
    ];
    for &(keys, dir) in arrow_cases {
        let before = park(&h).origin;
        for &k in keys {
            send_key(&mut h.shell, &mut ctx, k, None, true);
        }
        h.sleep(125);
        for &k in keys {
            send_key(&mut h.shell, &mut ctx, k, None, false);
        }
        let step = dir.step();
        assert_eq!(park(&h).origin, (before.0 + step.0, before.1 + step.1), "dir {dir:?}");
    }
    assert!(
        !h.shell.common.sounds.log()[initial_sounds..].contains(&sound_id::SCROLL_LOOP),
        "keyboard scrolling stays silent"
    );

    // WASD scrolls when enabled (default true) and does not when disabled.
    let before = park(&h).origin;
    send_key(&mut h.shell, &mut ctx, Key::Character('w'), Some("w"), true);
    send_key(&mut h.shell, &mut ctx, Key::Character('d'), Some("d"), true);
    h.sleep(125);
    send_key(&mut h.shell, &mut ctx, Key::Character('w'), None, false);
    send_key(&mut h.shell, &mut ctx, Key::Character('d'), None, false);
    assert_eq!(park(&h).origin, (before.0, before.1 - 1), "W+D moves UpRight");

    h.shell.common.options.config.wasd_scroll = false;
    let before = park(&h).origin;
    send_key(&mut h.shell, &mut ctx, Key::Character('s'), Some("s"), true);
    h.sleep(250);
    send_key(&mut h.shell, &mut ctx, Key::Character('s'), None, false);
    assert_eq!(park(&h).origin, before, "WASD disabled ignores S");
    // Arrows still work even when wasd_scroll = false.
    send_key(&mut h.shell, &mut ctx, Key::Down, None, true);
    h.sleep(125);
    send_key(&mut h.shell, &mut ctx, Key::Down, None, false);
    assert_eq!(park(&h).origin, (before.0 + 1, before.1 + 1));

    // Re-enable WASD and verify WARBUCKS cheat (which contains W and A) still triggers!
    h.shell.common.options.config.wasd_scroll = true;
    let money_before = h.shell.common.sim.view().money;
    for ch in "warbucks".chars() {
        let s = ch.to_string();
        send_key(&mut h.shell, &mut ctx, Key::Character(ch), Some(&s), true);
        send_key(&mut h.shell, &mut ctx, Key::Character(ch), None, false);
    }
    assert!(
        h.shell.common.sim.view().money > money_before,
        "WARBUCKS cheat works alongside WASD scrolling (was {:?}, now {:?})",
        money_before,
        h.shell.common.sim.view().money
    );
    assert_eq!(h.shell.common.sim.view().money, Money(100_000));

    // Focus loss clears held scroll keys so returning focus does not keep panning.
    send_key(&mut h.shell, &mut ctx, Key::Right, None, true);
    h.shell.event(&Event::Focus(false), &mut ctx);
    let frozen = park(&h).origin;
    h.sleep(250);
    assert_eq!(park(&h).origin, frozen);
    h.shell.event(&Event::Focus(true), &mut ctx);
    h.sleep(250);
    assert_eq!(park(&h).origin, frozen, "held key stayed cleared after focus loss");

    // Opening Park Map overlay clears held scroll keys and suppresses scrolling.
    send_key(&mut h.shell, &mut ctx, Key::Left, None, true);
    let map_btn = park(&h).layout.tool(3);
    h.click(map_btn.x + 10, map_btn.y + 10, 40);
    assert!(matches!(park(&h).overlay, Overlay::Map(_)));
    let frozen = park(&h).origin;
    send_key(&mut h.shell, &mut ctx, Key::Up, None, true);
    h.sleep(250);
    assert_eq!(park(&h).origin, frozen, "no keyboard scroll while Map overlay is open");
    h.click(5, 400, 40);
    assert!(matches!(park(&h).overlay, Overlay::None));
    h.sleep(250);
    assert_eq!(park(&h).origin, frozen, "keys stay cleared after closing overlay");
}

#[test]
fn park_print_and_all_three_pda_print_buttons_export_valid_pngs() {
    let data = require_data!();
    let dir = temp_dir("exports");
    let options = Options { seed: Some(1), save_dir: Some(dir.clone()), ..Options::default() };
    let mut h = Headless::new(Shell::new(Common::new(data, None, options)), Size::DEFAULT);
    into_park(&mut h);

    // 1. Park > Print... (in Park menu: Minimize=21..39, SEP=39..47, New=47..65,
    // Open=65..83, Save=83..101, SEP=101..109, PageSetup=109..127, Print=127..145).
    h.click(20, 5, 40);
    h.click(28, 136, 40);
    assert!(park(&h).dialog_open(), "Park > Print... shows confirmation dialog");
    h.type_text("\r");
    assert!(!park(&h).dialog_open());
    let park_png = dir.join("Ranger Tess - Park View.png");
    assert!(park_png.exists(), "Park View PNG created");
    let (w, ht, buf) = read_png_info(&park_png);
    assert_eq!((w, ht), (640, 480));
    assert!(buf.iter().any(|&b| b != 0 && b != 255), "Park View PNG is non-blank");

    // Open PDA (tool 4).
    let pda_btn = park(&h).layout.tool(4);
    h.click(pda_btn.x + 15, pda_btn.y + 15, 40);
    assert!(matches!(park(&h).overlay, Overlay::Pda));

    // 2. Species Checklist tab (tab 1: x = 69 + 71 + 35 = 175, y = 44), Print at (550, 80).
    h.click(175, 44, 40);
    assert_eq!(park(&h).pda.as_ref().map(Pda::page), Some(PageId::Checklist));
    h.click(550, 80, 40);
    assert!(park(&h).dialog_open(), "Checklist Print shows confirmation dialog");
    assert!(park(&h).pda.is_some(), "PDA stays open behind confirmation dialog");
    h.type_text("\r");
    let checklist_png = dir.join("Ranger Tess - Species Checklist.png");
    assert!(checklist_png.exists());
    let (w, ht, buf) = read_png_info(&checklist_png);
    assert_eq!((w, ht), (576, 475));
    assert!(buf.iter().any(|&b| b != 0 && b != 255));

    // 3. Park Information tab (tab 5: x = 69 + 5*71 + 35 = 459, y = 44) -> Park Census -> Print.
    h.click(459, 44, 40);
    assert_eq!(park(&h).pda.as_ref().map(Pda::page), Some(PageId::Info));
    // Park Census button in pda/info.rs: ltrb(262, 298, 374, 365) -> click (318, 330).
    h.click(318, 330, 40);
    assert_eq!(park(&h).pda.as_ref().map(Pda::page), Some(PageId::Census));
    // Print Park Census at ltrb(506, 76, 552, 113) -> click (530, 95).
    h.click(530, 95, 40);
    assert!(park(&h).dialog_open());
    h.type_text("\r");
    let census_png = dir.join("Ranger Tess - Park Census.png");
    assert!(census_png.exists());
    let (w, ht, buf) = read_png_info(&census_png);
    assert_eq!((w, ht), (576, 475));
    assert!(buf.iter().any(|&b| b != 0 && b != 255));

    // 4. Back to Park Information -> Population Graphs -> Print.
    h.click(459, 44, 40);
    assert_eq!(park(&h).pda.as_ref().map(Pda::page), Some(PageId::Info));
    // Population Graphs button in pda/info.rs: ltrb(101, 298, 239, 364) -> click (170, 330).
    h.click(170, 330, 40);
    assert_eq!(park(&h).pda.as_ref().map(Pda::page), Some(PageId::Graphs));
    // Print Population Graph at ltrb(506, 76, 552, 113) -> click (530, 95).
    h.click(530, 95, 40);
    assert!(park(&h).dialog_open());
    h.type_text("\r");
    let graphs_png = dir.join("Ranger Tess - Population Graphs.png");
    assert!(graphs_png.exists());
    let (w, ht, buf) = read_png_info(&graphs_png);
    assert_eq!((w, ht), (576, 475));
    assert!(buf.iter().any(|&b| b != 0 && b != 255));
}

#[test]
fn options_settings_menu_item_volume_buses_and_live_d6_toggle() {
    let data = require_data!();
    let dir = temp_dir("settings");
    let cfg_path = dir.join("config.ini");
    let initial_cfg = UserConfig {
        scaling_fit: true,
        wasd_scroll: false,
        effects_volume: 60,
        music_volume: 40,
        ..UserConfig::default()
    };
    initial_cfg.save(&cfg_path).unwrap();
    let loaded = UserConfig::load(&cfg_path);
    assert_eq!(loaded, initial_cfg);

    // Wire a real offline park-audio channel to verify bus volume scaling.
    let (audio, mut mixer) = channel(&AudioConfig::new(22_050));
    let output = Some(Output { audio, keep_alive: None });
    let options = Options {
        seed: Some(1),
        config_path: Some(cfg_path),
        resizable_park_view: true,
        config: loaded,
        ..Options::default()
    };
    let mut h = Headless::new(
        Shell::new(Common::new(Arc::clone(&data), output, options)),
        Size::new(960, 540),
    );
    assert_eq!(h.shell.common.sounds.effects_volume(), 60);
    assert_eq!(h.shell.common.sounds.music_volume(), 40);
    into_park(&mut h);
    assert_eq!(h.frame().0.size(), Size::new(960, 540));

    // Verify hover + clicking Options > Settings... (last item in Options, y = 117..135).
    let fonts = Fonts::new();
    let opts_x =
        fonts.width(FontId::Menu, "Park") + 16 + fonts.width(FontId::Menu, "Disasters") + 16 + 10;
    h.send(Input::Move(opts_x, 5));
    assert_eq!(park(&h).menu.hovered_title(), Some(2));
    h.click(opts_x, 5, 40);
    h.send(Input::Move(opts_x + 10, 126));
    assert!(park(&h).menu.hovered_item().is_some());
    assert!(!h.shell.common.settings_open);
    h.click(opts_x + 10, 126, 40);
    assert!(h.shell.common.settings_open, "Options > Settings... opens settings_open flag");
    assert!(!park(&h).running(&h.shell.common), "park frames pause while settings_open");

    // Cursor resets to Default while settings_open is true.
    let mut ctx = Context::new(PACING);
    let pos = Point { x: 300, y: 240 };
    h.shell
        .event(&Event::PointerButton { pos, button: MouseButton::Left, pressed: false }, &mut ctx);
    assert_eq!(ctx.cursor(), &Cursor::Default);
    // Restore the 960 × 540 window size after testing with a bare Context.
    h.shell.set_window_size(Some(Size::new(960, 540)));

    // Close settings overlay and toggle resizable_park_view live -> shrinks to 640 × 480.
    h.shell.common.settings_open = false;
    assert!(park(&h).running(&h.shell.common));
    h.shell.common.options.resizable_park_view = false;
    h.shell.step();
    assert_eq!(h.frame().0.size(), Size::DEFAULT);
    h.shell.common.options.resizable_park_view = true;
    h.shell.step();
    assert_eq!(h.frame().0.size(), Size::new(960, 540));

    // Verify set_effects_volume scales mixer output cleanly (100% > 50% > 0%).
    // Mute the music bus first so background music doesn't mix into the effects measurement.
    h.shell.common.sounds.set_music_volume(0);
    let dwd = data.sound(sound_id::TOOL).expect("TOOL sound exists");
    let sound = Sound::parse_dwd(dwd).expect("TOOL DWD parses");
    assert!(sound.frames() > 64);
    let mut peak_at = |pct: u8| -> i32 {
        h.shell.common.sounds.set_effects(false);
        h.shell.common.sounds.set_effects(true);
        h.shell.common.sounds.set_effects_volume(pct);
        h.shell.common.sounds.play(sound_id::TOOL);
        h.shell.common.sounds.update();
        let mut buf = vec![0i16; 1024];
        mixer.render_i16(&mut buf, 1);
        buf.iter().map(|&s| i32::from(s).abs()).max().unwrap_or(0)
    };
    let p100 = peak_at(100);
    let p50 = peak_at(50);
    let p0 = peak_at(0);
    assert!(p100 > p50 && p50 > 0, "expected p100 ({p100}) > p50 ({p50}) > 0");
    assert_eq!(p0, 0, "0% volume silences effects bus");

    // Verify set_music_volume clamps and scales the live music bus.
    h.shell.common.sounds.set_music_volume(150);
    assert_eq!(h.shell.common.sounds.music_volume(), 100);
    h.shell.common.sounds.update();
    let mut buf = vec![0i16; 4096];
    mixer.render_i16(&mut buf, 1);
    let m100 = buf.iter().map(|&s| i32::from(s).abs()).max().unwrap_or(0);
    h.shell.common.sounds.set_music_volume(0);
    h.shell.common.sounds.update();
    mixer.render_i16(&mut buf, 1);
    let m0 = buf.iter().map(|&s| i32::from(s).abs()).max().unwrap_or(0);
    assert!(m100 > 0, "100% music bus produces audio");
    assert_eq!(m0, 0, "0% volume silences music bus");
}

#[test]
fn mouse_wheel_scrolls_identa_species_list() {
    let data = require_data!();
    let mut h = Headless::new(
        Shell::new(Common::new(
            data,
            None,
            Options { seed: Some(1), save_dir: Some(temp_dir("wheel")), ..Options::default() },
        )),
        Size::DEFAULT,
    );
    into_park(&mut h);
    // Plant Alder trees and advance one week so the PDA weekly population sample populates
    // Identa-Species with a full scrollable list of trees.
    let tiles: Vec<_> = park_sim::Tile::all()
        .filter(|&t| h.shell.common.sim.view().level(t) == park_sim::Level::Land)
        .take(5)
        .collect();
    for tile in tiles {
        h.shell
            .common
            .apply(park_sim::Command::Place { object_type: park_sim::ObjectType(51), tile });
    }
    h.sleep(6_000);
    // Open PDA (Computer button) and select the Identa-Species tab (tab 0).
    h.click(608, 332, 40);
    h.click(100, 44, 40);
    assert_eq!(park(&h).pda.as_ref().map(Pda::page), Some(PageId::Identa));
    let (species, items) = park(&h).pda.as_ref().and_then(Pda::identa).expect("identa state");
    assert!(species.is_some() && items.len() > 13, "scrollable Possible Species list");
    // Pointer inside PDA body; capture before wheel, scroll down, then scroll back up.
    h.shell.input(Input::Move(350, 250));
    let before = h.frame().0.pixels().to_vec();
    for input in park_game::input::convert(&Event::Wheel { x: 0.0, y: -3.0 }) {
        h.shell.input(input);
    }
    let scrolled = h.frame().0.pixels().to_vec();
    assert_ne!(before, scrolled, "wheel down scrolls Identa-Species Possible Species list");
    for input in park_game::input::convert(&Event::Wheel { x: 0.0, y: 3.0 }) {
        h.shell.input(input);
    }
    let back = h.frame().0.pixels().to_vec();
    assert_eq!(before, back, "wheel up returns to the top of the list");
}
