//! Integration tests for wave 4C game shell completeness: Ranger Certificate PNG export on
//! the real `SIMPARK.SMK`, portable Save/Open file dialogs, persistent `config.ini` toggles,
//! D6 larger park view (640 × 480 and 960 × 540), and PDA list scrollbar thumb dragging.
//! Skipped when no game directory is found (`$SIMPARK_DIR`, or `SIMPARK/` at the workspace root).

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use park_assets::GameData;
use park_formats::game_dir::GameDir;
use park_formats::prk::build::Builder as PrkBuilder;
use park_game::certificate;
use park_game::common::{Common, Options};
use park_game::config::UserConfig;
use park_game::headless::Headless;
use park_game::input::Input;
use park_game::park::{Overlay, ParkScreen};
use park_game::pda::{PageId, Pda};
use park_game::save;
use park_game::screen::Screen;
use park_game::shell::{PACING, Shell};
use park_game::text::{FontId, Fonts};
use park_game::ui::file_dialog::FileDialog;
use park_game::ui::menubar::{MenuCmd, MenuModel as _};
use park_platform::{
    Context, Cursor, Event, Game as _, Key, KeyEvent, Modifiers, MouseButton, Point, Size,
};
use park_sim::{Command, Money};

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
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("completeness-{name}"));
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

#[test]
fn certificate_exports_real_simpark_smk_with_text_at_expected_position() {
    let data = require_data!();
    let dir = temp_dir("cert");
    let options = Options { seed: Some(1), save_dir: Some(dir.clone()), ..Options::default() };
    let mut h = Headless::new(Shell::new(Common::new(data, None, options)), Size::DEFAULT);
    into_park(&mut h);
    let mut seq = (*b"ABC1234567").into_iter().map(u32::from).cycle();
    let out = certificate::export_with(&h.shell.common, "12/01/26", || seq.next().unwrap())
        .expect("certificate PNG exports");
    assert_eq!(out, dir.join("Ranger Tess - Certificate.png"));
    assert!(out.exists());

    // Decode the written PNG and verify dimensions (476 × 282) and non-blank text at (45, H - 25).
    let decoder = png::Decoder::new(std::io::BufReader::new(File::open(&out).unwrap()));
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    assert_eq!((info.width, info.height), (476, 282));
    assert_eq!(info.color_type, png::ColorType::Rgba);
    let y0 = 282 - 25;
    let mut black = 0usize;
    let mut white = 0usize;
    for y in y0..y0 + 14 {
        for x in 45..260 {
            let i = (y * 476 + x) * 4;
            let px = &buf[i..i + 4];
            if px == [0, 0, 0, 255] {
                black += 1;
            } else if px == [255, 255, 255, 255] {
                white += 1;
            }
        }
    }
    assert!(black > 40, "expected black certificate text pixels, got {black}");
    assert!(white > 80, "expected white background behind text, got {white}");
}

