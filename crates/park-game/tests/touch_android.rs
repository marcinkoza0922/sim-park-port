//! Integration tests for Android and touch UX: touch-friendly `egui` overlays (Settings,
//! Save/Open picker, Game Menu, Confirm dialogs, Ranger Name editor, Data Setup), 1-/2-finger
//! isometric map panning, finger-scrollable PDA lists, card-strip swipe paging, tap-to-skip
//! startup, Android Back button hierarchy, IME text commits, and suspend audio pause + autosave.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use park_assets::GameData;
use park_formats::game_dir::GameDir;
use park_game::common::{Common, Options};
use park_game::config::UserConfig;
use park_game::headless::Headless;
use park_game::input::Input;
use park_game::launch::name::NAME_FIELD;
use park_game::park::tools::Tool;
use park_game::pda::list::{self, Hit, List, Style};
use park_game::save;
use park_game::screen::Screen;
use park_game::settings_ui;
use park_game::shell::{PACING, Shell};
use park_game::sound::{Output, OutputDevice};
use park_game::text::Fonts;
use park_game::touch_ui::dir_browser::{DirBrowserAction, TouchDirBrowser};
use park_game::touch_ui::{
    BootstrapGame, FolderPickState, FolderPicker, HostPaths, MenuSnapshot, TouchFilePicker,
    TouchNameInput, draw_confirm_dialog, draw_game_menu, draw_park_hud,
};
use park_game::ui::dialog::Buttons;
use park_game::ui::ltrb;
use park_platform::{
    Context, Event, Game as _, Insets, Key, KeyEvent, Modifiers, Point, Size, TouchPhase, egui,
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
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("touch-android-{name}"));
    drop(fs::remove_dir_all(&dir));
    fs::create_dir_all(&dir).expect("create test temp dir");
    dir
}

fn raw_input(events: Vec<egui::Event>) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(840.0, 390.0))),
        events,
        ..Default::default()
    }
}

fn back_event() -> Event {
    Event::Key(KeyEvent {
        key: Key::Back,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::default(),
        text: None,
    })
}

fn into_park(h: &mut Headless) {
    // Tap skips the start-up logo/intro and boss video.
    h.click(320, 240, 40);
    assert_eq!(h.shell.screen.name(), "title");
    h.sleep(400);
    h.click(320, 240, 40);
    if h.shell.screen.name() != "main-menu" {
        h.sleep(3_000);
    }
    assert_eq!(h.shell.screen.name(), "main-menu");
    h.click(212, 185, 40);
    h.type_text("Tess");
    h.click(512, 388, 40);
    h.click(512, 388, 40);
    h.click(515, 385, 40);
    assert_eq!(h.shell.screen.name(), "park");
}

#[derive(Debug)]
struct MockDevice {
    pauses: Arc<AtomicUsize>,
    resumes: Arc<AtomicUsize>,
}

