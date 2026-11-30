//! The X display the game runs on, and the game's window on it.

use std::fs;

use anyhow::{Context as _, Result, bail};
use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, MapState, Window};
use x11rb::rust_connection::RustConnection;

/// Title of the game's top-level window.
pub const WINDOW_TITLE: &str = "SimPark";

/// The game's logical screen size; all game coordinates are in this space.
pub const GAME_W: u16 = 640;
pub const GAME_H: u16 = 480;

/// A connection to the game's display with the game window located.
#[derive(Debug)]
pub struct GameWindow {
    pub conn: RustConnection,
    pub root: Window,
    pub window: Window,
    /// Top-left of the window's content in root coordinates.
    pub origin: (i16, i16),
    pub width: u16,
    pub height: u16,
}

impl GameWindow {
    /// Connects to `display` (e.g. `:2`) and finds the largest viewable window titled
    /// [`WINDOW_TITLE`].
    pub fn find(display: &str) -> Result<Self> {
        let (conn, screen) = x11rb::connect(Some(display))
            .with_context(|| format!("connecting to X display {display}"))?;
        let root = conn.setup().roots.get(screen).context("X screen missing")?.root;
        let mut best: Option<(u32, Window)> = None;
        let mut stack = vec![(root, 0_u8)];
        while let Some((parent, depth)) = stack.pop() {
            for child in conn.query_tree(parent)?.reply()?.children {
                // Menus and boxes can close during the walk; X then answers a request about
                // them with a Window error. Such a window is skipped.
                let Ok(Some(found)) = candidate(&conn, child) else { continue };
                match found {
                    Candidate::Game(area) => {
                        if best.is_none_or(|(a, _)| area > a) {
                            best = Some((area, child));
                        }
                    }
                    // Window managers on a real desktop wrap clients in frame windows.
                    Candidate::Other if depth < 3 => stack.push((child, depth + 1)),
                    Candidate::Other => {}
                }
            }
        }
        let Some((_, window)) = best else {
            bail!("no visible '{WINDOW_TITLE}' window on {display}");
        };
        let geo = conn.get_geometry(window)?.reply()?;
        let pos = conn.translate_coordinates(window, root, 0, 0)?.reply()?;
        Ok(Self {
            conn,
            root,
            window,
            origin: (pos.dst_x, pos.dst_y),
            width: geo.width,
            height: geo.height,
        })
    }

    /// Root coordinates of game coordinate (`x`, `y`). The game's 640×480 surface sits at the
    /// window's top-left corner.
    pub fn to_root(&self, x: u16, y: u16) -> Result<(i16, i16)> {
        if x >= GAME_W || y >= GAME_H {
            bail!("({x}, {y}) is outside the {GAME_W}x{GAME_H} game screen");
        }
        let x = i16::try_from(x)?.saturating_add(self.origin.0);
        let y = i16::try_from(y)?.saturating_add(self.origin.1);
        Ok((x, y))
    }
}

/// What a viewable child window is during the search.
enum Candidate {
    /// A window titled [`WINDOW_TITLE`], with its area.
    Game(u32),
    Other,
}

/// Classifies `window`; `None` when it isn't viewable.
fn candidate(conn: &RustConnection, window: Window) -> Result<Option<Candidate>> {
    let attrs = conn.get_window_attributes(window)?.reply()?;
    if attrs.map_state != MapState::VIEWABLE {
        return Ok(None);
    }
    if title(conn, window)?.as_deref() == Some(WINDOW_TITLE) {
        let geo = conn.get_geometry(window)?.reply()?;
        return Ok(Some(Candidate::Game(u32::from(geo.width) * u32::from(geo.height))));
    }
    Ok(Some(Candidate::Other))
}

fn title(conn: &RustConnection, window: Window) -> Result<Option<String>> {
    let reply =
        conn.get_property(false, window, AtomEnum::WM_NAME, AtomEnum::ANY, 0, 256)?.reply()?;
    if reply.value.is_empty() {
        return Ok(None);
    }
    Ok(Some(String::from_utf8_lossy(&reply.value).into_owned()))
}

/// Finds the display that a gamescope process (by PID) runs its Xwayland on, by reading the
/// `GAMESCOPE_PID` property on each local display's root window.
pub fn find_gamescope_display(pid: u32) -> Result<Option<String>> {
    let Ok(entries) = fs::read_dir("/tmp/.X11-unix") else { return Ok(None) };
    let mut numbers: Vec<u32> = entries
        .filter_map(Result::ok)
        .filter_map(|e| e.file_name().to_str()?.strip_prefix('X')?.parse().ok())
        .collect();
    numbers.sort_unstable();
    for n in numbers {
        let display = format!(":{n}");
        if gamescope_pid(&display).ok().flatten() == Some(pid) {
            return Ok(Some(display));
        }
    }
    Ok(None)
}

fn gamescope_pid(display: &str) -> Result<Option<u32>> {
    let (conn, screen) = x11rb::connect(Some(display))?;
    let root = conn.setup().roots.get(screen).context("X screen missing")?.root;
    let atom = conn.intern_atom(true, b"GAMESCOPE_PID")?.reply()?.atom;
    if atom == 0 {
        return Ok(None);
    }
    let reply = conn.get_property(false, root, atom, AtomEnum::CARDINAL, 0, 1)?.reply()?;
    Ok(reply.value32().and_then(|mut v| v.next()))
}