#[test]
fn file_picker_handles_save_overwrite_prk_import_and_cli_load() {
    let data = require_data!();
    let dir = temp_dir("saves");
    // Build a valid synthetic original .PRK file via park_formats::prk::build.
    let prk_path = dir.join("Original.prk");
    let prk = PrkBuilder {
        name: b"Ranger Legacy".to_vec(),
        money: 12_345,
        step: 40,
        ..PrkBuilder::default()
    };
    fs::write(&prk_path, prk.build()).unwrap();

    let options = Options { seed: Some(1), save_dir: Some(dir.clone()), ..Options::default() };
    let mut h =
        Headless::new(Shell::new(Common::new(Arc::clone(&data), None, options)), Size::DEFAULT);
    into_park(&mut h);

    // Opening a .PRK directly through save::open succeeds and renders cleanly.
    save::open(&mut h.shell.common, &prk_path).expect("synthetic .PRK opens");
    assert_eq!(h.shell.common.sim.view().name, "Ranger Legacy");
    assert_eq!(h.shell.common.sim.view().money, Money(12_345));
    assert_eq!(h.frame().0.size(), Size::DEFAULT);

    // Save a port .spk park via Park > Save..., confirm default filename, dismiss info box.
    h.click(20, 5, 40);
    h.click(28, 92, 40);
    assert!(park(&h).file_dialog().is_some());
    h.type_text("\r");
    assert!(park(&h).dialog_open());
    h.type_text("\r");
    let saved_path = dir.join("Ranger Legacy.spk");
    assert!(saved_path.exists());

    // Saving again with the same name prompts overwrite confirmation.
    h.click(20, 5, 40);
    h.click(28, 92, 40);
    h.type_text("\r");
    assert!(park(&h).file_dialog().is_some_and(FileDialog::awaiting_overwrite));
    h.type_text("n");
    assert!(park(&h).file_dialog().is_some_and(|d| !d.awaiting_overwrite()));
    h.send(Input::Char('\u{1b}'));
    assert!(park(&h).file_dialog().is_none());

    // In-game Park > Open... lists both .spk and .prk and imports the .prk cleanly.
    let prk_only_dir = temp_dir("prk-only");
    let prk_copy = prk_only_dir.join("Original.prk");
    fs::write(&prk_copy, prk.build()).unwrap();
    let options = Options { seed: Some(4), save_dir: Some(prk_only_dir), ..Options::default() };
    let mut hp =
        Headless::new(Shell::new(Common::new(Arc::clone(&data), None, options)), Size::DEFAULT);
    into_park(&mut hp);
    assert_eq!(hp.shell.common.sim.view().name, "Ranger Tess");
    hp.click(20, 5, 40);
    hp.click(28, 74, 40); // Park > Open...
    assert!(park(&hp).file_dialog().is_some());
    hp.type_text("\r");
    assert_eq!(hp.shell.screen.name(), "park");
    assert_eq!(hp.shell.common.sim.view().name, "Ranger Legacy");
    assert_eq!(hp.shell.common.sim.view().money, Money(12_345));
    assert_eq!(hp.frame().0.size(), Size::DEFAULT);

    // MainMenu "Play a Saved Park" opens the picker and loads the saved park.
    let options = Options { seed: Some(2), save_dir: Some(dir), ..Options::default() };
    let mut h2 =
        Headless::new(Shell::new(Common::new(Arc::clone(&data), None, options)), Size::DEFAULT);
    h2.sleep(4_000);
    assert_eq!(h2.shell.screen.name(), "main-menu");
    h2.click(450, 200, 40);
    let Screen::MainMenu(menu) = &h2.shell.screen else { unreachable!() };
    assert!(menu.file_dialog().is_some());
    // Select the first entry and press Enter.
    h2.type_text("\r");
    assert_eq!(h2.shell.screen.name(), "park");
    assert_eq!(h2.shell.common.sim.view().name, "Ranger Legacy");

    // Direct CLI `--park <path>` skips startup and enters the park immediately for both .spk and .prk.
    for path in [saved_path, prk_path] {
        let options = Options { seed: Some(3), load: Some(path), ..Options::default() };
        let mut h3 =
            Headless::new(Shell::new(Common::new(Arc::clone(&data), None, options)), Size::DEFAULT);
        assert_eq!(h3.shell.screen.name(), "park");
        assert_eq!(h3.shell.common.sim.view().name, "Ranger Legacy");
        assert_eq!(h3.frame().0.size(), Size::DEFAULT);
    }
}

