//! The viewer's state and its reaction to input. Drawing is in `draw.rs`.

use anyhow::anyhow;
use park_formats::spd::{Archive, Group, ResourceType};
use park_formats::sprite::Sprite;
use park_platform::{Context, Event, Framebuffer, Game, Key, KeyEvent, MouseButton, Palette};
use park_platform::{Point, Size, TouchPhase};

use crate::catalog::{Catalog, Frame, Loaded, PaletteSource};
use crate::layout::Layout;
use crate::structured::{self, FormattedEntry};

/// Logical ticks per second (the platform's fixed rate); animation speed is set in frames
/// per second against this.
pub const TICK_RATE: u32 = 60;
pub const MAX_ZOOM: u32 = 8;
/// List rows scrolled per wheel step.
const WHEEL_ROWS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum View {
    /// The selected sprite frame (or a summary of a non-sprite group).
    Sprite,
    /// The current palette as a 16 × 16 grid.
    Palette,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Background {
    Dark,
    Light,
    Checker,
}

impl Background {
    fn next(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Checker,
            Self::Checker => Self::Dark,
        }
    }
}

/// Initial state, from the command line.
#[derive(Debug, Clone)]
#[expect(clippy::struct_excessive_bools, reason = "independent display toggles")]
pub struct Options {
    pub archive: Option<String>,
    pub group: Option<u32>,
    /// Resource type of the group, where IDs repeat across types [default: sprites first].
    pub kind: Option<u32>,
    pub frame: usize,
    pub palette: Option<String>,
    pub view: View,
    pub help: bool,
    pub playing: bool,
    pub fps: u32,
    pub zoom: u32,
    pub hotspot: bool,
    pub background: Background,
    pub list: bool,
    /// Show raw text/hex instead of parsed structured views.
    pub raw: bool,
}

#[derive(Debug)]
#[expect(clippy::struct_excessive_bools, reason = "independent display toggles")]
pub struct Viewer {
    pub catalog: Catalog,
    /// Index into `catalog.archives`; always in range.
    pub archive: usize,
    /// Index into the archive's groups.
    pub group: usize,
    pub frames: Vec<Frame>,
    /// Sprites in the group that failed to decode.
    pub failed: usize,
    /// Index into `frames`, or the entry index for non-sprite groups.
    pub frame: usize,
    /// Index into `catalog.palettes`; always in range.
    pub palette: usize,
    pub view: View,
    pub help: bool,
    pub playing: bool,
    pub fps: u32,
    pub zoom: u32,
    pub hotspot: bool,
    pub background: Background,
    pub show_list: bool,
    /// Show raw text/hex instead of parsed structured views.
    pub raw: bool,
    /// First visible list row.
    pub scroll: usize,
    /// First visible body line of a non-sprite entry.
    pub text_scroll: usize,
    pub pointer: Option<Point>,
    /// The palette last uploaded, to skip copying when nothing changed.
    pub shown_palette: Option<usize>,
    /// Rows the list showed in the last frame (for paging).
    pub rows: usize,
    /// Framebuffer size at the last draw, for mapping input to regions.
    pub last_size: Size,
    phase: u32,
}

impl Viewer {
    pub fn new(catalog: Catalog, options: &Options) -> anyhow::Result<Self> {
        let archive = match &options.archive {
            Some(name) => catalog
                .find_archive(name)
                .ok_or_else(|| anyhow!("no archive {name:?} in the game directory"))?,
            None => 0,
        };
        let palette = match &options.palette {
            Some(name) => catalog.find_palette(name).ok_or_else(|| {
                let names: Vec<_> = catalog.palettes.iter().map(|p| p.name.as_str()).collect();
                anyhow!("no palette {name:?}; have: {}", names.join(", "))
            })?,
            None => 0,
        };
        let mut viewer = Self {
            catalog,
            archive,
            group: 0,
            frames: Vec::new(),
            failed: 0,
            frame: 0,
            palette,
            view: options.view,
            help: options.help,
            playing: options.playing,
            fps: options.fps.clamp(1, TICK_RATE),
            zoom: options.zoom.clamp(1, MAX_ZOOM),
            hotspot: options.hotspot,
            background: options.background,
            show_list: options.list,
            raw: options.raw,
            scroll: 0,
            text_scroll: 0,
            pointer: None,
            shown_palette: None,
            rows: Layout::new(Size::DEFAULT, options.list).rows,
            last_size: Size::DEFAULT,
            phase: 0,
        };
        let groups = viewer.archive().groups();
        let group = match options.group {
            Some(id) => {
                let matches = |g: &Group| g.id == id && options.kind.is_none_or(|k| g.kind.0 == k);
                let sprite = |g: &Group| g.kind == ResourceType::SPRITE;
                groups
                    .iter()
                    .position(|g| matches(g) && (options.kind.is_some() || sprite(g)))
                    .or_else(|| groups.iter().position(matches))
                    .ok_or_else(|| anyhow!("no such group {id} in {}", viewer.loaded().name))?
            }
            // Start on the first sprite group, the most interesting thing to look at.
            None => groups.iter().position(|g| !viewer.catalog.frames(g).0.is_empty()).unwrap_or(0),
        };
        viewer.select_group(group);
        viewer.frame = options.frame.min(viewer.frame_count().saturating_sub(1));
        Ok(viewer)
    }

