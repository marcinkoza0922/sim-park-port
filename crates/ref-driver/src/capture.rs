//! Screenshots of the game window via `GetImage`.

use anyhow::{Context as _, Result, bail, ensure};
use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::{
    ConnectionExt as _, ImageFormat, ImageOrder, MapState, Visualid, Window,
};

use x11rb::protocol::xfixes::ConnectionExt as _;

use crate::display::{GAME_H, GAME_W, GameWindow};
use crate::image::Rgb;

/// Captures the game's 640×480 surface.
pub fn game_screen(win: &GameWindow) -> Result<Rgb> {
    ensure!(
        win.width >= GAME_W && win.height >= GAME_H,
        "game window is {}x{}, smaller than {GAME_W}x{GAME_H}: the display is too small",
        win.width,
        win.height
    );
    window_image(win, win.window, GAME_W, GAME_H)
}

/// Captures the game's 640×480 area including windows on top of the game window, such as
/// the drop-down menus of the menu bar, which are separate top-level windows.
pub fn game_area(win: &GameWindow) -> Result<Rgb> {
    let mut out = game_screen(win)?;
    let children = win.conn.query_tree(win.root)?.reply()?.children;
    // Children come bottom to top; paint everything above the game window.
    let above = children.iter().skip_while(|&&c| c != win.window).skip(1);
    for &child in above {
        // A menu or box can close between QueryTree and these requests; X then answers with
        // a Window error. Such a window is simply not painted (it is gone).
        let Ok(Some((img, dx, dy))) = overlay(win, child) else { continue };
        for y in 0..img.height {
            for x in 0..img.width {
                let (Ok(gx), Ok(gy)) = (
                    usize::try_from(dx + i32::try_from(x)?),
                    usize::try_from(dy + i32::try_from(y)?),
                ) else {
                    continue;
                };
                if let Some(p) = img.get(x, y) {
                    out.set(gx, gy, p);
                }
            }
        }
    }
    Ok(out)
}

/// A viewable window above the game: its image and its offset from the game area's
/// top-left; `None` when it isn't viewable.
fn overlay(win: &GameWindow, child: Window) -> Result<Option<(Rgb, i32, i32)>> {
    let attrs = win.conn.get_window_attributes(child)?.reply()?;
    if attrs.map_state != MapState::VIEWABLE {
        return Ok(None);
    }
    let geo = win.conn.get_geometry(child)?.reply()?;
    let img = window_image(win, child, geo.width, geo.height)?;
    let pos = win.conn.translate_coordinates(child, win.root, 0, 0)?.reply()?;
    let dx = i32::from(pos.dst_x) - i32::from(win.origin.0);
    let dy = i32::from(pos.dst_y) - i32::from(win.origin.1);
    Ok(Some((img, dx, dy)))
}

/// Draws the pointer onto `img` (a [`game_area`] capture) where it currently is. `GetImage`
/// never includes the pointer, and the game's cursor shape shows the active tool.
pub fn draw_cursor(win: &GameWindow, img: &mut Rgb) -> Result<()> {
    win.conn.xfixes_query_version(4, 0)?.reply().context("XFIXES unavailable")?;
    let cursor = win.conn.xfixes_get_cursor_image()?.reply()?;
    let left = i32::from(cursor.x) - i32::from(cursor.xhot) - i32::from(win.origin.0);
    let top = i32::from(cursor.y) - i32::from(cursor.yhot) - i32::from(win.origin.1);
    let width = usize::from(cursor.width).max(1);
    for (i, &argb) in cursor.cursor_image.iter().enumerate() {
        let (Ok(px), Ok(py)) = (
            usize::try_from(left + i32::try_from(i % width)?),
            usize::try_from(top + i32::try_from(i / width)?),
        ) else {
            continue;
        };
        if let Some(under) = img.get(px, py) {
            img.set(px, py, over(argb, under));
        }
    }
    Ok(())
}

/// A premultiplied ARGB pixel over an RGB one.
fn over(argb: u32, under: [u8; 3]) -> [u8; 3] {
    let [alpha, red, green, blue] = argb.to_be_bytes();
    let keep = 255 - u32::from(alpha);
    let mix = |src: u8, dst: u8| {
        let value = u32::from(src) + u32::from(dst) * keep / 255;
        u8::try_from(value.min(255)).unwrap_or(u8::MAX)
    };
    let [ur, ug, ub] = under;
    [mix(red, ur), mix(green, ug), mix(blue, ub)]
}

