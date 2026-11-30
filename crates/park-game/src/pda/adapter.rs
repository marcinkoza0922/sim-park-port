//! Local adapters: every read and write the PDA makes on the sim goes through this file.
//!
//! Wave 3's step 0 (task 3S) adds what the PDA needs to `park-sim`: the mailbox and its
//! `Mail` command, identified marks and `Identify`, population histories (graph values and
//! the graph population), the graph slots and `SetGraphSlots`, the cause tallies,
//! `SetClimate` and `SetScreen`. Until it lands, these are stand-ins over today's
//! [`park_sim::Sim`], with the state the sim will own kept in [`Local`] (in the session):
//! - population: the live count, with a tree's stages and a land animal's water form added
//!   (`pda.md`, Game state), instead of the last weekly sample;
//! - graph values: that population as the newest value, zeros before it;
//! - cause tallies: zero, so the census shows no warning marks;
//! - identified marks, the identification count and the graph slots: kept locally;
//! - the mailbox: a local list (empty unless a test fills it) whose flags follow
//!   `events.md` §4.3, without the money and gifts;
//! - Change Park Location sets the park's climate directly (not a recorded command);
//! - `SetScreen`: nothing.

use std::collections::{BTreeMap, BTreeSet};

use park_formats::object_table::{Category, SpecialKind};
use park_sim::{Climate, ObjectType};

use super::graphs::Years;
use crate::common::Common;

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

/// How a message is left (`pda.md` §7, `events.md` §4.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MailAction {
    /// Another tab, or the PDA closed.
    Leave,
    Back,
    Delete,
    Yes,
    No,
}

/// The stand-ins' state (see the module notes).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Local {
    pub identified: BTreeSet<ObjectType>,
    /// The identification count *I* (`events.md` §2).
    pub identifications: u32,
    pub slots: [Option<ObjectType>; 5],
    pub mail: Vec<LocalMessage>,
}

impl Local {
    /// Delivers email `entry` dated `date` at the top of the stand-in mailbox; its id.
    pub fn deliver(&mut self, entry: u16, date: &str) -> u32 {
        let id = self.mail.iter().map(|m| m.message.id + 1).max().unwrap_or(1);
        let message = Message { id, entry, date: date.to_owned(), read: false, answered: false };
        self.mail.insert(0, LocalMessage { message, deleted: false });
        id
    }

    /// Newest first, without deleted messages, at most 19 (`events.md` §4.2).
    pub fn mailbox(&self) -> Vec<Message> {
        self.mail.iter().filter(|m| !m.deleted).take(19).map(|m| m.message.clone()).collect()
    }

    /// The flags of `events.md` §4.3: every way out marks the message read, Delete deletes
    /// it, and only Yes marks it answered (No leaves the question open).
    pub fn mail(&mut self, id: u32, action: MailAction) {
        let Some(m) = self.mail.iter_mut().find(|m| m.message.id == id) else { return };
        match action {
            MailAction::Leave | MailAction::Back | MailAction::No => m.message.read = true,
            MailAction::Delete => m.deleted = true,
            MailAction::Yes => {
                m.message.answered = true;
                m.message.read = true;
            }
        }
    }
}

/// A stand-in mailbox entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalMessage {
    pub message: Message,
    pub deleted: bool,
}

/// Every object type as the pages see it now.
pub fn catalogue(c: &Common) -> Catalogue {
    let sim = &c.sim;
    let view = sim.view();
    let mut own: BTreeMap<u16, u32> = BTreeMap::new();
    for (_, o) in view.objects().filter(|(_, o)| !o.dead) {
        *own.entry(o.object_type.0).or_default() += 1;
    }
    for (_, cr) in view.creatures() {
        *own.entry(cr.object_type.0).or_default() += 1;
    }
    let records = sim.tables().objects.records();
    let mut graph: BTreeMap<u16, u32> = BTreeMap::new();
    for r in records {
        let n = own.get(&r.id).copied().unwrap_or(0);
        // A tree stage counts on its mature stage; a water form also on its land form.
        let mut target = r.id;
        for _ in 0..8 {
            let next = sim.tables().record(ObjectType(target)).and_then(|t| t.body.growth());
            match next.and_then(|g| u16::try_from(g.next_stage).ok()).filter(|&s| s != 0) {
                Some(s) => target = s,
                None => break,
            }
        }
        *graph.entry(target).or_default() += n;
        if r.special_kind() == SpecialKind::WaterForm
            && let Some(land) = r.body.natural().and_then(|n| u16::try_from(n.offspring).ok())
        {
            *graph.entry(land).or_default() += n;
        }
    }
    let local = &c.pda.local;
    let species = records
        .iter()
        .map(|r| {
            let t = ObjectType(r.id);
            Species {
                object_type: t,
                name: r.name.clone(),
                category: r.category,
                available: sim.is_available(t),
                identified: local.identified.contains(&t),
                population: graph.get(&r.id).copied().unwrap_or(0),
                live: own.get(&r.id).copied().unwrap_or(0),
                max_health: r.common.max_health,
                tallies: Tallies::default(),
                has_call: c.data.sound(super::sound::CALL_BASE + u32::from(r.id)).is_some(),
            }
        })
        .collect();
    Catalogue::new(species)
}

/// A right guess on Identa-Species: marks the type identified and counts it.
pub fn identify(c: &mut Common, t: ObjectType) {
    c.pda.local.identified.insert(t);
    c.pda.local.identifications += 1;
}

/// The mailbox, newest first, trimmed (no deleted messages, at most 19).
pub fn mailbox(c: &Common) -> Vec<Message> {
    c.pda.local.mailbox()
}

/// Leaves message `id` by `action` (the sim also pays, accepts gifts and rentals).
pub fn mail(c: &mut Common, id: u32, action: MailAction) {
    c.pda.local.mail(id, action);
}

/// The 50 values of a type's Population Graph at a scale, newest first (`pda.md` §9).
pub fn graph_values(c: &Common, t: ObjectType, _years: Years) -> [u32; 50] {
    let mut v = [0; 50];
    if let Some(first) = v.first_mut() {
        *first = catalogue(c).get(u32::from(t.0)).map_or(0, |s| s.population);
    }
    v
}

pub fn graph_slots(c: &Common) -> [Option<ObjectType>; 5] {
    c.pda.local.slots
}

pub fn set_graph_slots(c: &mut Common, slots: [Option<ObjectType>; 5]) {
    c.pda.local.slots = slots;
}

/// Change Park Location's "OK, Change".
pub fn set_climate(c: &mut Common, climate: Climate) {
    c.sim.view_mut().climate = climate;
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mailbox_flags_and_trimming() {
        let mut l = Local::default();
        let ids: Vec<u32> = (0..21).map(|e| l.deliver(e, "May. '00")).collect();
        let shown = l.mailbox();
        assert_eq!(shown.len(), 19, "at most 19");
        assert_eq!(shown[0].id, ids[20], "newest first");
        l.mail(ids[20], MailAction::No);
        assert!(l.mailbox()[0].read && !l.mailbox()[0].answered, "No keeps the question open");
        l.mail(ids[20], MailAction::Yes);
        assert!(l.mailbox()[0].answered);
        l.mail(ids[19], MailAction::Delete);
        assert_eq!(l.mailbox()[1].id, ids[18]);
        assert_eq!(l.mailbox().len(), 19, "an older one comes back into view");
    }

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
