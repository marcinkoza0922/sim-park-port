//! Name That Song's page (`pda.md` §10): the set-up, round and game-over screens over the
//! rules in `song`. The game is lost when the page is left: it always reopens on the set-up.

use park_formats::call_text::CallText;
use park_formats::object_table::Category;
use park_formats::spd::ResourceType;
use park_platform::Framebuffer;

use super::adapter::{self, Catalogue};
use super::song::{Game, Guess, Level, Round, State};
use super::widgets::{self, ORIGIN, TIP_PAGE, Text};
use super::{Go, sound};
use crate::common::Common;
use crate::ui::tooltip::Tip;
use crate::ui::{HAlign, Rect, VAlign, ltrb};

const SETUP: u32 = 321;
const ROUND: u32 = 330;
const OVERLAY_EASY: u32 = 322;
const OVERLAY_HARD: u32 = 323;
const STRIP: u32 = 324;
const MARKER: u32 = 325;
const POINTER: u32 = 326;
const ARROW: u32 = 327;
const OVER: u32 = 328;
const SELECTED: [u32; 4] = [350, 351, 352, 353];
const COVER: u32 = 355;
const PLAYED: u32 = 356;
const CARD_BASE: u32 = 8_000;
const CALL_TEXT_BASE: u32 = 15_000;

const ORANGE: u8 = 46;
const BLUE: u8 = 212;
const RED: u8 = 143;
const PALE: u8 = 214;
const NAVY: u8 = 241;

/// One Player, Two Players, Easy, Hard.
const CHOICES: [(Rect, &str); 4] = [
    (ltrb(160, 200, 270, 250), "One Player"),
    (ltrb(160, 268, 270, 318), "Two Players"),
    (ltrb(374, 200, 484, 250), "Easy"),
    (ltrb(374, 268, 484, 318), "Hard"),
];
const PLAY: Rect = ltrb(254, 342, 382, 376);
const SONG: Rect = ltrb(257, 125, 381, 194);
const PLAY_AGAIN: Rect = ltrb(234, 324, 356, 360);

/// A card: picture, name and Hint rectangles, and its arrow's top-left.
#[derive(Debug, Clone, Copy)]
struct Card {
    picture: Rect,
    name: Rect,
    hint: Rect,
    arrow: (i32, i32),
}

const fn card(p: [i32; 4], n: [i32; 4], h: [i32; 4], arrow: (i32, i32)) -> Card {
    Card {
        picture: ltrb(p[0], p[1], p[2], p[3]),
        name: ltrb(n[0], n[1], n[2], n[3]),
        hint: ltrb(h[0], h[1], h[2], h[3]),
        arrow,
    }
}

const EASY: [Card; 3] = [
    card([164, 233, 218, 301], [146, 303, 233, 328], [170, 331, 208, 351], (180, 218)),
    card([293, 249, 347, 317], [274, 319, 361, 344], [299, 347, 337, 367], (309, 234)),
    card([421, 233, 475, 301], [403, 303, 490, 328], [427, 331, 465, 351], (439, 218)),
];
const HARD: [Card; 5] = [
    card([101, 222, 155, 290], [84, 291, 171, 316], [107, 319, 145, 339], (118, 208)),
    card([199, 233, 253, 301], [181, 303, 268, 328], [205, 331, 243, 351], (218, 219)),
    card([293, 249, 347, 317], [275, 319, 362, 344], [299, 347, 337, 367], (311, 234)),
    card([387, 233, 441, 301], [369, 303, 456, 328], [393, 331, 431, 351], (403, 218)),
    card([484, 221, 538, 289], [466, 291, 553, 316], [490, 319, 528, 339], (501, 208)),
];

fn cards(level: Level) -> &'static [Card] {
    match level {
        Level::Easy => &EASY,
        Level::Hard => &HARD,
    }
}

/// A label in font 14.
fn t14(rect: Rect, text: &str, colour: u8) -> Text<'_> {
    Text::new(rect, text, 14, colour)
}

/// Birds with a call can be dealt, available or not.
fn singer(cat: &Catalogue) -> impl Fn(u32) -> bool + '_ {
    |t| cat.get(t).is_some_and(|s| s.category == Category::Bird && s.has_call)
}

#[derive(Debug, Default)]
pub struct SongPage {
    game: Game,
}

impl SongPage {
    pub fn new(_c: &Common) -> Self {
        Self::default()
    }

    /// The rules' state (tests).
    pub fn game(&self) -> &Game {
        &self.game
    }

