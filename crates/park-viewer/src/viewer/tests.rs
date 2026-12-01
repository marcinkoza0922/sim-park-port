use park_formats::palette::PALETTE_LEN;
use park_formats::spd::Builder;
use park_platform::headless::{self, Backend, OutputSize, Rendered, Screenshot};
use park_platform::{Config, Modifiers};

use super::*;

/// A `width` × `height` sprite filled with `color` (runs of up to 256 pixels).
fn sprite(width: u16, height: u16, color: u8) -> Vec<u8> {
    let mut body = Vec::new();
    for v in [width, height, 0, 0] {
        body.extend_from_slice(&v.to_le_bytes());
    }
    body.push(0); // key
    let mut row = Vec::new();
    let mut left = width;
    while left > 0 {
        let run = left.min(256);
        row.extend_from_slice(&[2, u8::try_from(run - 1).unwrap(), color]);
        left -= run;
    }
    for _ in 0..height {
        body.extend_from_slice(&u16::try_from(row.len() + 2).unwrap().to_le_bytes());
        body.extend_from_slice(&row);
    }
    while (body.len() + 4) % 4 != 0 {
        body.push(0);
    }
    let mut out = u32::try_from(body.len()).unwrap().to_le_bytes().to_vec();
    out.extend(body);
    out
}

fn catalog() -> Catalog {
    let mut b = Builder::new();
    b.group(ResourceType::OBJECT_TABLE, 1, Vec::new());
    b.group(
        ResourceType::ANIMATION,
        10,
        vec![Some(b"Animal\r\nBaseID\t10\r\nSpeed\t2\r\n".to_vec())],
    );
    b.group(
        ResourceType::SPRITE,
        10,
        vec![Some(sprite(4, 2, 1)), None, Some(sprite(3, 3, 2)), Some(sprite(2, 2, 3))],
    );
    // Entry 0 is 768 bytes long but a sprite like any other (a 4 × 151 fill).
    let sprite_768 = sprite(4, 151, 5);
    assert_eq!(sprite_768.len(), PALETTE_LEN);
    b.group(ResourceType::SPRITE, 20, vec![Some(sprite_768), Some(sprite(640, 480, 4))]);
    b.group(ResourceType::PALETTE, 0, vec![Some(vec![9; PALETTE_LEN])]);
    let main = Archive::parse(b.build()).unwrap();
    let empty = || Archive::parse(Builder::new().build()).unwrap();
    let data = park_assets::GameData::from_archives([main, empty(), empty(), empty()]).unwrap();
    Catalog::from_data(data).unwrap()
}

fn options() -> Options {
    Options {
        archive: None,
        group: None,
        kind: None,
        frame: 0,
        palette: None,
        view: View::Sprite,
        help: false,
        playing: false,
        fps: 10,
        zoom: 2,
        hotspot: true,
        background: Background::Checker,
        list: true,
        raw: false,
    }
}

fn press(v: &mut Viewer, key: Key, shift: bool) -> Context {
    let mut ctx = Context::new(park_platform::Pacing::PerFrame);
    let modifiers = Modifiers { shift, ..Modifiers::default() };
    let event = KeyEvent { key, pressed: true, repeat: false, modifiers, text: None };
    v.event(&Event::Key(event), &mut ctx);
    ctx
}

fn draw(v: &mut Viewer, size: Size) -> Framebuffer {
    let mut fb = Framebuffer::new(size);
    let mut palette = Palette::default();
    v.draw(&mut fb, &mut palette);
    fb
}

#[test]
fn starts_on_the_first_sprite_group() {
    let v = Viewer::new(catalog(), &options()).unwrap();
    assert_eq!(v.current_group().map(|g| (g.kind, g.id)), Some((ResourceType::SPRITE, 10)));
    let entries: Vec<usize> = v.frames.iter().map(|f| f.entry).collect();
    assert_eq!(entries, [0, 2, 3]);
    let names: Vec<&str> = v.catalog.palettes.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["screen", "master", "grey"]);
}

#[test]
fn options_pick_group_kind_palette_and_frame() {
    let opts =
        Options { group: Some(10), kind: Some(1), palette: Some("grey".into()), ..options() };
    let v = Viewer::new(catalog(), &opts).unwrap();
    assert_eq!(v.current_group().map(|g| g.kind), Some(ResourceType::ANIMATION));
    assert_eq!(v.palette, 2);
    let v = Viewer::new(catalog(), &Options { group: Some(10), frame: 9, ..options() }).unwrap();
    assert_eq!((v.current_group().map(|g| g.kind), v.frame), (Some(ResourceType::SPRITE), 2));
    Viewer::new(catalog(), &Options { group: Some(99), ..options() }).unwrap_err();
    Viewer::new(catalog(), &Options { palette: Some("nope".into()), ..options() }).unwrap_err();
    Viewer::new(catalog(), &Options { archive: Some("rizzo".into()), ..options() }).unwrap_err();
}

