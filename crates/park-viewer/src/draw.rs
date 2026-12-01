//! Drawing the viewer into the indexed framebuffer. UI colours are the nearest entries of
//! whichever palette is shown, so they shift a little between palettes (in the screen
//! palette, the default, the Windows system colours give them exact greys and white).

use park_formats::spd::ResourceType;
use park_formats::sprite::Sprite;
use park_platform::{Framebuffer, Palette, Point};

use crate::catalog::kind_label;
use crate::font::{self, GLYPH, LINE};
use crate::layout::{LIST_PAD, Layout, Rect};
use crate::structured::{self, BodyContent, DisplayMode, Tone};
use crate::viewer::{Background, View, Viewer};

/// The help overlay; also the controls list in the crate's documentation.
pub const HELP: &[&str] = &[
    "park-viewer controls",
    "",
    "Up/Down PgUp/PgDn Home/End  select group",
    "Left/Right        previous/next frame/entry",
    "J / K (Shift: pg) scroll text view",
    "R                 parsed / raw text toggle",
    "Space             play/pause animation",
    "+ / -             animation speed",
    "Tab / Shift+Tab   next/previous archive",
    "C / Shift+C       next/previous palette",
    "P                 palette view",
    "Z / X             zoom in/out",
    "O                 hotspot and bounds",
    "B                 background",
    "L                 show/hide group list",
    "H, F1, ?          this help",
    "Esc, Q            quit",
    "",
    "Mouse: click a group to select it, click",
    "the image to play/pause, wheel scrolls the",
    "list, text, or frames, right click changes",
    "the palette. Touch: tap = click.",
];

#[derive(Debug, Clone, Copy)]
struct Colors {
    panel: u8,
    text: u8,
    dim: u8,
    highlight: u8,
    select: u8,
    dark: u8,
    light: u8,
}

impl Colors {
    fn new(p: &Palette) -> Self {
        Self {
            panel: p.nearest([24, 24, 32]),
            text: p.nearest([235, 235, 235]),
            dim: p.nearest([140, 140, 140]),
            highlight: p.nearest([255, 210, 0]),
            select: p.nearest([40, 80, 170]),
            dark: p.nearest([48, 48, 56]),
            light: p.nearest([200, 200, 200]),
        }
    }
}

/// Fills the intersection of a rectangle with `clip`.
fn fill_clipped(fb: &mut Framebuffer, clip: Rect, r: Rect, color: u8) {
    let x0 = r.x.max(clip.x);
    let y0 = r.y.max(clip.y);
    let x1 = (r.x + r.w).min(clip.x + clip.w);
    let y1 = (r.y + r.h).min(clip.y + clip.h);
    if x1 > x0 && y1 > y0 {
        let size = |n: i32| u32::try_from(n).unwrap_or(0);
        fb.fill_rect(x0, y0, size(x1 - x0), size(y1 - y0), color);
    }
}

fn fill(fb: &mut Framebuffer, r: Rect, color: u8) {
    fb.fill_rect(r.x, r.y, r.width(), r.height(), color);
}

pub fn frame(v: &Viewer, fb: &mut Framebuffer, palette: &Palette, layout: &Layout) {
    let c = Colors::new(palette);
    fb.fill(c.panel);
    match v.view {
        View::Palette => palette_grid(v, fb, layout, c),
        View::Sprite => match v.current_sprite() {
            Some((_, sprite)) => sprite_view(v, sprite, fb, layout, c),
            None => group_info(v, fb, layout, c),
        },
    }
    group_list(v, fb, layout, c);
    header(v, fb, layout, c);
    footer(v, fb, palette, layout, c);
    if v.help {
        help(fb, layout, c);
    }
}

fn background(v: &Viewer, fb: &mut Framebuffer, area: Rect, c: Colors) {
    match v.background {
        Background::Dark => fill(fb, area, c.dark),
        Background::Light => fill(fb, area, c.light),
        Background::Checker => {
            const SQUARE: i32 = 8;
            for y in (area.y..area.y + area.h).step_by(8) {
                for x in (area.x..area.x + area.w).step_by(8) {
                    let odd = ((x - area.x) / SQUARE + (y - area.y) / SQUARE) % 2 == 1;
                    let square = Rect::new(x, y, SQUARE, SQUARE);
                    fill_clipped(fb, area, square, if odd { c.light } else { c.dark });
                }
            }
        }
    }
}