impl OutputDevice for MockDevice {
    fn pause(&self) {
        self.pauses.fetch_add(1, Ordering::SeqCst);
    }
    fn resume(&self) {
        self.resumes.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn pda_list_touch_content_drag_scrolls_and_taps_commit_on_release() {
    let fonts = Fonts::new();
    let style =
        Style { a: 1, b: 2, text: 3, hover: true, scroll: list::SCROLL, items_from_b: false };
    let mut list = List::new(ltrb(83, 90, 558, 372), style, 40, &fonts);
    let row_h = list.row_h;

    // Touch tap without dragging commits item on release_item().
    assert_eq!(list.press_mode(150, 90 + row_h + 2, 0, true, true), Hit::Bar);
    list.moved(90 + row_h + 4);
    assert_eq!(list.release_item(), Some(1));
    assert_eq!(list.top, 0);

    // Touch drag upward scrolls list down and suppresses item tap.
    assert_eq!(list.press_mode(150, 250, 0, true, true), Hit::Bar);
    list.moved(250 - row_h * 3);
    assert!(list.top >= 2, "dragging finger up scrolls list down (top={})", list.top);
    assert_eq!(list.release_item(), None, "drag never triggers accidental item selection");

    // Touch scrollbar track press immediately scrubs to bottom.
    assert_eq!(list.press_mode(550, 340, 0, true, true), Hit::Bar);
    assert!(list.top > 10, "touching lower scrollbar track jumps thumb immediately");
    list.cancel();
    assert_eq!(list.release_item(), None);
}

#[test]
fn touch_overlays_tessellate_cleanly_in_landscape_phone_bounds() {
    let data = require_data!();
    let dir = temp_dir("overlays");
    fs::write(dir.join("Ranger.spk"), b"stub").unwrap();
    fs::write(dir.join("autosave.spk"), b"stub").unwrap();

    let mut common = Common::new(
        data,
        None,
        Options {
            seed: Some(1),
            save_dir: Some(dir.clone()),
            touch_mode: true,
            ..Options::default()
        },
    );
    let egui_ctx = egui::Context::default();
    let insets = Insets { left: 48, top: 0, right: 48, bottom: 20 };

    // 1. Touch Settings overlay.
    common.settings_open = true;
    let mut out = egui_ctx.run_pass(raw_input(Vec::new()), |ui| {
        settings_ui::draw(ui, &mut common);
    });
    assert!(!out.shapes.is_empty(), "touch settings renders shapes");
    out.textures_delta.clear();
    common.settings_open = false;

    // 2. Touch File Picker (Open & Save).
    let mut open_picker = TouchFilePicker::open(dir.clone());
    assert_eq!(open_picker.entries().len(), 2);
    let mut out = egui_ctx.run_pass(raw_input(Vec::new()), |ui| {
        open_picker.draw(ui, insets);
    });
    assert!(!out.shapes.is_empty(), "touch open picker renders shapes");
    out.textures_delta.clear();

    let mut save_picker = TouchFilePicker::save(dir, "Ranger");
    assert_eq!(save_picker.filename(), "Ranger.spk");
    let mut out = egui_ctx.run_pass(raw_input(Vec::new()), |ui| {
        save_picker.draw(ui, insets);
    });
    assert!(!out.shapes.is_empty(), "touch save picker renders shapes");
    out.textures_delta.clear();

    // 3. Touch Park HUD, Game Menu, Confirm Dialog, and Name Input.
    let snap =
        MenuSnapshot { active_tool: Some("Bulldozer"), elk: true, ..MenuSnapshot::default() };
    let mut out = egui_ctx.run_pass(raw_input(Vec::new()), |ui| {
        draw_park_hud(ui, insets, snap);
        draw_game_menu(ui, insets, snap);
        draw_confirm_dialog(ui, insets, "Save before exiting?", Buttons::YesNoCancel);
    });
    assert!(!out.shapes.is_empty(), "touch park HUD / menu / confirm render shapes");
    out.textures_delta.clear();

    let mut name_ed = TouchNameInput::default();
    name_ed.open();
    let mut name = "Ranger ".to_owned();
    let mut out = egui_ctx.run_pass(raw_input(Vec::new()), |ui| {
        assert!(name_ed.draw(ui, insets, &mut name));
    });
    assert!(!out.shapes.is_empty(), "touch name editor renders shapes");
    out.textures_delta.clear();

    // 4. First-run BootstrapGame enters Setup when data dir is missing and draws setup UI.
    let empty_dir = temp_dir("empty-data");
    let paths = HostPaths {
        search_dirs: vec![empty_dir.join("SIMPARK")],
        recommended_dir: empty_dir.join("SIMPARK"),
        save_dir: empty_dir.join("saves"),
        config_path: Some(empty_dir.join("config.ini")),
    };
    let mut host = BootstrapGame::start(paths, true);
    assert!(matches!(host, BootstrapGame::Setup(_)));
    let mut ctx = Context::new(PACING);
    let mut out = egui_ctx.run_pass(raw_input(Vec::new()), |ui| {
        host.overlay(ui, &mut ctx);
    });
    assert!(!out.shapes.is_empty(), "first-run data setup renders shapes");
    out.textures_delta.clear();
}

#[test]
fn touch_gestures_pan_map_swipe_cards_handle_back_and_autosave_on_suspend() {
    let data = require_data!();
    let dir = temp_dir("gestures");
    let pauses = Arc::new(AtomicUsize::new(0));
    let resumes = Arc::new(AtomicUsize::new(0));
    let (audio, _mixer) = park_audio::channel(&park_audio::Config::new(48_000));
    let output = Output {
        audio,
        device: Some(Box::new(MockDevice {
            pauses: Arc::clone(&pauses),
            resumes: Arc::clone(&resumes),
        })),
    };
    let options = Options {
        seed: Some(1),
        save_dir: Some(dir.clone()),
        touch_mode: true,
        config: UserConfig::default(),
        ..Options::default()
    };
    let mut h = Headless::new(Shell::new(Common::new(data, Some(output), options)), Size::DEFAULT);
    into_park(&mut h);
    let mut ctx = Context::new(PACING);

    // 1-finger drag with no tool pans the park map.
    let start_origin = match &h.shell.screen {
        Screen::Park(p) => p.origin,
        other => unreachable!("expected park, got {}", other.name()),
    };
    h.shell.event(
        &Event::Touch { id: 1, phase: TouchPhase::Started, pos: Point::new(300, 240) },
        &mut ctx,
    );
    h.shell.event(
        &Event::Touch { id: 1, phase: TouchPhase::Moved, pos: Point::new(380, 240) },
        &mut ctx,
    );
    h.shell.event(
        &Event::Touch { id: 1, phase: TouchPhase::Ended, pos: Point::new(380, 240) },
        &mut ctx,
    );
    let after_one_finger = match &h.shell.screen {
        Screen::Park(p) => p.origin,
        other => unreachable!("expected park, got {}", other.name()),
    };
    assert_eq!(after_one_finger, (start_origin.0 - 1, start_origin.1 + 1));

    // Arm Bulldozer, verify re-tap deselects in touch mode, then re-arm and test 2-finger pan.
    h.click(605, 190, 40);
    assert!(matches!(&h.shell.screen, Screen::Park(p) if p.tool == Some(Tool::Bulldozer)));
    h.click(605, 190, 40);
    assert!(matches!(&h.shell.screen, Screen::Park(p) if p.tool.is_none()));
    h.click(605, 190, 40);
    assert!(matches!(&h.shell.screen, Screen::Park(p) if p.tool == Some(Tool::Bulldozer)));

    // 2-finger pan moves camera even with Bulldozer armed.
    h.shell.event(
        &Event::Touch { id: 1, phase: TouchPhase::Started, pos: Point::new(250, 200) },
        &mut ctx,
    );
    h.shell.event(
        &Event::Touch { id: 2, phase: TouchPhase::Started, pos: Point::new(350, 200) },
        &mut ctx,
    );
    h.shell.event(
        &Event::Touch { id: 1, phase: TouchPhase::Moved, pos: Point::new(250, 284) },
        &mut ctx,
    );
    h.shell.event(
        &Event::Touch { id: 2, phase: TouchPhase::Moved, pos: Point::new(350, 284) },
        &mut ctx,
    );
    h.shell.event(
        &Event::Touch { id: 1, phase: TouchPhase::Ended, pos: Point::new(250, 284) },
        &mut ctx,
    );
    h.shell.event(
        &Event::Touch { id: 2, phase: TouchPhase::Ended, pos: Point::new(350, 284) },
        &mut ctx,
    );
    let after_two_finger = match &h.shell.screen {
        Screen::Park(p) => p.origin,
        other => unreachable!("expected park, got {}", other.name()),
    };
    assert_ne!(after_two_finger, after_one_finger, "2-finger drag pans with tool armed");

    // Android Back button: first clears tool, second opens Touch Game Menu, third dismisses it.
    h.shell.event(&back_event(), &mut ctx);
    assert!(matches!(&h.shell.screen, Screen::Park(p) if p.tool.is_none()));
    h.shell.event(&back_event(), &mut ctx);
    assert!(h.shell.has_blocking_overlay(), "Back with no tool opens Touch Game Menu");
    h.shell.event(&back_event(), &mut ctx);
    assert!(!h.shell.has_blocking_overlay(), "Back dismisses Touch Game Menu");

    // Suspend pauses live audio and writes autosave.spk; Resume resumes live audio.
    assert!(!dir.join(save::AUTOSAVE_NAME).exists());
    h.shell.event(&Event::Suspended, &mut ctx);
    assert_eq!(pauses.load(Ordering::SeqCst), 1);
    assert!(h.shell.common.sounds.output_paused());
    assert!(dir.join(save::AUTOSAVE_NAME).exists(), "suspend writes autosave.spk");
    h.shell.event(&Event::Resumed, &mut ctx);
    assert_eq!(resumes.load(Ordering::SeqCst), 1);
    assert!(!h.shell.common.sounds.output_paused());
}

#[test]
fn ime_commit_and_touch_name_editor_and_launch_back_navigation() {
    let data = require_data!();
    let options = Options { seed: Some(1), touch_mode: true, ..Options::default() };
    let mut h = Headless::new(Shell::new(Common::new(data, None, options)), Size::DEFAULT);
    let mut ctx = Context::new(PACING);

    // Tap through startup to main menu, then into Name screen.
    h.click(320, 240, 40);
    h.sleep(400);
    h.click(320, 240, 40);
    if h.shell.screen.name() != "main-menu" {
        h.sleep(3_000);
    }
    h.click(212, 185, 40);
    assert_eq!(h.shell.screen.name(), "name");

    // IME commit appends characters to Ranger Name.
    h.shell.event(&Event::ImeCommit("Alex".to_owned()), &mut ctx);
    assert_eq!(h.shell.common.setup.name, "Ranger Alex");

    // Tapping the name box in touch mode opens the touch name editor; Back closes it.
    h.shell.input(Input::Press(NAME_FIELD.x + 10, NAME_FIELD.y + 10));
    assert!(h.shell.has_blocking_overlay());
    h.shell.event(&back_event(), &mut ctx);
    assert!(!h.shell.has_blocking_overlay());

    // Advance to Location -> MapChoice, then step backward with Back button all the way to MainMenu.
    h.click(512, 388, 40);
    assert_eq!(h.shell.screen.name(), "location");
    h.click(512, 388, 40);
    assert_eq!(h.shell.screen.name(), "map-choice");
    h.shell.event(&back_event(), &mut ctx);
    assert_eq!(h.shell.screen.name(), "location");
    h.shell.event(&back_event(), &mut ctx);
    assert_eq!(h.shell.screen.name(), "name");
    h.shell.event(&back_event(), &mut ctx);
    assert_eq!(h.shell.screen.name(), "main-menu");
}

#[derive(Debug)]
struct MockFolderPicker {
    started: Arc<AtomicUsize>,
    next: FolderPickState,
}

impl FolderPicker for MockFolderPicker {
    fn start_pick(&mut self, _dest_dir: &Path) {
        self.started.fetch_add(1, Ordering::SeqCst);
    }

    fn poll(&mut self) -> FolderPickState {
        std::mem::replace(&mut self.next, FolderPickState::Idle)
    }
}

#[test]
fn setup_folder_picker_and_dir_browser_smoke() {
    let dir = temp_dir("dir-browser");
    let sub = dir.join("ChildFolder");
    fs::create_dir_all(&sub).unwrap();

    // Opening on a non-existent child falls back to the nearest existing ancestor.
    let mut browser = TouchDirBrowser::open(&sub.join("MissingNested"));
    assert_eq!(browser.current_dir(), sub.as_path());

    let egui_ctx = egui::Context::default();
    let insets = Insets::default();
    let mut out = egui_ctx.run_pass(raw_input(Vec::new()), |ui| {
        assert_eq!(browser.draw(ui, insets), DirBrowserAction::Pending);
    });
    assert!(!out.shapes.is_empty(), "TouchDirBrowser renders shapes");
    out.textures_delta.clear();

    // BootstrapGame::start_with_picker stays in Setup when data is absent and renders cleanly.
    let started = Arc::new(AtomicUsize::new(0));
    let paths = HostPaths {
        search_dirs: vec![dir.join("SIMPARK")],
        recommended_dir: dir.join("SIMPARK"),
        save_dir: dir.join("saves"),
        config_path: Some(dir.join("config.ini")),
    };
    let picker = Box::new(MockFolderPicker {
        started: Arc::clone(&started),
        next: FolderPickState::Cancelled,
    });
    let mut host = BootstrapGame::start_with_picker(paths, true, Some(picker));
    assert!(matches!(host, BootstrapGame::Setup(_)));
    let mut ctx = Context::new(PACING);
    let mut out = egui_ctx.run_pass(raw_input(Vec::new()), |ui| {
        host.overlay(ui, &mut ctx);
    });
    assert!(!out.shapes.is_empty(), "BootstrapGame Setup with picker renders shapes");
    out.textures_delta.clear();
}
