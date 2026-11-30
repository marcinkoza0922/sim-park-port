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
use park_render::{Camera, Outline, ParkRenderer, Rect, demo, synthetic};
use park_sim::{ColourSet, InUse, Layers, ObjectType, ParkView, UsePhase, Vegetation};

/// The frames checked: name, vegetation, cold level, layers, cheat, and a loop entry every
/// fire is moved to (the sim advances them one per tick).
type Frame = (&'static str, Vegetation, u8, Layers, bool, Option<u8>);
const FRAMES: [Frame; 5] = [
    ("summer", Vegetation::Green, 0, Layers::ALL, false, None),
    ("summer later", Vegetation::Green, 0, Layers::ALL, false, Some(3)),
    ("autumn", Vegetation::Autumn, 1, Layers::ALL, false, None),
    ("winter", Vegetation::Winter, 3, Layers::ALL, false, None),
    ("hidden and cheat", Vegetation::Green, 0, Layers(0x7F & !0x01 & !0x08), true, None),
];

/// Re-recorded by 3S (wave 3 step 0): the fires show the sim's loop entry instead of a
/// wall-clock cycle, and "summer later" moves the fires instead of the clock.
const SYNTHETIC: [u64; 5] = [
    0xa964_f0fd_5e0a_23b1,
    0xe15d_4e2b_3022_c934,
    0x1548_1c1f_96bd_401a,
    0x29c4_a6f0_b231_e1ba,
    0xaa46_a84e_c2fe_c35e,
];
const SYNTHETIC_OVERVIEW: u64 = 0xa892_4317_ecfb_106b;
/// The English retail release (`SIMPARK.EXE` 1.0000).
const REAL: [u64; 5] = [
    0x5c13_fe61_d92f_cbf4,
    0x6980_c958_5b18_4a77,
    0xbef4_e3dc_b7a7_560a,
    0x067d_c4bc_983f_5b76,
    0x6bef_1856_815d_6f67,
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
        .map(|&(_, vegetation, cold_level, layers, beauregard, fire_frame)| {
            let mut view: ParkView = base.clone();
            (view.vegetation, view.cold_level, view.layers, view.beauregard) =
                (vegetation, cold_level, layers, beauregard);
            if let Some(frame) = fire_frame {
                let fires: Vec<_> =
                    ObjectType::FIRES.iter().flat_map(|&t| view.of_type(t)).collect();
                for id in fires {
                    let use_ = InUse { colours: ColourSet(0), phase: UsePhase::Using, frame };
                    view.edit_object(id, |s| s.in_use = Some(use_));
                }
            }
            let mut fb = Framebuffer::new(Size::new(640, 480));
            renderer.draw(&mut fb, &view, &camera());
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