#[test]
fn keys_navigate_groups_frames_and_palettes() {
    let mut v = Viewer::new(catalog(), &options()).unwrap();
    press(&mut v, Key::Left, false);
    assert_eq!(v.frame, 2, "wraps backwards");
    press(&mut v, Key::Right, false);
    assert_eq!(v.frame, 0);
    press(&mut v, Key::Down, false);
    assert_eq!(v.current_group().map(|g| g.id), Some(20));
    assert_eq!(v.frames.len(), 2, "the 768-byte sprite is a frame");
    assert_eq!(v.current_sprite().map(|(f, s)| (f.id, s.height)), Some((20, 151)));
    press(&mut v, Key::End, false);
    assert_eq!(v.group, 4, "the object table group is listed too");
    press(&mut v, Key::Home, false);
    assert_eq!(v.group, 0);
    press(&mut v, Key::Character('c'), false);
    assert_eq!(v.palette, 1);
    press(&mut v, Key::Character('c'), true);
    press(&mut v, Key::Character('c'), true);
    assert_eq!(v.palette, 2, "wraps backwards");
    press(&mut v, Key::Character('z'), false);
    assert_eq!(v.zoom, 3);
    press(&mut v, Key::Character('p'), false);
    assert_eq!(v.view, View::Palette);
    press(&mut v, Key::Character('h'), false);
    assert!(v.help);
    assert!(!press(&mut v, Key::Escape, false).quit_requested(), "Esc closes help first");
    assert!(!v.help);
    assert!(press(&mut v, Key::Character('q'), false).quit_requested());
}

#[test]
fn animation_follows_the_tick_rate() {
    let mut v = Viewer::new(catalog(), &options()).unwrap();
    press(&mut v, Key::Space, false);
    let mut ctx = Context::new(park_platform::Pacing::fixed(60.0));
    for _ in 0..12 {
        v.update(&mut ctx);
    }
    assert_eq!(v.frame, 2, "10 fps at 60 ticks/s: one frame per 6 ticks");
    for _ in 0..6 {
        v.update(&mut ctx);
    }
    assert_eq!(v.frame, 0, "loops");
}

#[test]
fn mouse_selects_rows_and_wheel_scrolls() {
    let mut v = Viewer::new(catalog(), &options()).unwrap();
    draw(&mut v, Size::DEFAULT);
    let mut ctx = Context::new(park_platform::Pacing::PerFrame);
    let click = |pos| Event::PointerButton { pos, button: MouseButton::Left, pressed: true };
    v.event(&click(Point::new(10, 12 + 2 + 2 * 10 + 3)), &mut ctx);
    assert_eq!(v.group, 2);
    v.event(&click(Point::new(400, 200)), &mut ctx);
    assert!(v.playing, "clicking the image toggles playback");
    v.event(&Event::PointerMoved { pos: Point::new(400, 200), inside: true }, &mut ctx);
    v.event(&Event::Wheel { x: 0.0, y: -1.0 }, &mut ctx);
    assert!(!v.playing);
    let right =
        Event::PointerButton { pos: Point::new(1, 1), button: MouseButton::Right, pressed: true };
    v.event(&right, &mut ctx);
    assert_eq!(v.palette, 1);
}

#[test]
fn draws_at_any_size_without_panicking() {
    for view in [View::Sprite, View::Palette] {
        for help in [false, true] {
            let opts = Options { view, help, zoom: 8, ..options() };
            let mut v = Viewer::new(catalog(), &opts).unwrap();
            for group in 0..4 {
                v.select_group(group);
                for size in
                    [Size::new(1, 1), Size::new(37, 21), Size::DEFAULT, Size::new(1024, 700)]
                {
                    draw(&mut v, size);
                }
            }
        }
    }
}

