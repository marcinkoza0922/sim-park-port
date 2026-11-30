//! What can be bought, at what price, and how well it suits the climate (`objects.md`,
//! Climate suitability and Which objects can be bought), plus free units.

use park_formats::object_table::{Category, ObjectRecord};

use crate::clock::Climate;
use crate::command::{Card, Rating};
use crate::money::{Money, RangerClass};
use crate::object::ObjectType;
use crate::state::State;
use crate::tables::Tables;

/// Merry-Go-Round: needs Wolf class, or the MERRYMERRY cheat.
pub const MERRY_GO_ROUND: ObjectType = ObjectType(181);
/// Ranger Award: needs Owl class.
pub const RANGER_AWARD: ObjectType = ObjectType(203);
/// Rizzo Award: needs Duck class.
pub const RIZZO_AWARD: ObjectType = ObjectType(204);
/// The Merry-Go-Round's price once MERRYMERRY is typed.
pub const MERRY_PRICE: Money = Money(200);

/// Whether a type's card is in the strip: it has a card picture, and the three gated People
/// Stuff cards also need the ranger class (or, for the Merry-Go-Round, the cheat).
pub fn available(tables: &Tables, state: &State, object_type: ObjectType) -> bool {
    if tables.record(object_type).is_none() {
        return false;
    }
    let card = tables.art(object_type).card;
    let class = state.view.ranger_class;
    match object_type {
        MERRY_GO_ROUND => state.session.merry || (card && class >= RangerClass::Wolf),
        RANGER_AWARD => card && class >= RangerClass::Owl,
        RIZZO_AWARD => card && class >= RangerClass::Duck,
        _ => card,
    }
}

/// The list price of a type (before free units).
pub fn price(tables: &Tables, state: &State, object_type: ObjectType) -> Money {
    if object_type == MERRY_GO_ROUND && state.session.merry {
        return MERRY_PRICE;
    }
    Money(tables.record(object_type).map_or(0, |r| i32::from(r.price())))
}

/// The card's climate suitability. Structures are always good. For natural types, with
/// *p* = ⌊100 · (*H* − *c*) / (*H* − *L*)⌋: animals, and plants that tolerate the climate's
/// rainfall, are poor below 50, fair below 95, else good; plants that would tolerate it only
/// on moist ground (classes one step drier) are poor below 50, else fair; other plants poor.
pub fn rating(record: &ObjectRecord, climate: Climate) -> Rating {
    let Some(natural) = record.body.natural() else { return Rating::Good };
    let (low, high) = climate.range();
    let p = (100 * (high - i32::from(natural.cold_limit))).div_euclid((high - low).max(1));
    let rain = climate.rainfall().bit();
    let tolerates = natural.rainfall_classes & rain != 0;
    let on_moist = (natural.rainfall_classes >> 1) & rain != 0;
    if record.category.is_animal() || tolerates {
        if p < 50 {
            Rating::Poor
        } else if p < 95 {
            Rating::Fair
        } else {
            Rating::Good
        }
    } else if on_moist {
        if p < 50 { Rating::Poor } else { Rating::Fair }
    } else {
        Rating::Poor
    }
}

/// The free units a type has left.
pub fn free_units(state: &State, object_type: ObjectType) -> u16 {
    state.view.free_units.get(&object_type).copied().unwrap_or(0)
}

/// Uses one free unit of `object_type` if it has any; entries that reach 0 are dropped.
pub fn use_free_unit(state: &mut State, object_type: ObjectType) -> bool {
    let units = &mut state.view.free_units;
    let Some(n) = units.get_mut(&object_type) else { return false };
    if *n == 0 {
        units.remove(&object_type);
        return false;
    }
    *n -= 1;
    if *n == 0 {
        units.remove(&object_type);
    }
    true
}

/// The cards of `category` in strip order: natural types sorted by name (byte order, ties in
/// table order), People Stuff in table order.
///
/// The sort quirk (`objects.md`, "Sort quirk"): the sorted range stops one short, so the
/// category's last available type in table order stays at the end of the strip (Sycamore
/// after White Pine, Violet after Water Lily, Snapping Turtle after Tree Frog). People Stuff
/// isn't sorted at all, so the quirk can't show there.
pub fn cards(tables: &Tables, state: &State, category: Category) -> Vec<Card> {
    let mut records: Vec<&ObjectRecord> = tables
        .objects
        .records()
        .iter()
        .filter(|r| r.category == category && available(tables, state, ObjectType(r.id)))
        .collect();
    if category != Category::PeopleStuff {
        let sorted = records.len().saturating_sub(1);
        if let Some(head) = records.get_mut(..sorted) {
            head.sort_by(|a, b| a.name.as_bytes().cmp(b.name.as_bytes()));
        }
    }
    records
        .into_iter()
        .map(|r| {
            let t = ObjectType(r.id);
            Card {
                object_type: t,
                category,
                price: if free_units(state, t) > 0 { Money(0) } else { price(tables, state, t) },
                rating: rating(r, state.view.climate),
            }
        })
        .collect()
}