/// The top-left `w`×`h` pixels of `window`.
fn window_image(win: &GameWindow, window: Window, w: u16, h: u16) -> Result<Rgb> {
    let reply = win
        .conn
        .get_image(ImageFormat::Z_PIXMAP, window, 0, 0, w, h, !0)?
        .reply()
        .context("GetImage")?;
    let setup = win.conn.setup();
    let bpp = setup
        .pixmap_formats
        .iter()
        .find(|f| f.depth == reply.depth)
        .map(|f| f.bits_per_pixel)
        .context("no pixmap format for the window depth")?;
    let masks = visual_masks(win, reply.visual)?;
    let lsb = setup.image_byte_order == ImageOrder::LSB_FIRST;
    convert(&reply.data, usize::from(w), usize::from(h), bpp, masks, lsb)
}

fn visual_masks(win: &GameWindow, visual: Visualid) -> Result<[u32; 3]> {
    let screens = &win.conn.setup().roots;
    let found = screens
        .iter()
        .flat_map(|s| &s.allowed_depths)
        .flat_map(|d| &d.visuals)
        .find(|v| v.visual_id == visual)
        .context("window visual not found")?;
    Ok([found.red_mask, found.green_mask, found.blue_mask])
}

/// Converts Z-pixmap data (32 or 24 bits per pixel, true colour) to RGB.
fn convert(data: &[u8], w: usize, h: usize, bpp: u8, masks: [u32; 3], lsb: bool) -> Result<Rgb> {
    let bytes = match bpp {
        32 => 4,
        24 => 3,
        other => bail!("unsupported {other} bits per pixel"),
    };
    // Scanlines are padded to 32 bits.
    let stride = (w * bytes).div_ceil(4) * 4;
    ensure!(
        data.len() >= stride * h,
        "GetImage returned {} bytes, need {}",
        data.len(),
        stride * h
    );
    let mut out = Rgb::filled(w, h, [0, 0, 0]);
    for y in 0..h {
        for x in 0..w {
            let at = y * stride + x * bytes;
            let px = data.get(at..at + bytes).context("pixel out of range")?;
            let mut value = 0_u32;
            for (i, b) in px.iter().enumerate() {
                let shift = if lsb { 8 * i } else { 8 * (bytes - 1 - i) };
                value |= u32::from(*b) << shift;
            }
            out.set(x, y, masks.map(|m| channel(value, m)));
        }
    }
    Ok(out)
}

/// Extracts the channel under `mask`, scaled to 8 bits.
fn channel(value: u32, mask: u32) -> u8 {
    if mask == 0 {
        return 0;
    }
    let bits = mask.count_ones();
    let raw = (value & mask) >> mask.trailing_zeros();
    let scaled = if bits >= 8 { raw >> (bits - 8) } else { raw << (8 - bits) };
    u8::try_from(scaled).unwrap_or(u8::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_bgrx_lsb() {
        // Two pixels, 32 bpp, little-endian 0x00RRGGBB.
        let data = [0x30, 0x20, 0x10, 0, 0xff, 0x00, 0x80, 0];
        let img = convert(&data, 2, 1, 32, [0xff_0000, 0xff00, 0xff], true).unwrap();
        assert_eq!(img.get(0, 0), Some([0x10, 0x20, 0x30]));
        assert_eq!(img.get(1, 0), Some([0x80, 0x00, 0xff]));
    }

    #[test]
    fn converts_24bpp_with_padding() {
        // One pixel per row, 3 bytes + 1 padding byte.
        let data = [1, 2, 3, 0, 4, 5, 6, 0];
        let img = convert(&data, 1, 2, 24, [0xff_0000, 0xff00, 0xff], true).unwrap();
        assert_eq!(img.get(0, 1), Some([6, 5, 4]));
    }

    #[test]
    fn blends_premultiplied_cursor_pixels() {
        assert_eq!(over(0xff10_2030, [200, 200, 200]), [0x10, 0x20, 0x30]);
        assert_eq!(over(0, [1, 2, 3]), [1, 2, 3]);
        assert_eq!(over(0x8040_4040, [0, 0, 0]), [0x40, 0x40, 0x40]);
    }

    #[test]
    fn scales_narrow_channels() {
        assert_eq!(channel(0b11111 << 11, 0b11111 << 11), 0xf8);
    }
}