    pub fn loaded(&self) -> &Loaded {
        #[expect(clippy::indexing_slicing, reason = "kept in range; the catalog is never empty")]
        &self.catalog.archives[self.archive]
    }

    pub fn archive(&self) -> &Archive {
        self.catalog.archive(self.loaded())
    }

    pub fn current_group(&self) -> Option<&Group> {
        self.archive().groups().get(self.group)
    }

    pub fn current_palette(&self) -> &PaletteSource {
        #[expect(clippy::indexing_slicing, reason = "kept in range; there is always a grey ramp")]
        &self.catalog.palettes[self.palette]
    }

    pub fn current_frame(&self) -> Option<&Frame> {
        self.frames.get(self.frame)
    }

    /// The current frame and its sprite (by flat ID, decoded once by `GameData`).
    pub fn current_sprite(&self) -> Option<(&Frame, &Sprite)> {
        let frame = self.current_frame()?;
        Some((frame, self.catalog.data.sprite(frame.id)?))
    }

    /// The current group and raw bytes of the selected entry, if any.
    pub fn current_entry(&self) -> Option<(&Group, &[u8])> {
        let group = self.current_group()?;
        let &entry = group.entries.get(self.frame)?;
        Some((group, self.archive().bytes(entry)))
    }

    /// Formats the current entry for the info pane using the active parsed/raw mode.
    pub fn format_current_entry(&self, max_cols: usize) -> Option<FormattedEntry> {
        let (group, data) = self.current_entry()?;
        Some(structured::format_entry(
            group.kind,
            group.id,
            data,
            self.raw,
            max_cols,
            Some(self.catalog.data.objects()),
        ))
    }

    /// Frames of a sprite group, or entries of any other group.
    pub fn frame_count(&self) -> usize {
        if self.frames.is_empty() {
            self.current_group().map_or(0, |g| g.entries.len())
        } else {
            self.frames.len()
        }
    }

    fn select_group(&mut self, group: usize) {
        let count = self.archive().groups().len();
        self.group = group.min(count.saturating_sub(1));
        let (frames, failed) =
            self.current_group().map_or_else(|| (Vec::new(), 0), |g| self.catalog.frames(g));
        (self.frames, self.failed, self.frame, self.phase) = (frames, failed, 0, 0);
        self.text_scroll = 0;
        self.reveal();
    }

    /// Scrolls the list so the selected group is visible.
    fn reveal(&mut self) {
        let rows = self.rows.max(1);
        if self.group < self.scroll {
            self.scroll = self.group;
        } else if self.group >= self.scroll + rows {
            self.scroll = self.group + 1 - rows;
        }
    }

    fn move_group(&mut self, delta: isize) {
        self.select_group(self.group.saturating_add_signed(delta));
    }

    fn step_frame(&mut self, delta: isize) {
        let count = self.frame_count();
        if count > 0 {
            let next = isize::try_from(self.frame).unwrap_or(0) + delta;
            self.frame =
                usize::try_from(next.rem_euclid(isize::try_from(count).unwrap_or(1))).unwrap_or(0);
            self.text_scroll = 0;
        }
    }

    fn scroll_text(&mut self, delta: isize, layout: &Layout) {
        if self.view != View::Sprite || self.current_sprite().is_some() {
            return;
        }
        let is_sprite = self.current_group().is_some_and(|g| g.kind == ResourceType::SPRITE);
        let (cols, visible) = crate::draw::info_metrics(layout, is_sprite);
        let total = self.format_current_entry(cols).map_or(0, |e| e.line_count());
        let max_scroll = total.saturating_sub(visible.max(1));
        self.text_scroll = self.text_scroll.saturating_add_signed(delta).min(max_scroll);
    }

    fn switch_archive(&mut self, delta: isize) {
        let count = isize::try_from(self.catalog.archives.len()).unwrap_or(1);
        let next = (isize::try_from(self.archive).unwrap_or(0) + delta).rem_euclid(count);
        self.archive = usize::try_from(next).unwrap_or(0);
        self.scroll = 0;
        self.select_group(0);
    }

    fn switch_palette(&mut self, delta: isize) {
        let count = isize::try_from(self.catalog.palettes.len()).unwrap_or(1);
        let next = (isize::try_from(self.palette).unwrap_or(0) + delta).rem_euclid(count);
        self.palette = usize::try_from(next).unwrap_or(0);
    }

