//! Golden frames: hashes of the showcase park rendered from the synthetic art and, when the
//! player's files are present, from the real art (only hashes are kept: rendered game art
//! is never committed). Plus one frame through the GPU presentation path against the CPU
//! reference.
//!
//! After an intended rendering change, run with `PARK_RENDER_BLESS=1` to print the new
//! hashes instead of checking them, and update the constants.
#![expect(clippy::print_stderr, reason = "skip notes and blessed hashes go to stderr")]

use std::sync::Arc;

use park_assets::GameData;
use park_platform::headless::Headless;
use park_platform::{Framebuffer, Palette, Size, Viewport, convert};
use park_render::{Camera, Outline, ParkRenderer, Rect, RenderTime, demo, synthetic};
use park_sim::{Layers, ParkView, Vegetation};

/// The frames checked: name, vegetation, cold level, layers, cheat, time in ms.
const FRAMES: [(&str, Vegetation, u8, Layers, bool, u32); 5] = [
    ("summer", Vegetation::Green, 0, Layers::ALL, false, 0),
    ("summer later", Vegetation::Green, 0, Layers::ALL, false, 1375),
    ("autumn", Vegetation::Autumn, 1, Layers::ALL, false, 0),
    ("winter", Vegetation::Winter, 3, Layers::ALL, false, 0),
    ("hidden and cheat", Vegetation::Green, 0, Layers(0x7F & !0x01 & !0x08), true, 0),
];

const SYNTHETIC: [u64; 5] = [
    0xb70b_e3df_7586_889b,
    0x77f9_bf37_01aa_de0e,
    0x60c5_d78f_133c_4d37,
    0x08bf_77a3_0dfb_39ed,
    0x1892_7aa8_58b1_0456,
];
const SYNTHETIC_OVERVIEW: u64 = 0xa892_4317_ecfb_106b;
/// The English retail release (`SIMPARK.EXE` 1.0000).
const REAL: [u64; 5] = [
    0xb693_6698_c2af_03ad,
    0x80df_4fa6_ed5d_9d63,
    0xf9c5_89f5_8556_5e0f,
    0xdfcf_c2ab_e199_eadc,
    0x80ea_4a7b_0c0f_7f06,
];

fn fnv(bytes: &[u8]) -> u64 {
    bytes
        .iter()
        .fold(0xcbf2_9ce4_8422_2325, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

fn camera() -> Camera {
    Camera::new(demo::ORIGIN, Rect::new(0, 0, 640, 480))
}

/// Renders every frame of [`FRAMES`] in order with one renderer (the colour table carries
/// over, as in the game) and returns the framebuffers.
fn frames(data: &Arc<GameData>) -> Vec<Framebuffer> {
    let mut renderer = ParkRenderer::new(Arc::clone(data));
    let base = demo::showcase(data);
    FRAMES
        .iter()
        .map(|&(_, vegetation, cold_level, layers, beauregard, ms)| {
            let mut view: ParkView = base.clone();
            (view.vegetation, view.cold_level, view.layers, view.beauregard) =
                (vegetation, cold_level, layers, beauregard);
            let mut fb = Framebuffer::new(Size::new(640, 480));
            renderer.draw(&mut fb, &view, &camera(), RenderTime(ms));
            let hovered = (demo::CENTRE.0 + 3, demo::CENTRE.1 + 3);
            renderer.draw_outline(&mut fb, &camera(), Outline { tile: hovered, footprint: 2 });
            fb
        })
        .collect()
}

fn check(what: &str, data: &Arc<GameData>, expected: &[u64; 5]) {
    let got: Vec<u64> = frames(data).iter().map(|fb| fnv(fb.pixels())).collect();
    if std::env::var_os("PARK_RENDER_BLESS").is_some() {
        eprintln!("{what}: {got:#018x?}");
        return;
    }
    for ((name, ..), (got, want)) in FRAMES.iter().zip(got.iter().zip(expected)) {
        assert_eq!(got, want, "{what} frame {name:?}: {got:#018x}");
    }
}

#[test]
fn synthetic_frames_match() {
    let data = Arc::new(synthetic::game_data().unwrap());
    check("synthetic", &data, &SYNTHETIC);
    let renderer = ParkRenderer::new(Arc::clone(&data));
    let overview = renderer.overview(&demo::showcase(&data), Layers::ALL, 93);
    if std::env::var_os("PARK_RENDER_BLESS").is_some() {
        eprintln!("synthetic overview: {:#018x}", fnv(&overview));
    } else {
        assert_eq!(fnv(&overview), SYNTHETIC_OVERVIEW, "overview");
    }
}

#[test]
fn real_frames_match() {
    let Ok(data) = GameData::locate(None) else {
        eprintln!("skipping: no game data");
        return;
    };
    check("real", &Arc::new(data), &REAL);
}

#[test]
fn gpu_presentation_matches_the_cpu_reference() {
    let mut gpu = match Headless::new() {
        Ok(gpu) => {
            eprintln!("headless GPU adapter: {}", gpu.adapter());
            gpu
        }
        Err(e) if std::env::var_os("PARK_REQUIRE_GPU").is_none() => {
            eprintln!("skipping: no GPU adapter ({e})");
            return;
        }
        Err(e) => panic!("{e}"),
    };
    let data = Arc::new(synthetic::game_data().unwrap());
    let fb = frames(&data).swap_remove(0);
    let palette = Palette::new(*data.palette().colors());
    for target in [Size::new(640, 480), Size::new(1280, 960)] {
        let viewport = Viewport::fit(fb.size(), target);
        let rgba = gpu.render(&fb, &palette, &viewport, [0, 0, 0]).unwrap();
        let cpu = convert::render(&fb, &palette, &viewport, [0, 0, 0]);
        assert!(rgba == cpu, "GPU and CPU differ at {target:?} on {}", gpu.adapter());
    }
}