#[test]
fn menu_option_toggles_persist_to_config_and_reload() {
    let data = require_data!();
    let dir = temp_dir("config");
    let cfg_path = dir.join("config.ini");
    let options = Options {
        seed: Some(1),
        config_path: Some(cfg_path.clone()),
        config: UserConfig::default(),
        ..Options::default()
    };
    let mut h =
        Headless::new(Shell::new(Common::new(Arc::clone(&data), None, options)), Size::DEFAULT);
    into_park(&mut h);

    // Open Options menu and toggle Sound Off, Background Sounds Off, and Rizzo Off.
    let fonts = Fonts::new();
    let opts_x =
        fonts.width(FontId::Menu, "Park") + 16 + fonts.width(FontId::Menu, "Disasters") + 16 + 10;
    // Pause (21..39), SEP (39..47), SoundOff (47..65), MusicOff (65..83), SEP (83..91), RizzoOff (91..109)
    for y in [56, 74, 100] {
        h.click(opts_x, 5, 40);
        h.click(opts_x + 10, y, 40);
    }
    let persisted = UserConfig::load(&cfg_path);
    assert!(persisted.sound_off && persisted.music_off && persisted.rizzo_off);

    // A fresh session initialised from that config applies all three toggles.
    let reloaded = Options {
        seed: Some(1),
        sound_off: persisted.sound_off,
        music_off: persisted.music_off,
        rizzo_off: persisted.rizzo_off,
        config: persisted,
        ..Options::default()
    };
    let c = Common::new(data, None, reloaded);
    assert!(!c.sounds.effects_on());
    assert!(!c.sounds.music_on());
    assert!(!c.sim.session().rizzo_on);
}

#[test]
fn larger_park_view_resizes_and_centres_overlays_at_640x480_and_960x540() {
    let data = require_data!();
    let dir = temp_dir("d6");
    for (win_size, expected_park) in
        [(Size::DEFAULT, Size::DEFAULT), (Size::new(960, 540), Size::new(960, 540))]
    {
        let options = Options {
            seed: Some(1),
            save_dir: Some(dir.clone()),
            resizable_park_view: true,
            ..Options::default()
        };
        let mut h =
            Headless::new(Shell::new(Common::new(Arc::clone(&data), None, options)), win_size);
        // Launch screens always stay 640 × 480.
        assert_eq!(h.frame().0.size(), Size::DEFAULT);
        into_park(&mut h);
        // Entering the park view resizes to expected_park.
        assert_eq!(h.frame().0.size(), expected_park);
        assert_eq!(park(&h).layout.view.width, i32::try_from(expected_park.width).unwrap());
        assert_eq!(park(&h).layout.view.height, i32::try_from(expected_park.height).unwrap());
        let ox = (i32::try_from(expected_park.width).unwrap() - 640) / 2;
        let oy = (i32::try_from(expected_park.height).unwrap() - 480) / 2;

        // Map window renders cleanly centred at both sizes.
        let map_btn = park(&h).layout.tool(3);
        h.click(map_btn.x + 20, map_btn.y + 20, 40);
        assert!(matches!(park(&h).overlay, Overlay::Map(_)));
        assert_eq!(h.frame().0.size(), expected_park);
        h.click(5, 400, 40);
        assert!(matches!(park(&h).overlay, Overlay::None));

        // PDA opens centred: tab clicks and tooltips use centred coordinates!
        let pda_btn = park(&h).layout.tool(4);
        h.click(pda_btn.x + 20, pda_btn.y + 20, 40);
        assert!(matches!(park(&h).overlay, Overlay::Pda));
        assert_eq!(h.frame().0.size(), expected_park);
        // Click Email tab (tab 3: panel x = 104 + 71*3 = 317, y = 44) offset by (ox, oy).
        h.click(ox + 104 + 71 * 3, oy + 44, 40);
        assert_eq!(park(&h).pda.as_ref().map(Pda::page), Some(PageId::Email));
        // Deliver 22 emails so the list is scrollable, then drag the scrollbar thumb!
        for _ in 0..22 {
            h.shell.common.sim.deliver_mail(72);
        }
        // Re-open Email tab to rebuild list with 19 messages (rows=18, max_top=1).
        h.click(ox + 104 + 71 * 4, oy + 44, 40); // Budget
        h.click(ox + 104 + 71 * 3, oy + 44, 40); // Email
        assert_eq!(h.frame().0.size(), expected_park);
        // Drag the scrollbar thumb (panel x=549, y=115 -> down to y=340).
        h.drag((ox + 549, oy + 115), (ox + 549, oy + 340));
        assert_eq!(h.frame().0.size(), expected_park);

        // About box opens centred and its centred OK button closes it.
        let fonts = Fonts::new();
        let about_x = fonts.width(FontId::Menu, "Park")
            + 16
            + fonts.width(FontId::Menu, "Disasters")
            + 16
            + fonts.width(FontId::Menu, "Options")
            + 16
            + 10;
        h.send(Input::Move(about_x, 4));
        h.click(about_x, 9, 40);
        h.click(about_x + 10, 28, 40);
        assert!(park(&h).about.is_some());
        assert_eq!(h.frame().0.size(), expected_park);
        // OK is at panel (190, 388) -> screen (ox + 190, oy + 388).
        h.click(ox + 190, oy + 388, 40);
        assert!(park(&h).about.is_none());

        // Close PDA by clicking outside the centred body.
        h.click(5, 470, 40);
        assert!(park(&h).pda.is_none());

        // FileDialog renders cleanly at both sizes.
        h.click(20, 5, 40);
        h.click(28, 92, 40);
        assert!(park(&h).file_dialog().is_some());
        assert_eq!(h.frame().0.size(), expected_park);
        h.send(Input::Char('\u{1b}'));

        // Returning to launch screens via Park > New resizes back to 640 × 480.
        h.click(20, 5, 40);
        h.click(28, 56, 40);
        h.type_text("y");
        assert_eq!(h.shell.screen.name(), "name");
        assert_eq!(h.frame().0.size(), Size::DEFAULT);
    }
}

