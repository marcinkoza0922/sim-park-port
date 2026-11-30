//! The PDA's reads and writes on the sim, in one file: a snapshot of every type for the pages
//! (`Catalogue`), the mailbox, and the commands (`Identify`, `Mail`, `SetGraphSlots`,
//! `SetClimate`) of the wave 3 contract (`docs/design/sim.md`). Two helpers stand in for
//! what `park-sim` doesn't say yet: [`asks`] (which entries ask Yes/No, 3D's) and
//! [`mail_date`] (the date text of a message).

use park_formats::object_table::Category;
use park_sim::{Cause, Climate, Command, GraphYears, MailAction, MailId, ObjectType};

use super::graphs::Years;
use crate::common::Common;
use crate::park::send;

/// What the PDA knows about one object type when a page is built.
#[derive(Debug, Clone, PartialEq)]
pub struct Species {
    pub object_type: ObjectType,
    /// The object-table name.
    pub name: String,
    pub category: Category,
    /// Buyable (a card, or unlocked by the ranger class).
    pub available: bool,
    pub identified: bool,
    /// The graph population: the last weekly sample, with stage and form sums.
    pub population: u32,
    /// The type's own live number of individuals right now (the census marks).
    pub live: u32,
    pub max_health: u8,
    pub tallies: Tallies,
    /// Sound 21000 + type exists.
    pub has_call: bool,
}

impl Species {
    pub fn is_plant(&self) -> bool {
        self.category.is_plant()
    }

    pub fn is_animal(&self) -> bool {
        self.category.is_animal()
    }

    pub fn is_natural(&self) -> bool {
        self.is_plant() || self.is_animal()
    }
}

/// A type's decayed running cause values (`animals.md` §13, `plants.md` §11).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Tallies {
    /// The running total *U*.
    pub total: f32,
    pub predation: f32,
    pub starvation: f32,
}

/// Every object type, in table order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Catalogue {
    species: Vec<Species>,
}

impl Catalogue {
    /// `species` in table order: entry *k* is type *k* + 1.
    pub fn new(species: Vec<Species>) -> Self {
        Self { species }
    }

    /// The number of loaded types, *n* of the random scans.
    pub fn len(&self) -> u32 {
        u32::try_from(self.species.len()).unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.species.is_empty()
    }

    pub fn get(&self, object_type: u32) -> Option<&Species> {
        self.species.get(usize::try_from(object_type.checked_sub(1)?).ok()?)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Species> {
        self.species.iter()
    }
}

/// One message of the mailbox, newest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// Stable while the PDA is open (the list can change meanwhile).
    pub id: u32,
    /// The email entry: resource 16000 + entry.
    pub entry: u16,
    /// "May. '00", set on delivery.
    pub date: String,
    pub read: bool,
    pub answered: bool,
}

impl Message {
    /// Whether the message asks Yes/No (fixed per entry, `events.md` §4.4).
    pub fn asks(&self) -> bool {
        asks(self.entry)
    }
}

/// The entries that ask Yes/No (`events.md` §4.4): the gazebo rentals 0–8, gifts 36, 38, 39,
/// 41, 44, volunteers 42, marshes 63 and camping 72. The sim will say this per message.
pub fn asks(entry: u16) -> bool {
    matches!(entry, 0..=8 | 36 | 38 | 39 | 41 | 42 | 44 | 63 | 72)
}

/// A message's date as the list shows it, "May. '00" (`pda.md` §7): the park view's date
/// with a full stop after the month. (The sim's mailbox keeps the arrival `Calendar`.)
pub fn mail_date(calendar: park_sim::Calendar) -> String {
    crate::park::status::date_text(calendar).replacen(' ', ". ", 1)
}

/// Every object type as the pages see it now.
pub fn catalogue(c: &Common) -> Catalogue {
    let sim = &c.sim;
    let species = sim
        .tables()
        .objects
        .records()
        .iter()
        .map(|r| {
            let t = ObjectType(r.id);
            let tally = sim.tally(t);
            Species {
                object_type: t,
                name: r.name.clone(),
                category: r.category,
                available: sim.is_available(t),
                identified: sim.is_identified(t),
                population: sim.graph_population(t),
                live: u32::try_from(sim.population(t)).unwrap_or(u32::MAX),
                max_health: r.common.max_health,
                tallies: Tallies {
                    total: tally.total,
                    predation: tally.running(Cause::Predation),
                    starvation: tally.running(Cause::Starvation),
                },
                has_call: c.data.sound(super::sound::CALL_BASE + u32::from(r.id)).is_some(),
            }
        })
        .collect();
    Catalogue::new(species)
}

/// A right guess on Identa-Species: marks the type identified and counts it.
pub fn identify(c: &mut Common, t: ObjectType) {
    send(c, Command::Identify(t));
}

/// The mailbox, newest first (the sim keeps it trimmed).
pub fn mailbox(c: &Common) -> Vec<Message> {
    c.sim
        .mailbox()
        .messages()
        .iter()
        .map(|m| Message {
            id: m.id.0,
            entry: m.entry,
            date: mail_date(m.date),
            read: m.read,
            answered: m.answered,
        })
        .collect()
}

/// Leaves message `id` by `action`.
pub fn mail(c: &mut Common, id: u32, action: MailAction) {
    send(c, Command::Mail { id: MailId(id), action });
}

/// The 50 values of a type's Population Graph at a scale, newest first (`pda.md` §9).
pub fn graph_values(c: &Common, t: ObjectType, years: Years) -> [u32; 50] {
    let years = match years {
        Years::One => GraphYears::One,
        Years::Five => GraphYears::Five,
        Years::Ten => GraphYears::Ten,
        Years::Fifty => GraphYears::Fifty,
        Years::Hundred => GraphYears::Hundred,
    };
    c.sim.graph_values(t, years)
}

pub fn graph_slots(c: &Common) -> [Option<ObjectType>; 5] {
    c.sim.graph_slots()
}

pub fn set_graph_slots(c: &mut Common, slots: [Option<ObjectType>; 5]) {
    send(c, Command::SetGraphSlots(slots));
}

/// Change Park Location's "OK, Change".
pub fn set_climate(c: &mut Common, climate: Climate) {
    send(c, Command::SetClimate(climate));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mail_dates() {
        let cal = |step| park_sim::Calendar { step };
        assert_eq!(mail_date(cal(17)), "May. '00");
        assert_eq!(mail_date(cal(48 * 12 + 47)), "Dec. '12");
    }

    #[test]
    fn yes_no_entries() {
        assert!(asks(0) && asks(8) && asks(72) && asks(36));
        assert!(!asks(9) && !asks(43) && !asks(59) && !asks(40));
    }
}
