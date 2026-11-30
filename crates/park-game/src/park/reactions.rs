//! From sim events to interface sounds (`interface.md` and `objects.md`, Sounds), and the
//! local adapters for what the sim's API doesn't offer yet.

use park_formats::object_table::{Category, SpecialKind};
use park_sim::{Card, Event, Money, ObjectType, Rating, Refusal, Removal, Sim};

use crate::sound::id;

/// The sounds a player command's events call for, each at most once, in event order.
pub fn command_sounds(events: &[Event], sim: &Sim) -> Vec<u32> {
    let mut out = Vec::new();
    let mut add = |n: u32| {
        if !out.contains(&n) {
            out.push(n);
        }
    };
    for e in events {
        match e {
            Event::Placed { object_type, .. } => match category(sim, *object_type) {
                Some(c) if c.is_plant() => add(id::PLANT_PLACED),
                Some(c) if c.is_animal() => add(id::ANIMAL_PLACED),
                Some(_) => add(id::STRUCTURE_PLACED),
                None => {}
            },
            Event::Removed { cause: Removal::Bulldozer, .. } | Event::TerrainChanged { .. } => {
                add(id::BULLDOZE);
            }
            Event::Removed { cause: Removal::Net, .. } => add(id::NET_CATCH),
            // Natural species: can't afford, or the ground is wrong. Structures are silent.
            Event::Refused {
                object_type: Some(t),
                reason: Refusal::CantAfford | Refusal::Terrain,
            } if category(sim, *t).is_some_and(|c| c.is_plant() || c.is_animal()) => {
                add(id::REFUSED);
            }
            Event::Cheat(word) if word == "CATSNDOGS" => add(id::KUDZU),
            Event::Cheat(word) if word == "MERRYMERRY" => add(id::EMPTY),
            _ => {}
        }
    }
    out
}

fn category(sim: &Sim, t: ObjectType) -> Option<Category> {
    sim.tables().record(t).map(|r| r.category)
}

/// Whether a type is Kudzu (kind 4): the microphone plays 4003 on it.
pub fn is_kudzu(sim: &Sim, t: ObjectType) -> bool {
    sim.tables().record(t).is_some_and(|r| r.special_kind() == SpecialKind::Kudzu)
}

/// The footprint side of a structure type, at least 1.
pub fn footprint(sim: &Sim, t: ObjectType) -> u8 {
    use park_formats::object_table::Body;
    match sim.tables().record(t).map(|r| r.body) {
        Some(Body::Structure(s)) => s.side(),
        _ => 1,
    }
}

/// The cards of a category. Uses `Sim::cards`; while that returns nothing (the wave 2
/// contract stub), a local adapter builds them from the tables the way `objects.md` describes
/// (types with a card picture, natural types sorted by name, People Stuff in table order),
/// without free units, ranger-class gating or climate ratings.
pub fn cards(sim: &Sim, category: Category) -> Vec<Card> {
    let cards = sim.cards(category);
    if !cards.is_empty() {
        return cards;
    }
    let tables = sim.tables();
    let mut records: Vec<_> = tables
        .objects
        .records()
        .iter()
        .filter(|r| r.category == category && tables.art(ObjectType(r.id)).card)
        .filter(|r| !matches!(r.id, 181 | 203 | 204)) // ranger-class cards, Skink class
        .collect();
    if category != Category::PeopleStuff {
        records.sort_by(|a, b| a.name.as_bytes().cmp(b.name.as_bytes()));
    }
    records
        .into_iter()
        .map(|r| Card {
            object_type: ObjectType(r.id),
            category,
            price: Money(i32::from(r.price())),
            rating: Rating::Good,
        })
        .collect()
}

/// Ambient creature calls (`interface.md`, Ambient calls): every 10 s, up to 20 random
/// species; the first that has a call (sound 21000 + type) and at least one individual in the
/// park sounds. The draw is the shell's own generator, not the sim's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AmbientCalls {
    next_at: u64,
    rng: u32,
}

impl AmbientCalls {
    pub const PERIOD_MS: u64 = 10_000;
    pub const TRIES: u32 = 20;
    pub const CALL_BASE: u32 = 21_000;

    pub fn new(now: u64, seed: u32) -> Self {
        Self { next_at: now + Self::PERIOD_MS, rng: seed | 1 }
    }

    fn next(&mut self) -> u32 {
        // xorshift32
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        self.rng
    }

    /// The call to play at `now`, if one is due and a species qualifies. `has_call` says
    /// whether a type has a call sound.
    pub fn update(&mut self, now: u64, sim: &Sim, has_call: impl Fn(u32) -> bool) -> Option<u32> {
        if now < self.next_at {
            return None;
        }
        self.next_at = now + Self::PERIOD_MS;
        let types = u32::try_from(sim.tables().objects.len()).ok().filter(|&n| n > 0)?;
        let view = sim.view();
        for _ in 0..Self::TRIES {
            let t = self.next() % types + 1;
            let present = || {
                let t = u16::try_from(t).unwrap_or(0);
                view.creatures().any(|(_, c)| c.object_type.0 == t)
                    || view.objects().any(|(_, o)| o.object_type.0 == t)
            };
            if has_call(Self::CALL_BASE + t) && present() {
                return Some(Self::CALL_BASE + t);
            }
        }
        None
    }
}

/// The number of email messages, for the new-mail flag. The sim has no mail yet (wave 3).
pub fn mail_count(_sim: &Sim) -> usize {
    0
}