    pub fn press(&mut self, x: i32, y: i32, c: &mut Common) -> Option<Go> {
        match self.game.state.clone() {
            State::Setup => self.setup_press(x, y, c),
            State::Round(round) => {
                let level = self.game.level;
                if SONG.contains(x, y) {
                    if let Some(t) = round.answer_bird() {
                        c.sounds.play(sound::CALL_BASE + u32::from(t.0));
                    }
                    self.game.play();
                } else if let Some(k) = cards(level).iter().position(|k| k.hint.contains(x, y)) {
                    c.sounds.play(sound::HINT);
                    self.game.hint(k);
                } else if let Some(k) = cards(level).iter().position(|k| k.picture.contains(x, y)) {
                    let cat = adapter::catalogue(c);
                    let n = cat.len();
                    match self.game.pick(k, &mut c.pda.rng, n, &singer(&cat)) {
                        Some(Guess::Right) => c.sounds.play(sound::RIGHT),
                        Some(Guess::Wrong) => c.sounds.play(sound::WRONG),
                        None => {}
                    }
                    if self.game.state == State::Over {
                        c.sounds.play(sound::GAME_OVER);
                    }
                }
            }
            State::Over => {
                if PLAY_AGAIN.contains(x, y) {
                    c.sounds.play(sound::PLAY_AGAIN);
                    // Back to the set-up, keeping the choices.
                    let (players, level) = (self.game.players, self.game.level);
                    self.game = Game::new(players, level);
                }
            }
        }
        None
    }

    fn setup_press(&mut self, x: i32, y: i32, c: &mut Common) {
        let g = &mut self.game;
        match CHOICES.iter().position(|(r, _)| r.contains(x, y)) {
            Some(0) => {
                c.sounds.play(sound::ONE_PLAYER);
                g.players = 1;
            }
            Some(1) => {
                c.sounds.play(sound::TWO_PLAYERS);
                g.players = 2;
            }
            Some(2) => {
                c.sounds.play(sound::EASY);
                g.level = Level::Easy;
            }
            Some(3) => {
                c.sounds.play(sound::HARD);
                g.level = Level::Hard;
            }
            _ if PLAY.contains(x, y) => {
                c.sounds.play(sound::PLAY);
                let cat = adapter::catalogue(c);
                g.start(&mut c.pda.rng, cat.len(), &singer(&cat));
            }
            _ => {}
        }
    }

    pub fn draw(&self, fb: &mut Framebuffer, c: &Common) {
        let f = &c.fonts;
        let g = &self.game;
        match &g.state {
            State::Setup => {
                c.sprite(fb, SETUP, ORIGIN.0, ORIGIN.1);
                Text::new(ltrb(69, 89, 571, 139), "Name That Song", 7, ORANGE)
                    .align(HAlign::Centre, VAlign::Top)
                    .draw(fb, f);
                t14(ltrb(132, 167, 319, 199), "Number of players:  ", BLUE).draw(fb, f);
                let count = g.players.to_string();
                t14(ltrb(280, 167, 319, 199), &count, ORANGE).draw(fb, f);
                t14(ltrb(336, 167, 469, 249), "Difficulty Selected:", BLUE).draw(fb, f);
                let level = if g.level == Level::Easy { "Easy" } else { "Hard" };
                t14(ltrb(481, 167, 571, 199), level, ORANGE).draw(fb, f);
                let chosen = [
                    g.players == 1,
                    g.players == 2,
                    g.level == Level::Easy,
                    g.level == Level::Hard,
                ];
                for ((r, _), (&on, sprite)) in CHOICES.iter().zip(chosen.iter().zip(SELECTED)) {
                    if on {
                        c.sprite(fb, sprite, r.x, r.y);
                    }
                }
                t14(PLAY, "Play", ORANGE).centred().draw(fb, f);
            }
            State::Round(r) => self.draw_round(fb, c, r),
            State::Over => {
                c.sprite(fb, OVER, ORIGIN.0, ORIGIN.1);
                Text::new(ltrb(69, 99, 571, 139), "Game Over", 7, ORANGE)
                    .align(HAlign::Centre, VAlign::Top)
                    .draw(fb, f);
                let rows = [
                    (ltrb(69, 215, 507, 259), ltrb(347, 215, 571, 259)),
                    (ltrb(69, 244, 507, 299), ltrb(347, 244, 571, 299)),
                ];
                for (i, (label, score)) in rows.iter().take(g.players).enumerate() {
                    let text = format!("Player {} Score:", i + 1);
                    Text::new(*label, &text, 14, BLUE).centred().draw(fb, f);
                    let s = g.scores.get(i).copied().unwrap_or(0).to_string();
                    Text::new(*score, &s, 14, ORANGE)
                        .align(HAlign::Left, VAlign::Centre)
                        .draw(fb, f);
                }
                if g.players == 2 {
                    Text::new(ltrb(69, 144, 531, 179), &g.winner_text(), 5, RED)
                        .centred()
                        .multi()
                        .draw(fb, f);
                }
                Text::new(PLAY_AGAIN, "Play Again", 14, ORANGE).centred().draw(fb, f);
            }
        }
    }