#[test]
fn headless_capture_uses_the_shown_palette() {
    let dir = std::env::temp_dir().join(format!("park-viewer-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let shot =
        Screenshot { path: dir.join("v.png"), size: OutputSize::Scale(2), backend: Backend::Cpu };
    let mut v = Viewer::new(catalog(), &Options { group: Some(20), ..options() }).unwrap();
    let config = Config { framebuffer: Size::new(320, 200), ..Config::default() };
    let (rendered, size) = headless::capture(&mut v, &config, 0, &shot).unwrap();
    assert_eq!((rendered, size), (Rendered::Cpu, Size::new(640, 400)));
    assert!(std::fs::read(&shot.path).unwrap().starts_with(b"\x89PNG"));
    std::fs::remove_dir_all(dir).unwrap();
}

/// Draws every group of the player's archives, when they're available.
#[test]
fn draws_every_group_of_the_game_data() {
    let Ok(catalog) = Catalog::open(None) else {
        eprintln!("skipped: no SimPark files found (set SIMPARK_DIR)");
        return;
    };
    let mut v = Viewer::new(catalog, &options()).unwrap();
    let mut groups = 0;
    for archive in 0..v.catalog.archives.len() {
        v.archive = archive;
        for group in 0..v.archive().groups().len() {
            v.select_group(group);
            v.frame = v.frame_count().saturating_sub(1);
            if v.current_group().is_some_and(|g| structured::supports_structured(g.kind))
                && let Some(formatted) = v.format_current_entry(60)
            {
                assert_eq!(
                    formatted.mode,
                    structured::DisplayMode::Parsed,
                    "{} group {:?} entry {} failed structured parse",
                    v.loaded().name,
                    v.current_group().map(|g| (g.kind, g.id)),
                    v.frame
                );
            }
            draw(&mut v, Size::DEFAULT);
            groups += 1;
        }
    }
    assert!(groups > 300, "{groups}");
}

fn text_catalog() -> Catalog {
    let mut b = Builder::new();
    b.group(ResourceType::OBJECT_TABLE, 1, Vec::new());
    b.group(ResourceType::PALETTE, 0, vec![Some(vec![9; PALETTE_LEN])]);
    let mut long_email = b"*\r\nRanger\r\nLong Report\r\n".to_vec();
    let body =
        (1..=60).map(|i| format!("Paragraph line number {i}.")).collect::<Vec<_>>().join("|");
    long_email.extend_from_slice(body.as_bytes());
    long_email.extend_from_slice(b"\r\n");
    b.group(ResourceType::EMAIL, 50, vec![Some(long_email)]);
    b.group(
        ResourceType::ENCYCLOPEDIA,
        13001,
        vec![Some(
            b"Test Pine\r\n*\r\nPinus testus\r\n*\r\nA pine tree.\r\n*\r\nLikes sun.\r\n*\r\n\
              I Attract\r\nSquirrel\r\n*\r\n"
                .to_vec(),
        )],
    );
    let main = Archive::parse(b.build()).unwrap();
    let empty = || Archive::parse(Builder::new().build()).unwrap();
    let data = park_assets::GameData::from_archives([main, empty(), empty(), empty()]).unwrap();
    Catalog::from_data(data).unwrap()
}

#[test]
fn raw_toggle_and_text_scrolling_work_without_breaking_group_nav() {
    let opts = Options { group: Some(50), kind: Some(ResourceType::EMAIL.0), ..options() };
    let mut v = Viewer::new(text_catalog(), &opts).unwrap();
    assert!(!v.raw, "starts in parsed structured mode");
    let fb_parsed = draw(&mut v, Size::DEFAULT);

    // Scroll down with J, page down with Shift+J, and up with K without changing groups.
    let start_group = v.group;
    press(&mut v, Key::Character('j'), false);
    assert_eq!(v.text_scroll, 1);
    assert_eq!(v.group, start_group);
    let fb_scrolled = draw(&mut v, Size::DEFAULT);
    assert_ne!(fb_parsed, fb_scrolled, "scrolling changes the rendered text");

    press(&mut v, Key::Character('j'), true);
    assert!(v.text_scroll > 5, "Shift+J scrolls by a page: {}", v.text_scroll);
    press(&mut v, Key::Character('k'), false);
    let after_k = v.text_scroll;
    press(&mut v, Key::Up, true);
    assert_eq!(v.text_scroll, after_k - 1, "Shift+Up scrolls text up");
    assert_eq!(v.group, start_group);

    // Mouse wheel over the main area scrolls text instead of stepping frames.
    let mut ctx = Context::new(park_platform::Pacing::PerFrame);
    v.event(&Event::PointerMoved { pos: Point::new(400, 200), inside: true }, &mut ctx);
    let before_wheel = v.text_scroll;
    v.event(&Event::Wheel { x: 0.0, y: 1.0 }, &mut ctx);
    assert_eq!(v.text_scroll, before_wheel.saturating_sub(WHEEL_ROWS));

    // Toggle to raw mode with R: resets scroll and renders raw text differently from parsed.
    press(&mut v, Key::Character('r'), false);
    assert!(v.raw);
    assert_eq!(v.text_scroll, 0);
    let fb_raw = draw(&mut v, Size::DEFAULT);
    assert_ne!(fb_parsed, fb_raw, "raw view differs from structured view");

    // Plain Up/Down still navigate groups and reset scroll.
    press(&mut v, Key::Character('r'), false);
    press(&mut v, Key::Character('j'), false);
    assert_eq!(v.text_scroll, 1);
    press(&mut v, Key::Up, false);
    assert_ne!(v.group, start_group, "Up still navigates the group list");
    assert_eq!(v.text_scroll, 0, "changing groups resets text scroll");
}
