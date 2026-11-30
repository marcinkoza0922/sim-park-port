//! Renders the showcase park headless to PNGs, one per look, plus the overview, and times a
//! full repaint.
//!
//! ```text
//! cargo run --release -p park-render --example render_park -- [OUT_DIR] [--synthetic]
//! ```
//!
//! Uses the player's game files (`$SIMPARK_DIR`, then `./SIMPARK`), or the synthetic art with
//! `--synthetic`. Writes to `target/scratch/render_park` by default. Never commit the
//! output of a real-data run: it is derived from the game's art.

use std::error::Error;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use park_assets::GameData;
use park_platform::{Framebuffer, Palette, Size, convert, headless};
use park_render::{
    Camera, OVERVIEW_BG_MAP_WINDOW, OVERVIEW_BG_SETUP, OVERVIEW_SIZE, Outline, ParkRenderer, Rect,
    RenderTime, demo, synthetic,
};
use park_sim::{
    Axis, Climate, ColourSet, Command, Creature, Difficulty, Facing, Layers, Motion, ObjectType,
    ParkView, PlacedObject, Sim, Tables, Tile, Vegetation,
};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let synthetic_data = args.iter().any(|a| a == "--synthetic");
    let out = args
        .iter()
        .find(|a| !a.starts_with("--"))
        .map_or_else(|| PathBuf::from("target/scratch/render_park"), PathBuf::from);
    std::fs::create_dir_all(&out)?;
    let data =
        Arc::new(if synthetic_data { synthetic::game_data()? } else { GameData::locate(None)? });
    let palette = Palette::new(*data.palette().colors());
    let mut renderer = ParkRenderer::new(Arc::clone(&data));
    let base = demo::showcase(&data);
    let camera = Camera::new(demo::ORIGIN, Rect::new(0, 0, 640, 480));
    let mut fb = Framebuffer::new(Size::DEFAULT);
    let mut stdout = std::io::stdout().lock();

    let looks: [(&str, Vegetation, u8, Layers, bool); 6] = [
        ("summer", Vegetation::Green, 0, Layers::ALL, false),
        ("autumn", Vegetation::Autumn, 1, Layers::ALL, false),
        ("winter", Vegetation::Winter, 3, Layers::ALL, false),
        ("snow2", Vegetation::Winter, 2, Layers::ALL, false),
        ("hidden", Vegetation::Green, 0, Layers(0x7F & !0x01 & !0x08), false),
        ("beauregard", Vegetation::Green, 0, Layers::ALL, true),
    ];
    for (name, vegetation, cold_level, layers, beauregard) in looks {
        let mut view = base.clone();
        (view.vegetation, view.cold_level, view.layers, view.beauregard) =
            (vegetation, cold_level, layers, beauregard);
        renderer.draw(&mut fb, &view, &camera, RenderTime(1000));
        if name == "summer" {
            let (x, y) = (demo::CENTRE.0 + 3, demo::CENTRE.1 + 3);
            renderer.draw_outline(&mut fb, &camera, Outline { tile: (x, y), footprint: 2 });
        }
        let path = out.join(format!("{name}.png"));
        save(&path, &fb, &palette)?;
        writeln!(stdout, "wrote {}", path.display())?;
    }

    let overview = renderer.overview(&base, Layers::ALL, OVERVIEW_BG_MAP_WINDOW);
    let side = u32::try_from(OVERVIEW_SIZE)?;
    let image = Framebuffer::from_pixels(Size::new(side, side), overview).ok_or("overview size")?;
    let path = out.join("overview.png");
    save(&path, &image, &palette)?;
    writeln!(stdout, "wrote {}", path.display())?;

    let frames = 200u32;
    let start = Instant::now();
    for i in 0..frames {
        renderer.draw(&mut fb, &base, &camera, RenderTime(i * 125));
    }
    let per_frame = start.elapsed() / frames;
    writeln!(stdout, "full 640x480 repaint, showcase: {per_frame:?} per frame ({frames} frames)")?;

    // A worst case: a tree on every tile in view and an animal walking on each of them.
    let dense = dense_park()?;
    let start = Instant::now();
    for i in 0..frames {
        renderer.draw(&mut fb, &dense, &camera, RenderTime(i * 125));
    }
    let per_frame = start.elapsed() / frames;
    writeln!(stdout, "full 640x480 repaint, dense: {per_frame:?} per frame ({frames} frames)")?;
    save(&out.join("dense.png"), &fb, &palette)?;

    // A park from the sim's map generator, with a few things placed through commands.
    let sim = generated_park(&data);
    let view = sim.view();
    let camera = Camera::new(view.start_origin, Rect::new(0, 0, 640, 480));
    renderer.draw(&mut fb, view, &camera, RenderTime(0));
    save(&out.join("generated.png"), &fb, &palette)?;
    let preview = renderer.overview(view, Layers::ALL, OVERVIEW_BG_SETUP);
    let image = Framebuffer::from_pixels(Size::new(side, side), preview).ok_or("overview size")?;
    save(&out.join("generated-overview.png"), &image, &palette)?;
    writeln!(stdout, "wrote generated.png and generated-overview.png")?;
    Ok(())
}