#[test]
fn park_menu_lists_print_certificate_only_at_elk_class() {
    let data = require_data!();
    let options = Options { seed: Some(1), ..Options::default() };
    let mut h = Headless::new(Shell::new(Common::new(data, None, options)), Size::DEFAULT);
    into_park(&mut h);
    // At Skink class, Print Certificate is neither visible nor enabled.
    let m = park_game::park::menu::Model::of(&h.shell.common);
    assert!(!m.visible(MenuCmd::PrintCertificate));
    assert!(!m.enabled(MenuCmd::PrintCertificate));
    // Verify the cheat/command path didn't accidentally expose it.
    h.shell.common.apply(Command::Cheat("WARBUCKS".into()));
    let m = park_game::park::menu::Model::of(&h.shell.common);
    assert!(!m.visible(MenuCmd::PrintCertificate));
}

fn click_event(shell: &mut Shell, ctx: &mut Context, x: i32, y: i32) {
    let pos = Point { x, y };
    shell.event(&Event::PointerMoved { pos, inside: true }, ctx);
    shell.event(&Event::PointerButton { pos, button: MouseButton::Left, pressed: true }, ctx);
    shell.event(&Event::PointerButton { pos, button: MouseButton::Left, pressed: false }, ctx);
}

fn key_char(shell: &mut Shell, ctx: &mut Context, ch: char) {
    shell.event(
        &Event::Key(KeyEvent {
            key: Key::Character(ch),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::default(),
            text: Some(ch.to_string()),
        }),
        ctx,
    );
}