/// Top-left corner of a sprite drawn at `zoom`, centred in the main area (a sprite larger
/// than the area is cropped evenly on both sides).
fn sprite_origin(main: Rect, sprite: &Sprite, zoom: u32) -> Point {
    let zoom = i32::try_from(zoom).unwrap_or(1);
    let axis =
        |start: i32, len: i32, size: u16| start + (len - i32::from(size) * zoom).div_euclid(2);
    Point::new(axis(main.x, main.w, sprite.width), axis(main.y, main.h, sprite.height))
}

/// The sprite pixel under the pointer, if any.
fn hovered_pixel(v: &Viewer, layout: &Layout) -> Option<(u16, u16, u8)> {
    let p = v.pointer.filter(|p| layout.main.contains(*p))?;
    let (_, sprite) = v.current_sprite()?;
    let origin = sprite_origin(layout.main, sprite, v.zoom);
    let zoom = i32::try_from(v.zoom).unwrap_or(1);
    let x = u16::try_from((p.x - origin.x).div_euclid(zoom)).ok()?;
    let y = u16::try_from((p.y - origin.y).div_euclid(zoom)).ok()?;
    Some((x, y, sprite.pixel(x, y)?))
}

fn sprite_view(v: &Viewer, sprite: &Sprite, fb: &mut Framebuffer, layout: &Layout, c: Colors) {
    let main = layout.main;
    background(v, fb, main, c);
    let origin = sprite_origin(main, sprite, v.zoom);
    let zoom = i32::try_from(v.zoom).unwrap_or(1);
    for sy in 0..sprite.height {
        for sx in 0..sprite.width {
            if let Some(color) = sprite.pixel(sx, sy) {
                let x = origin.x + i32::from(sx) * zoom;
                let y = origin.y + i32::from(sy) * zoom;
                fill_clipped(fb, main, Rect::new(x, y, zoom, zoom), color);
            }
        }
    }
    if v.hotspot {
        let (w, h) = (i32::from(sprite.width) * zoom, i32::from(sprite.height) * zoom);
        for edge in [
            Rect::new(origin.x - 1, origin.y - 1, w + 2, 1),
            Rect::new(origin.x - 1, origin.y + h, w + 2, 1),
            Rect::new(origin.x - 1, origin.y, 1, h),
            Rect::new(origin.x + w, origin.y, 1, h),
        ] {
            fill_clipped(fb, main, edge, c.dim);
        }
        let hx = origin.x + i32::from(sprite.hotspot.0) * zoom + zoom / 2;
        let hy = origin.y + i32::from(sprite.hotspot.1) * zoom + zoom / 2;
        fill_clipped(fb, main, Rect::new(hx - 6, hy, 13, 1), c.highlight);
        fill_clipped(fb, main, Rect::new(hx, hy - 6, 1, 13), c.highlight);
    }
}

fn palette_grid(v: &Viewer, fb: &mut Framebuffer, layout: &Layout, c: Colors) {
    fill(fb, layout.main, c.panel);
    let (origin, cell) = layout.palette_grid();
    let hovered = v.pointer.and_then(|p| layout.palette_cell(p));
    for index in 0..=u8::MAX {
        let (col, row) = (i32::from(index % 16), i32::from(index / 16));
        let r = Rect::new(origin.x + col * cell, origin.y + row * cell, cell, cell);
        if hovered == Some(index) {
            fill(fb, r, c.highlight);
            fill(fb, Rect::new(r.x + 2, r.y + 2, r.w - 4, r.h - 4), index);
        } else {
            fill(fb, Rect::new(r.x, r.y, r.w - 1, r.h - 1), index);
        }
    }
}

/// Width in characters and visible body lines of the non-sprite info pane.
pub fn info_metrics(layout: &Layout, is_sprite: bool) -> (usize, usize) {
    let max_w = (layout.main.w - 12).max(0);
    let cols = usize::try_from(max_w / GLYPH).unwrap_or(0).max(16);
    let header_lines = if is_sprite { 6 } else { 5 };
    let body_h = (layout.main.h - 12 - header_lines * LINE).max(0);
    let visible = usize::try_from(body_h / LINE).unwrap_or(0);
    (cols, visible)
}

