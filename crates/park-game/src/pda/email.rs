//! Email (`pda.md` §7, `events.md` §4): the message list and the message view with its
//! Yes/No and Back/Delete buttons. What the buttons do to the park is the sim's; the page
//! sends `Mail { id, action }` (through the adapter) and keeps its own view.

use park_formats::email::Email as Text7;
use park_formats::spd::ResourceType;
use park_platform::Framebuffer;

use park_sim::MailAction;

use super::adapter::{self, Message};
use super::list::{self, Hit, List, Style};
use super::widgets::{self, ORIGIN, Text};
use super::{Go, sound};
use crate::common::Common;
use crate::ui::{Rect, ltrb};

const LIST_BACKGROUND: u32 = 304;
const MESSAGE_BACKGROUND: u32 = 331;
const ENVELOPE: u32 = 312;
const TICK: u32 = 313;
const YES_NO: u32 = 333;
const BACK_DELETE: u32 = 332;
const TEXT_BASE: u32 = 16_000;

const LIST: Rect = ltrb(83, 90, 558, 372);
const STYLE: Style = Style {
    a: 197,
    b: 198,
    text: 243,
    hover: true,
    scroll: list::EMAIL_SCROLL,
    items_from_b: false,
};
/// The header's words at the pen positions measured on the original (one label padded with
/// spaces there; the port's bold face has narrower spaces, so each word is placed).
const HEADER: [(&str, i32); 4] = [("From", 91), ("Subject", 237), ("Date", 391), ("Read", 494)];
const HEADER_COLOUR: u8 = 151;
const TEXT_COLOUR: u8 = 243;

const HEAD: Rect = ltrb(99, 105, 541, 159);
const BODY: Rect = ltrb(99, 169, 541, 332);
const YES: Rect = ltrb(246, 331, 292, 355);
const NO: Rect = ltrb(343, 331, 389, 355);
const BACK: Rect = ltrb(215, 375, 270, 398);
const DELETE: Rect = ltrb(368, 375, 423, 398);

/// The message shown, as it was when opened.
#[derive(Debug)]
struct Open {
    message: Message,
    text: Option<Text7>,
    /// Yes and No are shown (until either is pressed).
    buttons: bool,
}

#[derive(Debug)]
pub struct Email {
    messages: Vec<Message>,
    list: List,
    open: Option<Open>,
}

impl Email {
    pub fn new(c: &Common) -> Self {
        let messages = adapter::mailbox(c);
        let list = List::new(LIST, STYLE, messages.len(), &c.fonts);
        Self { messages, list, open: None }
    }

    pub fn press(&mut self, x: i32, y: i32, c: &mut Common) -> Option<Go> {
        let Some(open) = &mut self.open else {
            if let Hit::Item(i) = self.list.press_mode(x, y, c.now, c.touch_mode, true) {
                self.open_index(i, c);
            }
            return None;
        };
        let id = open.message.id;
        if open.buttons && (YES.contains(x, y) || NO.contains(x, y)) {
            let yes = YES.contains(x, y);
            c.sounds.play(if yes { sound::MAIL_YES } else { sound::MAIL_NO });
            adapter::mail(c, id, if yes { MailAction::Yes } else { MailAction::No });
            open.buttons = false;
        } else if BACK.contains(x, y) || DELETE.contains(x, y) {
            let back = BACK.contains(x, y);
            c.sounds.play(if back { sound::MAIL_BACK } else { sound::MAIL_DELETE });
            adapter::mail(c, id, if back { MailAction::Back } else { MailAction::Delete });
            *self = Self::new(c);
        }
        None
    }

    /// Leaving the page with a message open marks it read (`pda.md` §7).
    pub fn leave(&mut self, c: &mut Common) {
        if let Some(open) = self.open.take() {
            adapter::mail(c, open.message.id, MailAction::Leave);
        }
    }

    pub fn moved(&mut self, y: i32) {
        self.list.moved(y);
    }

    pub fn wheel(&mut self, rows: i32) {
        if self.open.is_none() {
            self.list.scroll(rows);
        }
    }

