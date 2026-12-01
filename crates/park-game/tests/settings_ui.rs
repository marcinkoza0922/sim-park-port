//! Integration tests for wave 5D: headless `egui` `SimPark Settings` overlay, Escape dismissal,
//! `Shell::overlay` and `Shell::flush_platform` live scaling/fullscreen/D6 wiring, and input
//! isolation while the settings overlay is open.
//! Skipped when no game directory is found (`$SIMPARK_DIR`, or `SIMPARK/` at the workspace root).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use park_assets::GameData;
use park_formats::game_dir::GameDir;
use park_game::common::{Common, Options};
use park_game::config::UserConfig;
use park_game::headless::Headless;
use park_game::screen::Screen;
use park_game::settings_ui;
use park_game::shell::{PACING, Shell};
use park_platform::egui;
use park_platform::{
    Context, Cursor, Event, Game as _, Key, KeyEvent, Modifiers, MouseButton, Point, ScalingMode,
    Size,
};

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
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("settings-ui-{name}"));
    drop(fs::remove_dir_all(&dir));
    fs::create_dir_all(&dir).expect("create test temp dir");
    dir
}

fn raw_input(events: Vec<egui::Event>) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 960.0))),
        events,
        ..Default::default()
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
fn settings_ui_closed_open_tessellates_and_escape_closes() {
    let data = require_data!();
    let mut common = Common::new(data, None, Options { seed: Some(1), ..Options::default() });
    let egui_ctx = egui::Context::default();

    // Closed: returns immediately and draws 0 shapes.
    assert!(!common.settings_open);
    let mut closed_out = egui_ctx.run_pass(raw_input(Vec::new()), |ui| {
        settings_ui::draw(ui, &mut common);
    });
    assert!(closed_out.shapes.is_empty(), "closed settings overlay draws 0 shapes");
    closed_out.textures_delta.clear();

    // Open: pass 1 sizes the anchored window (requests immediate repaint); pass 2 produces
    // visible centred tessellated geometry.
    common.settings_open = true;
    let mut pass1 = egui_ctx.run_pass(raw_input(Vec::new()), |ui| {
        settings_ui::draw(ui, &mut common);
    });
    assert!(common.settings_open, "settings window stays open without Escape or Close");
    assert!(!pass1.shapes.is_empty(), "open settings overlay emits shapes");
    pass1.textures_delta.clear();

    let mut pass2 = egui_ctx.run_pass(raw_input(Vec::new()), |ui| {
        settings_ui::draw(ui, &mut common);
    });
    assert!(!pass2.shapes.is_empty(), "second pass emits visible centred window shapes");
    let meshes = egui_ctx.tessellate(pass2.shapes, pass2.pixels_per_point);
    assert!(!meshes.is_empty(), "settings shapes tessellate into renderable primitives");
    pass2.textures_delta.clear();

    // Pressing Escape closes the settings window and draws 0 shapes.
    let esc = egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    let mut esc_out = egui_ctx.run_pass(raw_input(vec![esc]), |ui| {
        settings_ui::draw(ui, &mut common);
    });
    assert!(!common.settings_open, "Escape closes the settings window");
    assert!(esc_out.shapes.is_empty(), "closing via Escape emits 0 shapes");
    esc_out.textures_delta.clear();
}

#[test]
fn shell_flush_platform_and_overlay_forward_scaling_fullscreen_and_block_park_input() {
    let data = require_data!();
    let dir = temp_dir("flush");
    let cfg_path = dir.join("config.ini");
    let options = Options {
        seed: Some(1),
        config_path: Some(cfg_path),
        resizable_park_view: true,
        config: UserConfig::default(),
        ..Options::default()
    };
    let mut h = Headless::new(Shell::new(Common::new(data, None, options)), Size::new(1920, 1080));
    into_park(&mut h);
    h.shell.set_window_size(Some(Size::new(1920, 1080)));
    assert_eq!(h.shell.common.size, Size::new(960, 540));

    let mut ctx = Context::new(PACING);
    assert_eq!(ctx.scaling_mode(), ScalingMode::Integer);
    assert!(!ctx.fullscreen());

    // Shell::flush_platform forwards want_scaling_fit and want_fullscreen to Context.
    h.shell.common.want_scaling_fit = Some(true);
    h.shell.common.want_fullscreen = Some(true);
    h.shell.flush_platform(&mut ctx);
    assert_eq!(ctx.scaling_mode(), ScalingMode::Fit);
    assert!(ctx.fullscreen());
    assert_eq!(h.shell.common.want_scaling_fit, None);
    assert_eq!(h.shell.common.want_fullscreen, None);

    h.shell.common.want_scaling_fit = Some(false);
    h.shell.common.want_fullscreen = Some(false);
    h.shell.flush_platform(&mut ctx);
    assert_eq!(ctx.scaling_mode(), ScalingMode::Integer);
    assert!(!ctx.fullscreen());

    // Game::overlay draws settings, syncs resizable_park_view, and flushes platform requests.
    let egui_ctx = egui::Context::default();
    h.shell.common.settings_open = true;
    h.shell.common.options.resizable_park_view = false;
    h.shell.common.want_scaling_fit = Some(true);
    h.shell.common.want_fullscreen = Some(true);
    let mut out = egui_ctx.run_pass(raw_input(Vec::new()), |ui| {
        h.shell.overlay(ui, &mut ctx);
    });
    assert!(!out.shapes.is_empty(), "overlay draws settings shapes");
    out.textures_delta.clear();
    assert_eq!(h.shell.common.size, Size::DEFAULT, "overlay immediately syncs park view size");
    assert_eq!(ctx.scaling_mode(), ScalingMode::Fit, "overlay immediately flushes scaling_mode");
    assert!(ctx.fullscreen(), "overlay immediately flushes fullscreen");

    // While settings_open is true, pointer clicks and keys do not leak into the park view,
    // while lifecycle events (Focus, Resized) still update shell state.
    let before_origin = match &h.shell.screen {
        Screen::Park(p) => p.origin,
        other => unreachable!("expected park screen, got {}", other.name()),
    };
    let cmds_before = h.shell.common.commands.len();
    h.shell.event(
        &Event::PointerButton {
            pos: Point { x: 300, y: 240 },
            button: MouseButton::Left,
            pressed: true,
        },
        &mut ctx,
    );
    h.shell.event(
        &Event::Key(KeyEvent {
            key: Key::Right,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::default(),
            text: None,
        }),
        &mut ctx,
    );
    assert_eq!(ctx.cursor(), &Cursor::Default);
    assert_eq!(h.shell.common.commands.len(), cmds_before);
    let after_origin = match &h.shell.screen {
        Screen::Park(p) => p.origin,
        other => unreachable!("expected park screen, got {}", other.name()),
    };
    assert_eq!(after_origin, before_origin);

    h.shell.event(&Event::Focus(false), &mut ctx);
    assert!(!h.shell.common.active, "Focus(false) still delivered while settings_open");
    h.shell.event(&Event::Focus(true), &mut ctx);
    assert!(h.shell.common.active);
}