    fn key(&mut self, key: &KeyEvent, ctx: &mut Context) {
        let shift = key.modifiers.shift;
        let back = if shift { -1 } else { 1 };
        let page = isize::try_from(self.rows.max(1)).unwrap_or(1);
        let layout = Layout::new(self.last_size, self.show_list);
        let is_sprite = self.current_group().is_some_and(|g| g.kind == ResourceType::SPRITE);
        let (_, text_visible) = crate::draw::info_metrics(&layout, is_sprite);
        let text_page = isize::try_from(text_visible.max(1)).unwrap_or(1);
        match key.key {
            Key::Escape | Key::Back if self.help => self.help = false,
            Key::Escape | Key::Back | Key::Character('q') => ctx.quit(),
            Key::Up if shift => self.scroll_text(-1, &layout),
            Key::Down if shift => self.scroll_text(1, &layout),
            Key::PageUp if shift => self.scroll_text(-text_page, &layout),
            Key::PageDown if shift => self.scroll_text(text_page, &layout),
            Key::Up => self.move_group(-1),
            Key::Down => self.move_group(1),
            Key::PageUp => self.move_group(-page),
            Key::PageDown => self.move_group(page),
            Key::Home => self.select_group(0),
            Key::End => self.select_group(usize::MAX),
            Key::Left => {
                self.playing = false;
                self.step_frame(-1);
            }
            Key::Right => {
                self.playing = false;
                self.step_frame(1);
            }
            Key::Character('j') => self.scroll_text(if shift { text_page } else { 1 }, &layout),
            Key::Character('k') => self.scroll_text(if shift { -text_page } else { -1 }, &layout),
            Key::Character('r') => {
                self.raw = !self.raw;
                self.text_scroll = 0;
            }
            Key::Space => self.playing = !self.playing,
            Key::Tab => self.switch_archive(back),
            Key::Character('c') => self.switch_palette(back),
            Key::Character('+' | '=') => self.fps = (self.fps + 1).min(TICK_RATE),
            Key::Character('-' | '_') => self.fps = self.fps.saturating_sub(1).max(1),
            Key::Character('z') => self.zoom = (self.zoom + 1).min(MAX_ZOOM),
            Key::Character('x') => self.zoom = self.zoom.saturating_sub(1).max(1),
            Key::Character('p') => {
                self.view = if self.view == View::Palette { View::Sprite } else { View::Palette };
            }
            Key::Character('o') => self.hotspot = !self.hotspot,
            Key::Character('b') => self.background = self.background.next(),
            Key::Character('l') => self.show_list = !self.show_list,
            Key::Character('h' | '?') | Key::Function(1) => self.help = !self.help,
            _ => {}
        }
    }

    fn click(&mut self, pos: Point, button: MouseButton, layout: &Layout) {
        match button {
            MouseButton::Left if self.help => self.help = false,
            MouseButton::Left => {
                if let Some(row) = layout.list_row(pos) {
                    self.select_group(self.scroll + row);
                } else if layout.main.contains(pos) && self.view == View::Sprite {
                    self.playing = !self.playing;
                }
            }
            MouseButton::Right => self.switch_palette(1),
            MouseButton::Middle | MouseButton::Other(_) => {}
        }
    }

    fn wheel(&mut self, lines: f32, layout: &Layout) {
        let steps = if lines > 0.0 { -1 } else { 1 };
        let over_list = self.pointer.is_some_and(|p| layout.list.contains(p));
        if over_list {
            let max = self.archive().groups().len().saturating_sub(self.rows.max(1));
            self.scroll =
                self.scroll.saturating_add_signed(steps * WHEEL_ROWS.cast_signed()).min(max);
        } else if self.view == View::Sprite && self.current_sprite().is_none() {
            self.scroll_text(steps * WHEEL_ROWS.cast_signed(), layout);
        } else {
            self.playing = false;
            self.step_frame(steps);
        }
    }

    pub fn layout(&self, fb: &Framebuffer) -> Layout {
        Layout::new(fb.size(), self.show_list)
    }
}

impl Game for Viewer {
    fn update(&mut self, _: &mut Context) {
        if !self.playing || self.frames.len() < 2 {
            return;
        }
        self.phase += self.fps;
        while self.phase >= TICK_RATE {
            self.phase -= TICK_RATE;
            self.frame = (self.frame + 1) % self.frames.len();
        }
    }

    fn event(&mut self, event: &Event, ctx: &mut Context) {
        let layout = Layout::new(self.last_size, self.show_list);
        match event {
            Event::PointerMoved { pos, .. } => self.pointer = Some(*pos),
            Event::PointerLeft => self.pointer = None,
            Event::PointerButton { pos, button, pressed: true } => {
                self.click(*pos, *button, &layout);
            }
            Event::Touch { pos, phase: TouchPhase::Started, .. } => {
                self.click(*pos, MouseButton::Left, &layout);
            }
            Event::Wheel { y, .. } if *y != 0.0 => self.wheel(*y, &layout),
            Event::Key(key) if key.pressed => self.key(key, ctx),
            _ => {}
        }
    }

    fn draw(&mut self, fb: &mut Framebuffer, palette: &mut Palette) {
        if self.shown_palette != Some(self.palette) {
            *palette = Palette::new(*self.current_palette().palette.colors());
            self.shown_palette = Some(self.palette);
        }
        let layout = self.layout(fb);
        self.rows = layout.rows;
        self.last_size = fb.size();
        crate::draw::frame(self, fb, palette, &layout);
    }
}

#[cfg(test)]
mod tests;