    fn open_index(&mut self, i: usize, c: &mut Common) {
        if let Some(m) = self.messages.get(i) {
            c.sounds.play(sound::MAIL_OPEN);
            let entry = TEXT_BASE + u32::from(m.entry);
            let voice = sound::VOICE_BASE + u32::from(m.entry);
            if !m.read && c.data.sound(voice).is_some() {
                c.sounds.play(voice);
            }
            let text =
                c.data.resource(ResourceType::EMAIL, entry).and_then(|b| Text7::parse(b).ok());
            let buttons = m.asks() && !m.answered;
            self.open = Some(Open { message: m.clone(), text, buttons });
        }
    }

    pub fn release(&mut self, c: &mut Common) {
        if let Some(i) = self.list.release_item()
            && self.open.is_none()
        {
            self.open_index(i, c);
        }
    }

    pub fn cancel(&mut self) {
        self.list.cancel();
    }

    pub fn update(&mut self, now: u64) {
        self.list.update(now);
    }

    /// The message shown, if any (tests).
    pub fn open_id(&self) -> Option<u32> {
        self.open.as_ref().map(|o| o.message.id)
    }

    pub fn draw(&self, fb: &mut Framebuffer, c: &Common) {
        let f = &c.fonts;
        match &self.open {
            None => {
                c.sprite(fb, LIST_BACKGROUND, ORIGIN.0, ORIGIN.1);
                for (word, x) in HEADER {
                    f.draw(fb, widgets::font(5), x, 70, word, HEADER_COLOUR);
                }
                let font = widgets::font(0);
                self.list.draw(fb, c, c.pointer, |fb, i, r, text| {
                    let Some(m) = self.messages.get(i) else { return };
                    let (sender, subject) = match load(c, m.entry) {
                        Some(t) => (t.sender, t.subject),
                        None => (String::new(), String::new()),
                    };
                    f.draw(fb, font, r.x + 8, r.y, &sender, text);
                    if m.asks() && !m.read {
                        c.sprite(fb, ENVELOPE, r.x + 130, r.y);
                    }
                    f.draw(fb, font, r.x + 158, r.y, &subject, text);
                    f.draw(fb, font, r.x + 318, r.y, &m.date, text);
                    if m.read {
                        c.sprite(fb, TICK, r.x + 425, r.y);
                    }
                });
            }
            Some(open) => {
                c.sprite(fb, MESSAGE_BACKGROUND, ORIGIN.0, ORIGIN.1);
                if let Some(t) = &open.text {
                    let head = format!(
                        "From: {}|Subject: {}|Date: {}",
                        t.sender, t.subject, open.message.date
                    );
                    Text::new(HEAD, &head, 16, TEXT_COLOUR).multi().draw(fb, f);
                    Text::new(BODY, &t.body, 16, TEXT_COLOUR).multi().draw(fb, f);
                }
                let mut buttons =
                    vec![(BACK, BACK_DELETE, "Back"), (DELETE, BACK_DELETE, "Delete")];
                if open.buttons {
                    buttons.extend([(YES, YES_NO, "Yes"), (NO, YES_NO, "No")]);
                }
                for (r, sprite, label) in buttons {
                    c.sprite(fb, sprite, r.x, r.y);
                    let area = if sprite == YES_NO {
                        Rect::new(r.x, r.y, r.width, r.height - 2)
                    } else {
                        Rect::new(r.x, r.y, r.width - 6, r.height - 2)
                    };
                    Text::new(area, label, 3, HEADER_COLOUR).centred().draw(fb, f);
                }
            }
        }
    }
}

fn load(c: &Common, entry: u16) -> Option<Text7> {
    let bytes = c.data.resource(ResourceType::EMAIL, TEXT_BASE + u32::from(entry))?;
    Text7::parse(bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_rectangles_match_their_sprites() {
        assert_eq!((YES.width, YES.height), (46, 24));
        assert_eq!((BACK.width, BACK.height), (55, 23));
        assert_eq!(NO.x - YES.x, 97);
    }
}