/// A generated map (seed 1) with a new park on it: a path, trees and a swingset near the
/// view's centre.
fn generated_park(data: &GameData) -> Sim {
    let mut sim = Sim::new(Tables::from_game_data(data), 1);
    sim.apply(Command::NewMap);
    sim.apply(Command::NewPark {
        name: "Generated".into(),
        difficulty: Difficulty::Easy,
        climate: Climate::Maritime,
    });
    let (ox, oy) = sim.view().start_origin;
    let (cx, cy) = (ox + 9, oy + 2);
    let mut place = |n: u16, x: i32, y: i32| {
        if let Some(tile) = Tile::new(x, y) {
            sim.apply(Command::Place { object_type: ObjectType(n), tile });
        }
    };
    for u in -4..=4 {
        place(ObjectType::PATH.0, cx + u, cy);
    }
    place(177, cx, cy - 1);
    place(187, cx + 2, cy - 1);
    for (i, n) in [3, 9, 15, 21, 27, 33].into_iter().enumerate() {
        let i = i32::try_from(i).unwrap_or(0);
        place(n, cx - 3 + i, cy + 3);
        place(n, cx - 4 + i, cy - 4);
    }
    sim
}

fn dense_park() -> Result<ParkView, park_sim::PlaceError> {
    let mut view = ParkView::new();
    let (cx, cy) = demo::CENTRE;
    let tiles = (-14..=14).flat_map(|u| (-14..=14).map(move |v| (u, v)));
    let kinds = [(3, 101), (9, 110), (15, 123), (21, 0)].into_iter().cycle();
    for (i, ((u, v), (n, animal))) in tiles.zip(kinds).enumerate() {
        let Some(anchor) = Tile::new(cx + u, cy + v) else { continue };
        let tree = PlacedObject {
            object_type: ObjectType(n),
            anchor,
            footprint: 1,
            dead: false,
            joins: 0,
            in_use: None,
        };
        view.insert_object(tree)?;
        view.insert_creature(Creature {
            object_type: ObjectType(animal),
            tile: anchor,
            progress: u8::try_from(i % 49).unwrap_or(24),
            facing: Facing(u8::try_from(i % 8 + 1).unwrap_or(1)),
            motion: Motion::Walking {
                axis: if i % 2 == 0 { Axis::X } else { Axis::Y },
                toward: true,
            },
            colours: Some(ColourSet(u8::try_from(i % 66).unwrap_or(0))),
        });
    }
    Ok(view)
}

fn save(path: &Path, fb: &Framebuffer, palette: &Palette) -> Result<(), Box<dyn Error>> {
    headless::write_png(path, fb.size(), &convert::to_rgba(fb, palette))?;
    Ok(())
}