#[test]
fn custom_tool_cursors_sync_and_reset_over_menu_and_overlays() {
    let data = require_data!();
    let options = Options { seed: Some(1), ..Options::default() };
    let mut h =
        Headless::new(Shell::new(Common::new(Arc::clone(&data), None, options)), Size::DEFAULT);
    into_park(&mut h);
    let mut ctx = Context::new(PACING);
    h.shell.update(&mut ctx);
    assert_eq!(ctx.cursor(), &Cursor::Default);

    // Select Net (cursor 30), Bulldozer (cursor 31), and Trees (cursor 50).
    let net = park(&h).layout.tool(0);
    let dozer = park(&h).layout.tool(1);
    let trees = park(&h).layout.category(0);
    let map = park(&h).layout.tool(3);

    click_event(&mut h.shell, &mut ctx, net.x + 10, net.y + 10);
    if data.cursor(30).is_some() {
        assert!(matches!(ctx.cursor(), Cursor::Custom { id: 30, .. }), "got {:?}", ctx.cursor());
    } else {
        assert_eq!(ctx.cursor(), &Cursor::Default);
    }

    click_event(&mut h.shell, &mut ctx, dozer.x + 10, dozer.y + 10);
    if data.cursor(31).is_some() {
        assert!(matches!(ctx.cursor(), Cursor::Custom { id: 31, .. }), "got {:?}", ctx.cursor());
    }

    click_event(&mut h.shell, &mut ctx, trees.x + 10, trees.y + 10);
    if data.cursor(50).is_some() {
        assert!(matches!(ctx.cursor(), Cursor::Custom { id: 50, .. }), "got {:?}", ctx.cursor());
    }

    // Hovering the top menu bar resets the cursor to Default; leaving restores the tool cursor.
    h.shell.event(&Event::PointerMoved { pos: Point { x: 20, y: 4 }, inside: true }, &mut ctx);
    assert_eq!(ctx.cursor(), &Cursor::Default);
    h.shell.event(&Event::PointerMoved { pos: Point { x: 300, y: 240 }, inside: true }, &mut ctx);
    if data.cursor(50).is_some() {
        assert!(matches!(ctx.cursor(), Cursor::Custom { id: 50, .. }), "got {:?}", ctx.cursor());
    }

    // Opening an overlay (Park Map) resets the cursor to Default.
    click_event(&mut h.shell, &mut ctx, map.x + 10, map.y + 10);
    assert!(matches!(park(&h).overlay, Overlay::Map(_)));
    assert_eq!(ctx.cursor(), &Cursor::Default);
}

#[test]
fn park_minimize_and_close_request_veto() {
    let data = require_data!();

    // On MainMenu, Event::CloseRequested quits immediately.
    let options = Options { seed: Some(1), ..Options::default() };
    let mut h_menu =
        Headless::new(Shell::new(Common::new(Arc::clone(&data), None, options)), Size::DEFAULT);
    h_menu.sleep(4_000);
    assert_eq!(h_menu.shell.screen.name(), "main-menu");
    let mut menu_ctx = Context::new(PACING);
    h_menu.shell.event(&Event::CloseRequested, &mut menu_ctx);
    assert!(menu_ctx.quit_requested(), "MainMenu quits immediately on CloseRequested");

    // In ParkScreen: Park > Minimize forwards to ctx.minimize(), and CloseRequested vetoes exit.
    let options = Options { seed: Some(1), ..Options::default() };
    let mut h = Headless::new(Shell::new(Common::new(data, None, options)), Size::DEFAULT);
    into_park(&mut h);
    let mut ctx = Context::new(PACING);

    // Park > Minimize (first item in Park menu, y = 21..39).
    click_event(&mut h.shell, &mut ctx, 20, 5);
    click_event(&mut h.shell, &mut ctx, 28, 28);
    assert!(ctx.minimize_requested(), "Park > Minimize must request window minimize");
    assert!(ctx.take_minimize());
    assert!(!ctx.minimize_requested());

    // CloseRequested opens the exit dialog and does NOT quit until confirmed.
    h.shell.event(&Event::CloseRequested, &mut ctx);
    assert!(park(&h).dialog_open());
    assert!(!ctx.quit_requested(), "ParkScreen must veto CloseRequested until confirmed");

    // Answering No dismisses the dialog without quitting.
    key_char(&mut h.shell, &mut ctx, 'n');
    assert!(!park(&h).dialog_open());
    assert!(!ctx.quit_requested());

    // Requesting close again and answering Yes quits.
    h.shell.event(&Event::CloseRequested, &mut ctx);
    assert!(park(&h).dialog_open());
    assert!(!ctx.quit_requested());
    key_char(&mut h.shell, &mut ctx, 'y');
    assert!(ctx.quit_requested(), "confirming exit must call ctx.quit()");
}
