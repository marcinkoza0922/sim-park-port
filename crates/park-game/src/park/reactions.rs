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

/// The number of email messages, for the new-mail flag. The sim has no mail yet (wave 3).
pub fn mail_count(_sim: &Sim) -> usize {
    0
}