/// A summary of the selected group, with its current entry as structured text, raw text, or hex.
fn group_info(v: &Viewer, fb: &mut Framebuffer, layout: &Layout, c: Colors) {
    let main = layout.main;
    let Some(group) = v.current_group() else { return };
    let (x, mut y) = (main.x + 6, main.y + 6);
    let max_w = (main.w - 12).max(0);
    let draw_line = |fb: &mut Framebuffer, y: &mut i32, s: &str, color: u8| {
        if *y + GLYPH <= main.y + main.h {
            font::draw_clipped(fb, x, *y, s, max_w, color);
        }
        *y += LINE;
    };
    let empty = group.entries.iter().filter(|e| e.is_empty()).count();
    let bytes: u64 = group.entries.iter().map(|e| u64::from(e.size())).sum();
    let kind = kind_label(group.kind);
    let is_sprite = group.kind == ResourceType::SPRITE;
    draw_line(fb, &mut y, &format!("{kind} group {}", group.id), c.highlight);
    draw_line(
        fb,
        &mut y,
        &format!("{} entries ({empty} empty), {bytes} bytes", group.entries.len()),
        c.text,
    );
    if is_sprite {
        draw_line(
            fb,
            &mut y,
            &format!("no drawable frames ({} failed to decode)", v.failed),
            c.dim,
        );
    }
    let Some(&entry) = group.entries.get(v.frame) else { return };
    let data = v.archive().bytes(entry);
    let (cols, visible) = info_metrics(layout, is_sprite);
    let Some(formatted) = v.format_current_entry(cols) else { return };
    let total = formatted.line_count();
    let scroll = v.text_scroll.min(total.saturating_sub(visible.max(1)));
    let mode_tag = if structured::supports_structured(group.kind) {
        match formatted.mode {
            DisplayMode::Parsed => "  [parsed]",
            DisplayMode::Raw => "  [raw]",
            DisplayMode::Fallback => "  [raw: parse err]",
        }
    } else {
        ""
    };
    let range_tag = if visible > 0 && total > visible {
        let first = scroll + 1;
        let last = (scroll + visible).min(total);
        format!("  ({first}-{last}/{total})")
    } else {
        String::new()
    };
    draw_line(fb, &mut y, "", c.text);
    draw_line(
        fb,
        &mut y,
        &format!(
            "entry {} of {}: {} bytes{mode_tag}{range_tag}",
            v.frame,
            group.entries.len(),
            entry.size()
        ),
        c.text,
    );
    if y + 4 < main.y + main.h && max_w > 0 {
        fill_clipped(fb, main, Rect::new(x, y + 3, max_w, 1), c.dim);
    }
    y += LINE;
    match &formatted.content {
        BodyContent::Lines(lines) => {
            for styled in lines.iter().skip(scroll).take(visible) {
                let color = match styled.tone {
                    Tone::Heading => c.highlight,
                    Tone::Text => c.text,
                    Tone::Dim => c.dim,
                };
                draw_line(fb, &mut y, &styled.text, color);
            }
        }
        BodyContent::Hex { total_rows } => {
            for row in scroll..(scroll + visible).min(*total_rows) {
                if let Some(hex) = structured::hex_row(data, row) {
                    draw_line(fb, &mut y, &hex, c.dim);
                }
            }
        }
    }
}

fn group_list(v: &Viewer, fb: &mut Framebuffer, layout: &Layout, c: Colors) {
    let list = layout.list;
    if list.w == 0 {
        return;
    }
    fill(fb, list, c.panel);
    fill(fb, Rect::new(list.x + list.w - 1, list.y, 1, list.h), c.dim);
    let groups = v.archive().groups();
    for (row, (index, group)) in
        groups.iter().enumerate().skip(v.scroll).take(layout.rows).enumerate()
    {
        let y = list.y + LIST_PAD + i32::try_from(row).unwrap_or(0) * LINE;
        let selected = index == v.group;
        if selected {
            fill(fb, Rect::new(list.x, y - 1, list.w - 1, LINE), c.select);
        }
        let label =
            format!("{:<7} {:>5} {:>3}", kind_label(group.kind), group.id, group.entries.len());
        let color = if group.kind == ResourceType::SPRITE { c.text } else { c.dim };
        font::draw_clipped(
            fb,
            list.x + 4,
            y,
            &label,
            list.w - 6,
            if selected { c.text } else { color },
        );
    }
}

