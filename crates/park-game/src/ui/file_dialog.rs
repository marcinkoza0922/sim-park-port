//! Portable modal Save and Open file picker drawn in the shell's own bevelled Windows style
//! (works on Linux, Windows, macOS, Android and headless with zero native-dialog dependencies).

use std::path::PathBuf;

use park_platform::Framebuffer;

use super::dialog::{Answer, Buttons, Dialog};
use super::{HAlign, Label, Rect, VAlign, bevel, colour, fill, frame};
use crate::input::{BACKSPACE, ESCAPE, Input};
use crate::save::{self, ParkEntry};
use crate::text::{FontId, Fonts};

const DIALOG_W: i32 = 420;
const DIALOG_H: i32 = 300;
const PAD: i32 = 12;
const TITLE_H: i32 = 22;
const ROW_H: i32 = 18;
const SCROLL_W: i32 = 16;
const BUTTON_W: i32 = 80;
const BUTTON_H: i32 = 23;
const BUTTON_GAP: i32 = 10;
const FIELD_H: i32 = 24;
const DOUBLE_CLICK_MS: u64 = 500;
const MAX_FILENAME: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileMode {
    Open,
    Save,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileAction {
    Pending,
    Confirm(PathBuf),
    Cancel,
}

/// Modal Save / Open file picker.
#[derive(Debug, Clone)]
pub struct FileDialog {
    pub mode: FileMode,
    pub dir: PathBuf,
    entries: Vec<ParkEntry>,
    selected: Option<usize>,
    scroll: usize,
    filename: String,
    last_click: Option<(usize, u64)>,
    dragging_thumb: Option<i32>,
    confirm_overwrite: Option<Dialog<PathBuf>>,
}

struct Layout {
    box_rect: Rect,
    title: Rect,
    list: Rect,
    rows_area: Rect,
    up: Rect,
    down: Rect,
    track: Rect,
    field: Option<Rect>,
    primary: Rect,
    cancel: Rect,
    visible_rows: usize,
}

impl FileDialog {
    /// Opens the "Load a Saved Park" picker listing `.spk` and `.prk` files in `dir`.
    pub fn open(dir: PathBuf) -> Self {
        let entries = save::list_parks(&dir, true);
        let selected = (!entries.is_empty()).then_some(0);
        Self {
            mode: FileMode::Open,
            dir,
            entries,
            selected,
            scroll: 0,
            filename: String::new(),
            last_click: None,
            dragging_thumb: None,
            confirm_overwrite: None,
        }
    }

    /// Opens the "Save Park" picker pre-filled with `park_name` and listing existing `.spk` files.
    pub fn save(dir: PathBuf, park_name: &str) -> Self {
        let entries = save::list_parks(&dir, false);
        Self {
            mode: FileMode::Save,
            dir,
            entries,
            selected: None,
            scroll: 0,
            filename: save::file_name(park_name),
            last_click: None,
            dragging_thumb: None,
            confirm_overwrite: None,
        }
    }

    pub fn entries(&self) -> &[ParkEntry] {
        &self.entries
    }

    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    pub fn filename(&self) -> &str {
        &self.filename
    }

    pub fn awaiting_overwrite(&self) -> bool {
        self.confirm_overwrite.is_some()
    }

    fn title(&self) -> &'static str {
        match self.mode {
            FileMode::Open => "Load a Saved Park",
            FileMode::Save => "Save Park",
        }
    }

    fn primary_caption(&self) -> &'static str {
        match self.mode {
            FileMode::Open => "Open",
            FileMode::Save => "Save",
        }
    }

    fn layout(&self, screen: Rect) -> Layout {
        let w = DIALOG_W.min(screen.width);
        let h = DIALOG_H.min(screen.height);
        let x = screen.x + (screen.width - w) / 2;
        let y = screen.y + (screen.height - h) / 2;
        let box_rect = Rect::new(x, y, w, h);
        let title = Rect::new(x + 3, y + 3, w - 6, TITLE_H);
        let button_y = box_rect.bottom() - PAD - BUTTON_H;
        let cancel = Rect::new(box_rect.right() - PAD - BUTTON_W, button_y, BUTTON_W, BUTTON_H);
        let primary = Rect::new(cancel.x - BUTTON_GAP - BUTTON_W, button_y, BUTTON_W, BUTTON_H);
        let list_y = title.bottom() + 10;
        let (list_h, field) = match self.mode {
            FileMode::Open => (button_y - 10 - list_y, None),
            FileMode::Save => {
                let field_y = button_y - 10 - FIELD_H;
                let label_w = 70;
                let field = Rect::new(x + PAD + label_w, field_y, w - 2 * PAD - label_w, FIELD_H);
                (field_y - 10 - list_y, Some(field))
            }
        };
        let list = Rect::new(x + PAD, list_y, w - 2 * PAD, list_h.max(ROW_H));
        let rows_area =
            Rect::new(list.x + 1, list.y + 1, list.width - SCROLL_W - 2, list.height - 2);
        let bar_x = list.right() - SCROLL_W - 1;
        let up = Rect::new(bar_x, list.y + 1, SCROLL_W, SCROLL_W);
        let down = Rect::new(bar_x, list.bottom() - 1 - SCROLL_W, SCROLL_W, SCROLL_W);
        let track = Rect::new(bar_x, up.bottom(), SCROLL_W, (down.y - up.bottom()).max(0));
        let visible_rows = usize::try_from(rows_area.height / ROW_H).unwrap_or(1).max(1);
        Layout {
            box_rect,
            title,
            list,
            rows_area,
            up,
            down,
            track,
            field,
            primary,
            cancel,
            visible_rows,
        }
    }

    fn max_scroll(&self, visible: usize) -> usize {
        self.entries.len().saturating_sub(visible)
    }

    fn thumb_rect(&self, lay: &Layout) -> Option<Rect> {
        let max = self.max_scroll(lay.visible_rows);
        if max == 0 || lay.track.height < SCROLL_W {
            return None;
        }
        let thumb_h = (lay.track.height * i32::try_from(lay.visible_rows).unwrap_or(1)
            / i32::try_from(self.entries.len()).unwrap_or(1).max(1))
        .clamp(SCROLL_W, lay.track.height);
        let span = lay.track.height - thumb_h;
        let top = lay.track.y
            + i32::try_from(
                i64::from(span) * i64::try_from(self.scroll).unwrap_or(0)
                    / i64::try_from(max).unwrap_or(1),
            )
            .unwrap_or(0);
        Some(Rect::new(lay.track.x, top, SCROLL_W, thumb_h))
    }

    fn scroll_by(&mut self, delta: i32, visible: usize) {
        let max = i64::try_from(self.max_scroll(visible)).unwrap_or(0);
        let next = (i64::try_from(self.scroll).unwrap_or(0) + i64::from(delta)).clamp(0, max);
        self.scroll = usize::try_from(next).unwrap_or(0);
    }

    fn can_confirm(&self) -> bool {
        match self.mode {
            FileMode::Open => self.selected.and_then(|i| self.entries.get(i)).is_some(),
            FileMode::Save => !self.filename.trim().is_empty(),
        }
    }

    fn try_confirm(&mut self) -> FileAction {
        match self.mode {
            FileMode::Open => match self.selected.and_then(|i| self.entries.get(i)) {
                Some(entry) => FileAction::Confirm(entry.path.clone()),
                None => FileAction::Pending,
            },
            FileMode::Save => {
                if self.filename.trim().is_empty() {
                    return FileAction::Pending;
                }
                let name = save::ensure_extension(&self.filename);
                let path = self.dir.join(&name);
                if path.exists() {
                    let msg =
                        format!("{name} is already an existing file.|Do you want to overwrite it?");
                    self.confirm_overwrite = Some(Dialog::new(msg, Buttons::YesNo, path));
                    FileAction::Pending
                } else {
                    FileAction::Confirm(path)
                }
            }
        }
    }

    /// Handles one input event while the file picker is open.
    pub fn input(&mut self, input: Input, screen: Rect, fonts: &Fonts, now: u64) -> FileAction {
        if let Some(dialog) = &self.confirm_overwrite {
            let answer = match input {
                Input::Press(x, y) => dialog.press(x, y, screen, fonts),
                Input::Char(ch) => dialog.typed(ch),
                Input::Move(..) | Input::Release(..) => None,
            };
            if let Some(ans) = answer {
                let path = dialog.purpose.clone();
                self.confirm_overwrite = None;
                return match ans {
                    Answer::Yes => FileAction::Confirm(path),
                    _ => FileAction::Pending,
                };
            }
            return FileAction::Pending;
        }
        let lay = self.layout(screen);
        match input {
            Input::Press(x, y) => self.press(x, y, &lay, now),
            Input::Move(_, y) => {
                self.drag_thumb(y, &lay);
                FileAction::Pending
            }
            Input::Release(..) => {
                self.dragging_thumb = None;
                FileAction::Pending
            }
            Input::Char(ch) => self.typed(ch),
        }
    }

    fn press(&mut self, x: i32, y: i32, lay: &Layout, now: u64) -> FileAction {
        if lay.cancel.contains(x, y) {
            return FileAction::Cancel;
        }
        if lay.primary.contains(x, y) {
            return self.try_confirm();
        }
        if lay.up.contains(x, y) {
            self.scroll_by(-1, lay.visible_rows);
            return FileAction::Pending;
        }
        if lay.down.contains(x, y) {
            self.scroll_by(1, lay.visible_rows);
            return FileAction::Pending;
        }
        if lay.track.contains(x, y) {
            if let Some(thumb) = self.thumb_rect(lay) {
                if thumb.contains(x, y) {
                    self.dragging_thumb = Some(y - thumb.y);
                } else if y < thumb.y {
                    self.scroll_by(-1, lay.visible_rows);
                } else {
                    self.scroll_by(1, lay.visible_rows);
                }
            }
            return FileAction::Pending;
        }
        if lay.rows_area.contains(x, y) {
            let slot = usize::try_from((y - lay.rows_area.y) / ROW_H).unwrap_or(usize::MAX);
            let idx = self.scroll + slot;
            if let Some(entry) = self.entries.get(idx) {
                let double = self.last_click.is_some_and(|(prev, t)| {
                    prev == idx && now.saturating_sub(t) <= DOUBLE_CLICK_MS
                });
                self.selected = Some(idx);
                if self.mode == FileMode::Save {
                    self.filename = entry.name.clone();
                }
                self.last_click = Some((idx, now));
                if double {
                    return self.try_confirm();
                }
            }
        }
        FileAction::Pending
    }

    fn drag_thumb(&mut self, y: i32, lay: &Layout) {
        let Some(grab) = self.dragging_thumb else { return };
        let Some(thumb) = self.thumb_rect(lay) else { return };
        let span = lay.track.height - thumb.height;
        let max = i64::try_from(self.max_scroll(lay.visible_rows)).unwrap_or(0);
        if span <= 0 || max == 0 {
            self.scroll = 0;
            return;
        }
        let desired = (y - grab).clamp(lay.track.y, lay.track.bottom() - thumb.height);
        let num = i64::from(desired - lay.track.y) * max + i64::from(span) / 2;
        self.scroll = usize::try_from((num / i64::from(span)).clamp(0, max)).unwrap_or(0);
    }

    fn typed(&mut self, ch: char) -> FileAction {
        match ch {
            '\r' | '\n' => self.try_confirm(),
            ESCAPE => FileAction::Cancel,
            BACKSPACE if self.mode == FileMode::Save => {
                self.filename.pop();
                FileAction::Pending
            }
            c if self.mode == FileMode::Save
                && !c.is_control()
                && !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
                && self.filename.chars().count() < MAX_FILENAME =>
            {
                self.filename.push(c);
                FileAction::Pending
            }
            _ => FileAction::Pending,
        }
    }

    pub fn draw(&self, fb: &mut Framebuffer, fonts: &Fonts) {
        let screen = Rect::of(fb);
        let lay = self.layout(screen);
        bevel(fb, lay.box_rect);
        fill(fb, lay.title, colour::SELECTED);
        Label::centred(lay.title, self.title(), FontId::Menu, colour::WHITE)
            .plain()
            .align(HAlign::Left, VAlign::Centre)
            .draw(fb, fonts);
        // List box.
        fill(fb, lay.list, colour::WHITE);
        frame(fb, lay.list, colour::SHADOW);
        if self.entries.is_empty() {
            Label::centred(lay.rows_area, "(No saved parks)", FontId::Menu, colour::SHADOW)
                .plain()
                .draw(fb, fonts);
        } else {
            for slot in 0..lay.visible_rows {
                let idx = self.scroll + slot;
                let Some(entry) = self.entries.get(idx) else { break };
                let row = Rect::new(
                    lay.rows_area.x,
                    lay.rows_area.y + ROW_H * i32::try_from(slot).unwrap_or(0),
                    lay.rows_area.width,
                    ROW_H,
                );
                let selected = self.selected == Some(idx);
                if selected {
                    fill(fb, row, colour::SELECTED);
                }
                let text_col = if selected { colour::WHITE } else { colour::BLACK };
                let text_r = Rect::new(row.x + 4, row.y, row.width - 8, row.height);
                Label::centred(text_r, &entry.name, FontId::Menu, text_col)
                    .plain()
                    .align(HAlign::Left, VAlign::Centre)
                    .draw(fb, fonts);
            }
        }
        // Scrollbar.
        fill(fb, lay.track, colour::FACE);
        bevel(fb, lay.up);
        Label::centred(lay.up, "^", FontId::B, colour::BLACK).plain().draw(fb, fonts);
        bevel(fb, lay.down);
        Label::centred(lay.down, "v", FontId::B, colour::BLACK).plain().draw(fb, fonts);
        if let Some(thumb) = self.thumb_rect(&lay) {
            bevel(fb, thumb);
        }
        // Filename input (Save mode).
        if let Some(field) = lay.field {
            let label = Rect::new(
                lay.box_rect.x + PAD,
                field.y,
                field.x - lay.box_rect.x - PAD - 4,
                field.height,
            );
            Label::centred(label, "File name:", FontId::Menu, colour::BLACK)
                .plain()
                .align(HAlign::Left, VAlign::Centre)
                .draw(fb, fonts);
            fill(fb, field, colour::WHITE);
            frame(fb, field, colour::BLACK);
            let shown = format!("{}_", self.filename);
            let text_r = Rect::new(field.x + 4, field.y, field.width - 8, field.height);
            Label::centred(text_r, &shown, FontId::Menu, colour::BLACK)
                .plain()
                .align(HAlign::Left, VAlign::Centre)
                .draw(fb, fonts);
        }
        // Action buttons.
        for (rect, caption, primary, enabled) in [
            (lay.primary, self.primary_caption(), true, self.can_confirm()),
            (lay.cancel, "Cancel", false, true),
        ] {
            bevel(fb, rect);
            if primary {
                frame(
                    fb,
                    Rect::new(rect.x - 1, rect.y - 1, rect.width + 2, rect.height + 2),
                    colour::BLACK,
                );
            }
            let col = if enabled { colour::BLACK } else { colour::SHADOW };
            Label::centred(rect, caption, FontId::Menu, col).plain().draw(fb, fonts);
        }
        if let Some(dialog) = &self.confirm_overwrite {
            dialog.draw(fb, fonts);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use park_platform::Size;

    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("simpark-fd-{tag}-{}", std::process::id()));
        drop(fs::remove_dir_all(&dir));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn open_mode_selects_scrolls_and_double_clicks() {
        let dir = temp_dir("open");
        for i in 0..15 {
            fs::write(dir.join(format!("park_{i:02}.spk")), b"spk").unwrap();
        }
        fs::write(dir.join("legacy.prk"), b"FFIM").unwrap();
        let fonts = Fonts::new();
        let screen = Rect::new(0, 0, 640, 480);
        let mut dlg = FileDialog::open(dir);
        assert_eq!(dlg.entries().len(), 16);
        assert_eq!(dlg.selected(), Some(0));
        let lay = dlg.layout(screen);
        // Click down arrow to scroll.
        assert_eq!(
            dlg.input(Input::Press(lay.down.x + 5, lay.down.y + 5), screen, &fonts, 100),
            FileAction::Pending
        );
        assert_eq!(dlg.scroll, 1);
        // Click row 0 (which is entry 1), then double-click it to open.
        let r0 = (lay.rows_area.x + 10, lay.rows_area.y + 5);
        assert_eq!(dlg.input(Input::Press(r0.0, r0.1), screen, &fonts, 200), FileAction::Pending);
        assert_eq!(dlg.selected(), Some(1));
        let confirmed = dlg.input(Input::Press(r0.0, r0.1), screen, &fonts, 400);
        assert_eq!(confirmed, FileAction::Confirm(dlg.entries()[1].path.clone()));
        // Escape cancels.
        assert_eq!(dlg.input(Input::Char(ESCAPE), screen, &fonts, 500), FileAction::Cancel);
    }

    #[test]
    fn save_mode_edits_filename_and_confirms_overwrite() {
        let dir = temp_dir("save");
        let existing = dir.join("Existing.spk");
        fs::write(&existing, b"old").unwrap();
        let fonts = Fonts::new();
        let screen = Rect::new(0, 0, 960, 540);
        let mut dlg = FileDialog::save(dir.clone(), "New Park");
        assert_eq!(dlg.filename(), "New Park.spk");
        // Confirming a new file succeeds immediately.
        assert_eq!(
            dlg.input(Input::Char('\r'), screen, &fonts, 100),
            FileAction::Confirm(dir.join("New Park.spk"))
        );
        // Clicking an existing entry fills filename; Enter prompts overwrite confirmation.
        let lay = dlg.layout(screen);
        dlg.input(Input::Press(lay.rows_area.x + 10, lay.rows_area.y + 5), screen, &fonts, 200);
        assert_eq!(dlg.filename(), "Existing.spk");
        assert_eq!(dlg.input(Input::Char('\r'), screen, &fonts, 300), FileAction::Pending);
        assert!(dlg.awaiting_overwrite());
        // Answering 'n' stays in the dialog.
        assert_eq!(dlg.input(Input::Char('n'), screen, &fonts, 400), FileAction::Pending);
        assert!(!dlg.awaiting_overwrite());
        // Trying again and answering 'y' confirms overwrite.
        assert_eq!(dlg.input(Input::Char('\r'), screen, &fonts, 500), FileAction::Pending);
        assert_eq!(dlg.input(Input::Char('y'), screen, &fonts, 600), FileAction::Confirm(existing));
        // Drawing works cleanly at 960 × 540.
        let mut fb = Framebuffer::new(Size::new(960, 540));
        dlg.draw(&mut fb, &fonts);
        assert!(fb.pixels().iter().any(|&p| p != 0));
    }
}
