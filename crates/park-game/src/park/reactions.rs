//! From sim events to interface sounds (`interface.md` and `objects.md`, Sounds), and small
//! lookups on the sim's tables.

use park_formats::object_table::{Category, SpecialKind};
use park_sim::{Card, DisasterKind, Event, ObjectType, Refusal, Removal, Sim};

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
            Event::DisasterStarted(kind) => add(disaster_sound(*kind)),
            _ => {}
        }
    }
    out
}

/// The sound a disaster plays when it starts (`hazards.md`: fire 4000, dump 4001, aliens
/// 4002, kudzu 4003).
pub fn disaster_sound(kind: DisasterKind) -> u32 {
    match kind {
        DisasterKind::Fire => id::FIRE,
        DisasterKind::GarbageDump => id::GARBAGE_DUMP,
        DisasterKind::Aliens => id::ALIENS,
        DisasterKind::Kudzu => id::KUDZU,
    }
}

/// The sounds a tick's events call for (3E: the random disasters' start sounds), each at most
/// once, in event order.
pub fn tick_sounds(events: &[Event]) -> Vec<u32> {
    let mut out = Vec::new();
    for e in events {
        if let Event::DisasterStarted(kind) = e {
            let n = disaster_sound(*kind);
            if !out.contains(&n) {
                out.push(n);
            }
        }
    }
    out
}

/// The pending facility sound (`visitors.md` §5, `events.md` §4.5): one slot for the whole
/// game, a sound and the facility type it waits for, filled by `Event::FacilitySound` (a later
/// one replaces it) and played the next time a facility of that type is drawn in use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FacilitySound {
    pending: Option<(u32, ObjectType)>,
}

impl FacilitySound {
    /// Takes the newest facility sound among `events`.
    pub fn note(&mut self, events: &[Event]) {
        for e in events {
            if let Event::FacilitySound { sound, facility } = e {
                self.pending = Some((*sound, *facility));
            }
        }
    }

    /// The sound to play now, if a facility of the waiting type is in use (not merely
    /// reserved) with its anchor near the park view.
    pub fn due(&mut self, sim: &Sim, camera: &park_render::Camera) -> Option<u32> {
        let (sound, facility) = self.pending?;
        let near = park_render::Rect::new(
            camera.viewport.x - 2 * park_render::HALF_TILE_W,
            camera.viewport.y,
            camera.viewport.width + 4 * park_render::HALF_TILE_W,
            camera.viewport.height + 8 * park_render::HALF_TILE_H,
        );
        let view = sim.view();
        let drawn = view.of_type(facility).filter_map(|id| view.object(id)).any(|o| {
            let (x, y) = camera.anchor(o.anchor.x(), o.anchor.y());
            o.in_use.is_some_and(|u| u.phase != park_sim::UsePhase::Reserved) && near.contains(x, y)
        });
        drawn.then(|| {
            self.pending = None;
            sound
        })
    }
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

/// The cards of a category, in strip order.
pub fn cards(sim: &Sim, category: Category) -> Vec<Card> {
    sim.cards(category)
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

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use park_formats::object_table::ObjectTable;
    use park_render::{Camera, Rect};
    use park_sim::{ColourSet, InUse, PlacedObject, Tables, Tile, UsePhase};

    use super::*;

    const MERRY: ObjectType = ObjectType(181);

    fn sim_with(anchor: (i32, i32), phase: Option<UsePhase>) -> Sim {
        let objects = ObjectTable::parse(std::iter::empty::<&[u8]>()).unwrap();
        let mut sim = Sim::new(Tables::new(objects, BTreeMap::new(), BTreeMap::new()), 1);
        let in_use = phase.map(|phase| InUse { colours: ColourSet(3), phase, frame: 0 });
        let anchor = Tile::new(anchor.0, anchor.1).unwrap();
        let object = PlacedObject {
            object_type: MERRY,
            anchor,
            footprint: 4,
            dead: false,
            joins: 0,
            in_use,
        };
        sim.view_mut().insert_object(object).unwrap();
        sim
    }

    #[test]
    fn a_facility_sound_waits_for_its_facility_in_use_on_screen() {
        let camera = Camera::new((40, 40), Rect::new(0, 0, 640, 480));
        let queued = [
            Event::FacilitySound { sound: 20_081, facility: ObjectType(178) },
            Event::FacilitySound { sound: 20_085, facility: MERRY },
        ];
        let mut slot = FacilitySound::default();
        slot.note(&queued);
        // Reserved isn't in use; far away isn't drawn.
        assert_eq!(slot.due(&sim_with((45, 45), Some(UsePhase::Reserved)), &camera), None);
        assert_eq!(slot.due(&sim_with((100, 100), Some(UsePhase::Using)), &camera), None);
        let sim = sim_with((45, 45), Some(UsePhase::Arriving));
        assert_eq!(slot.due(&sim, &camera), Some(20_085), "the later sound replaced the first");
        assert_eq!(slot.due(&sim, &camera), None, "played once");
    }

    #[test]
    fn disasters_play_their_start_sounds() {
        let events = [
            Event::DisasterStarted(DisasterKind::GarbageDump),
            Event::DisasterStarted(DisasterKind::Aliens),
            Event::DisasterStarted(DisasterKind::GarbageDump),
        ];
        assert_eq!(tick_sounds(&events), [4001, 4002]);
        assert_eq!(tick_sounds(&[Event::DisasterStarted(DisasterKind::Fire)]), [4000]);
        let sim = sim_with((45, 45), None);
        assert_eq!(command_sounds(&[Event::DisasterStarted(DisasterKind::Kudzu)], &sim), [4003]);
    }
}
