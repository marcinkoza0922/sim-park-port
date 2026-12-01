//! The GPU pipeline against the CPU reference, pixel for pixel. GPU checks are skipped (with
//! a note) on machines without any adapter; set `PARK_REQUIRE_GPU=1` to fail instead.
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    clippy::print_stderr,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    reason = "test helpers: failing loudly is the point; values are small by construction"
)]

use park_platform::headless::{self, Backend, Headless, OutputSize, Rendered, Screenshot};
use park_platform::{
    Config, Context, Framebuffer, Game, Palette, ScalingMode, Size, Viewport, convert,
};

fn gpu() -> Option<Headless> {
    match Headless::new() {
        Ok(gpu) => {
            eprintln!("headless GPU adapter: {}", gpu.adapter());
            Some(gpu)
        }
        Err(e) if std::env::var_os("PARK_REQUIRE_GPU").is_none() => {
            let cause = std::error::Error::source(&e).map_or_else(String::new, ToString::to_string);
            eprintln!("skipping GPU checks: {e} ({cause})");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

/// Every index somewhere, in a pattern that shows off-by-one errors in scaling.
fn pattern(size: Size, seed: u32) -> Framebuffer {
    let pixels = (0..size.height)
        .flat_map(|y| (0..size.width).map(move |x| (x * 7 + y * 13 + seed) as u8))
        .collect();
    Framebuffer::from_pixels(size, pixels).unwrap()
}

fn palette(seed: u8) -> Palette {
    let mut colors = [[0; 3]; 256];
    for (i, c) in colors.iter_mut().enumerate() {
        let i = i as u8;
        *c = [i, i.wrapping_mul(3).wrapping_add(seed), 255 - i];
    }
    Palette::new(colors)
}

fn assert_same(gpu: &[u8], cpu: &[u8], size: Size, what: &str) {
    assert_eq!(gpu.len(), cpu.len(), "{what}: length");
    if let Some(i) = gpu.chunks(4).zip(cpu.chunks(4)).position(|(g, c)| g != c) {
        let (x, y) = (i as u32 % size.width, i as u32 / size.width);
        panic!(
            "{what}: first difference at ({x}, {y}): gpu {:?}, cpu {:?}",
            &gpu[i * 4..i * 4 + 4],
            &cpu[i * 4..i * 4 + 4]
        );
    }
}

#[test]
fn gpu_matches_cpu_reference() {
    let Some(mut gpu) = gpu() else { return };
    let border = [12, 34, 56];
    let cases = [
        (Size::new(640, 480), Size::new(640, 480)),   // 1:1
        (Size::new(640, 480), Size::new(1920, 1080)), // ×2, pillarbox and letterbox
        (Size::new(64, 48), Size::new(203, 151)),     // ×3, odd border
        (Size::new(640, 480), Size::new(600, 400)),   // cropped at ×1
        (Size::new(37, 5), Size::new(300, 41)),       // odd framebuffer width (R8 rows)
    ];
    for (i, (fb_size, target)) in cases.into_iter().enumerate() {
        let fb = pattern(fb_size, i as u32);
        let pal = palette(i as u8);
        let viewport = Viewport::fit(fb_size, target);
        let what = format!("{fb_size:?} in {target:?}");
        let rgba = gpu.render(&fb, &pal, &viewport, border).unwrap();
        assert_same(&rgba, &convert::render(&fb, &pal, &viewport, border), target, &what);
    }
}

#[test]
fn gpu_matches_cpu_reference_in_fit_mode() {
    let Some(mut gpu) = gpu() else { return };
    let border = [12, 34, 56];
    let cases = [
        (Size::new(640, 480), Size::new(1366, 768)), // 16:9 laptop (1024×768)
        (Size::new(640, 480), Size::new(1920, 1080)), // 16:9 desktop (1440×1080)
        (Size::new(640, 480), Size::new(1080, 2400)), // portrait phone (1080×810)
        (Size::new(640, 480), Size::new(800, 600)),  // 4:3 non-integer 1.25×
        (Size::new(640, 480), Size::new(300, 200)),  // downscaled odd fit
        (Size::new(64, 48), Size::new(203, 151)),    // odd dimensions
        (Size::new(37, 5), Size::new(300, 41)),      // odd framebuffer width
        (Size::new(7, 5), Size::new(31, 23)),        // small prime dimensions
    ];
    for (i, (fb_size, target)) in cases.into_iter().enumerate() {
        let fb = pattern(fb_size, (i as u32) + 100);
        let pal = palette((i as u8).wrapping_add(17));
        let viewport = Viewport::fit_with(fb_size, target, ScalingMode::Fit);
        let what = format!("fit {fb_size:?} in {target:?} (dest {:?})", viewport.dest_size);
        let rgba = gpu.render(&fb, &pal, &viewport, border).unwrap();
        assert_same(&rgba, &convert::render(&fb, &pal, &viewport, border), target, &what);
    }
}

#[test]
fn palette_and_size_changes_between_frames() {
    let Some(mut gpu) = gpu() else { return };
    let target = Size::new(320, 240);
    let mut fb = pattern(Size::new(160, 120), 1);
    for frame in 0..3u8 {
        let mut pal = palette(frame);
        pal.set(0, [frame * 80, 0, 0]); // colour cycling: one entry changes per frame
        if frame == 2 {
            fb = pattern(Size::new(100, 60), 2);
        }
        let viewport = Viewport::fit(fb.size(), target);
        let rgba = gpu.render(&fb, &pal, &viewport, [0; 3]).unwrap();
        let cpu = convert::render(&fb, &pal, &viewport, [0; 3]);
        assert_same(&rgba, &cpu, target, &format!("frame {frame}"));
    }
}

struct Stripes {
    ticks: u32,
}

impl Game for Stripes {
    fn update(&mut self, _: &mut Context) {
        self.ticks += 1;
    }

    fn draw(&mut self, fb: &mut Framebuffer, palette: &mut Palette) {
        *palette = self::palette(0);
        for y in 0..fb.height() {
            fb.fill_rect(0, y.cast_signed(), fb.width(), 1, (y + self.ticks) as u8);
        }
    }
}

#[test]
fn capture_writes_a_png() {
    let dir = std::env::temp_dir().join(format!("park-platform-capture-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let config = Config { framebuffer: Size::new(32, 16), ..Config::default() };
    let mut shots = Vec::new();
    for (name, backend) in [("cpu.png", Backend::Cpu), ("auto.png", Backend::Auto)] {
        let shot = Screenshot { path: dir.join(name), size: OutputSize::Scale(2), backend };
        let mut game = Stripes { ticks: 0 };
        let (rendered, size) = headless::capture(&mut game, &config, 5, &shot).unwrap();
        assert_eq!(game.ticks, 5);
        assert_eq!(size, Size::new(64, 32));
        if backend == Backend::Cpu {
            assert_eq!(rendered, Rendered::Cpu);
        }
        shots.push(std::fs::read(&shot.path).unwrap());
    }
    assert!(shots[0].starts_with(b"\x89PNG"));
    // Same pixels and the same encoder, so the files are identical.
    assert_eq!(shots[0], shots[1]);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn capture_respects_fit_scaling_mode() {
    let dir =
        std::env::temp_dir().join(format!("park-platform-capture-fit-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let config = Config {
        framebuffer: Size::new(32, 24),
        scaling: ScalingMode::Fit,
        border: [10, 20, 30],
        ..Config::default()
    };
    let target = Size::new(100, 50);
    let mut shots = Vec::new();
    for (name, backend) in [("cpu.png", Backend::Cpu), ("auto.png", Backend::Auto)] {
        let shot = Screenshot { path: dir.join(name), size: OutputSize::Window(target), backend };
        let mut game = Stripes { ticks: 0 };
        let (_, size) = headless::capture(&mut game, &config, 2, &shot).unwrap();
        assert_eq!(size, target);
        shots.push(std::fs::read(&shot.path).unwrap());
    }
    assert!(shots[0].starts_with(b"\x89PNG"));
    assert_eq!(shots[0], shots[1]);
    std::fs::remove_dir_all(dir).unwrap();
}