fn header(v: &Viewer, fb: &mut Framebuffer, layout: &Layout, c: Colors) {
    let r = layout.header;
    fill(fb, r, c.select);
    let count = v.archive().groups().len();
    let group = v.current_group().map_or_else(String::new, |g| {
        format!("{} {}  ({}/{count})", kind_label(g.kind), g.id, v.group + 1)
    });
    let title =
        format!("{} ({}/{})  {group}", v.loaded().name, v.archive + 1, v.catalog.archives.len());
    font::draw_clipped(fb, 4, r.y + 2, &title, r.w - 80, c.text);
    let hint = "H: help";
    font::draw(fb, r.w - font::width(hint) - 4, r.y + 2, hint, c.text);
}

fn footer(v: &Viewer, fb: &mut Framebuffer, palette: &Palette, layout: &Layout, c: Colors) {
    let bar = layout.footer;
    fill(fb, bar, c.panel);
    fill(fb, Rect::new(bar.x, bar.y, bar.w, 1), c.dim);
    let first = match v.current_sprite() {
        Some((frame, sprite)) => {
            format!(
                "frame {}/{} (entry {}, ID {})  {}x{}  hotspot {},{}  key {}  {}x  {} fps{}",
                v.frame + 1,
                v.frames.len(),
                frame.entry,
                frame.id,
                sprite.width,
                sprite.height,
                sprite.hotspot.0,
                sprite.hotspot.1,
                sprite.key,
                v.zoom,
                v.fps,
                if v.playing { "  playing" } else { "" }
            )
        }
        None => {
            if v.current_group().is_some_and(|g| structured::supports_structured(g.kind)) {
                let (mode, toggle) = if v.raw { ("raw", "parsed") } else { ("parsed", "raw") };
                format!("entry {}/{}  [{mode}]  R: {toggle}  J/K: scroll", v.frame, v.frame_count())
            } else {
                format!("entry {}/{}  J/K: scroll", v.frame, v.frame_count())
            }
        }
    };
    font::draw_clipped(fb, 4, bar.y + 3, &first, bar.w - 8, c.text);
    let hover = match v.view {
        View::Palette => v.pointer.and_then(|p| layout.palette_cell(p)).map(|i| (None, i)),
        View::Sprite => hovered_pixel(v, layout).map(|(x, y, i)| (Some((x, y)), i)),
    };
    let palette_name = format!(
        "palette {}/{}: {}",
        v.palette + 1,
        v.catalog.palettes.len(),
        v.current_palette().name
    );
    let second = match hover {
        Some((pos, index)) => {
            let [red, green, blue] = palette.color(index);
            let pixel = pos.map_or_else(String::new, |(x, y)| format!("   pixel {x},{y}"));
            format!("{palette_name}{pixel}   index {index} = {red},{green},{blue}")
        }
        None => palette_name,
    };
    font::draw_clipped(fb, 4, bar.y + 3 + LINE, &second, bar.w - 8, c.dim);
}

fn help(fb: &mut Framebuffer, layout: &Layout, c: Colors) {
    let longest = HELP.iter().map(|line| font::width(line)).max().unwrap_or(0);
    let lines = i32::try_from(HELP.len()).unwrap_or(0);
    let (box_w, box_h) = (longest + 16, lines * LINE + 12);
    let screen_w = layout.header.w;
    let screen_h = layout.footer.y + layout.footer.h;
    let left = (screen_w - box_w).max(0) / 2;
    let top = (screen_h - box_h).max(0) / 2;
    fill(fb, Rect::new(left - 1, top - 1, box_w + 2, box_h + 2), c.highlight);
    fill(fb, Rect::new(left, top, box_w, box_h), c.panel);
    for (i, text) in (0..).zip(HELP) {
        let color = if i == 0 { c.highlight } else { c.text };
        font::draw(fb, left + 8, top + 6 + i * LINE, text, color);
    }
}