    fn draw_round(&self, fb: &mut Framebuffer, c: &Common, r: &Round) {
        let fonts = &c.fonts;
        let g = &self.game;
        c.sprite(fb, ROUND, ORIGIN.0, ORIGIN.1);
        let overlay = if g.level == Level::Easy { OVERLAY_EASY } else { OVERLAY_HARD };
        c.sprite(fb, overlay, ORIGIN.0, ORIGIN.1);
        c.sprite(fb, STRIP, 69, 353);
        t14(ltrb(106, 138, 176, 154), "Round", BLUE).draw(fb, fonts);
        t14(ltrb(163, 138, 206, 154), &r.number.to_string(), ORANGE).draw(fb, fonts);
        t14(ltrb(106, 159, 269, 169), "Max Score This Round:", BLUE).multi().draw(fb, fonts);
        t14(ltrb(167, 179, 269, 199), &r.max_score.to_string(), ORANGE).draw(fb, fonts);
        let players = [
            (ltrb(404, 138, 541, 154), ltrb(523, 138, 569, 154)),
            (ltrb(404, 159, 538, 169), ltrb(523, 159, 569, 169)),
        ];
        for (i, (l, s)) in players.iter().take(g.players).enumerate() {
            let colour = if r.player == i { RED } else { BLUE };
            t14(*l, &format!("Player {} Score:", i + 1), colour).draw(fb, fonts);
            t14(*s, &g.scores.get(i).copied().unwrap_or(0).to_string(), ORANGE).draw(fb, fonts);
        }
        let prompt = if r.played { "Select a Bird" } else { "Play Song" };
        Text::new(ltrb(69, 210, 571, 249), prompt, 5, 147)
            .align(HAlign::Centre, VAlign::Top)
            .draw(fb, fonts);
        if r.button_lit {
            c.sprite(fb, PLAYED, SONG.x, SONG.y);
        }
        if !r.played {
            c.sprite(fb, POINTER, 311, 199);
        }
        for (k, (card, bird)) in cards(g.level).iter().zip(&r.cards).enumerate() {
            if let Some(t) = bird {
                c.sprite(fb, CARD_BASE + u32::from(t.0), card.picture.x, card.picture.y);
                let name = c.sim.tables().record(*t).map_or("", |rec| rec.name.as_str());
                Text::new(card.name, name, 2, 148).centred().multi().draw(fb, fonts);
            }
            if r.cover == Some(k) {
                c.sprite(fb, COVER, card.picture.x, card.picture.y);
            }
            if r.played {
                c.sprite(fb, ARROW, card.arrow.0, card.arrow.1);
            }
            let colour = match r.hint {
                None => BLUE,
                Some(h) if h == k => NAVY,
                Some(_) => PALE,
            };
            if r.hint == Some(k) {
                c.sprite(fb, MARKER, card.hint.x, card.hint.y);
            }
            Text::new(card.hint, "Hint", 3, colour).centred().draw(fb, fonts);
        }
        if let Some(t) = r.hint.and_then(|k| r.cards.get(k).copied().flatten()) {
            Text::new(ltrb(169, 364, 197, 382), "Hint:", 3, PALE).draw(fb, fonts);
            let id = CALL_TEXT_BASE + u32::from(t.0);
            let text =
                c.data.resource(ResourceType::CALL_TEXT, id).and_then(|b| CallText::parse(b).ok());
            if let Some(t) = text {
                Text::new(ltrb(199, 362, 450, 410), &t.text, 2, BLUE)
                    .multi()
                    .spacing(-3)
                    .draw(fb, fonts);
            }
        }
    }

    pub fn tip(&self, x: i32, y: i32) -> Option<Tip> {
        if self.game.state != State::Setup {
            return None;
        }
        widgets::tip_of(&CHOICES, TIP_PAGE, x, y)
    }
}
