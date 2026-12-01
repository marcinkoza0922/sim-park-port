//! The `STAT` chunk: the budget, money, random generator, calendar step, week progress,
//! temperature, ranger class and difficulty.

use crate::Result;
use crate::reader::Reader;

const WHAT: &str = "saved park STAT chunk";

/// Size of the chunk body.
pub const LEN: usize = 52;

/// The seven per-year budget lines of the budget screen, in stored order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Budget {
    /// +0x00: money at the last year-end, before that year's income.
    pub balance_last_year: u32,
    /// +0x04: this year's grant.
    pub tax_revenue: u32,
    /// +0x08: visitor income (in year 0, the starting money).
    pub park_revenue: u32,
    /// +0x0c: money from email events.
    pub eco_awards: u32,
    /// +0x10: spent on plants this year.
    pub plants: u32,
    /// +0x14: spent on animals this year.
    pub animals: u32,
    /// +0x18: spent on people stuff this year.
    pub people_stuff: u32,
}

/// The game's difficulty, chosen on the name screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
}

impl Difficulty {
    pub fn from_raw(raw: u8) -> Option<Self> {
        match raw {
            0 => Some(Self::Easy),
            1 => Some(Self::Medium),
            2 => Some(Self::Hard),
            _ => None,
        }
    }
}

/// The `STAT` chunk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stat {
    pub budget: Budget,
    /// +0x1c: current money (signed whole dollars).
    pub money: i32,
    /// +0x20: the random generator's state.
    pub rng_state: u32,
    /// +0x24: the calendar step *s* (weeks since January of year 0).
    pub step: u32,
    /// +0x28: which part of the week's work is in progress (7 between weeks; 0, 1, 4 mid-week).
    pub week_phase: u8,
    /// +0x29: park option flags: bit 1 (`0x02`) is Options › No Disasters (O3c).
    pub flags: u8,
    /// +0x2a: the temperature of the last climate update, °F + 50.
    pub temperature: u8,
    /// +0x2b: the ranger class, 0 Skink, 1 Duck, 2 Owl, 3 Wolf, 4 Elk (`objects.md`: saved in
    /// `STAT` and restored on load; 0, 1, 2 confirmed by O3c).
    pub ranger_class: u8,
    /// +0x2c: the difficulty (0 easy, 1 medium, 2 hard).
    pub difficulty: u8,
    /// The body as stored, including padding bytes the game leaves uninitialised.
    pub raw: [u8; LEN],
}

impl Stat {
    pub fn parse(body: &[u8]) -> Result<Self> {
        let mut r = Reader::new(body, WHAT);
        if body.len() != LEN {
            return Err(r.error(format!("{} bytes, expected {LEN}", body.len())));
        }
        let budget = Budget {
            balance_last_year: r.u32()?,
            tax_revenue: r.u32()?,
            park_revenue: r.u32()?,
            eco_awards: r.u32()?,
            plants: r.u32()?,
            animals: r.u32()?,
            people_stuff: r.u32()?,
        };
        let money = i32::from_le_bytes(r.u32()?.to_le_bytes());
        let rng_state = r.u32()?;
        let step = r.u32()?;
        let week_phase = r.u8()?;
        let flags = r.u8()?;
        let temperature = r.u8()?;
        let ranger_class = r.u8()?;
        let difficulty = r.u8()?;
        if Difficulty::from_raw(difficulty).is_none() {
            return Err(r.error(format!("difficulty {difficulty} outside 0..=2")));
        }
        let mut raw = [0; LEN];
        raw.copy_from_slice(body);
        Ok(Self {
            budget,
            money,
            rng_state,
            step,
            week_phase,
            flags,
            temperature,
            ranger_class,
            difficulty,
            raw,
        })
    }

    /// Whether Options › No Disasters is enabled (`STAT +0x29` bit 1, O3c).
    pub fn no_disasters(&self) -> bool {
        self.flags & 0x02 != 0
    }

    pub fn difficulty(&self) -> Option<Difficulty> {
        Difficulty::from_raw(self.difficulty)
    }

    /// The ranger class's name, if the byte is in range.
    pub fn ranger_class_name(&self) -> Option<&'static str> {
        ["Skink", "Duck", "Owl", "Wolf", "Elk"].get(usize::from(self.ranger_class)).copied()
    }

    /// Year number (year 0 is the first), month (0 = January) and week in the month (0–3).
    pub fn date(&self) -> (u32, u32, u32) {
        let t = self.step % 48;
        (self.step / 48, t / 4, t % 4)
    }
}
