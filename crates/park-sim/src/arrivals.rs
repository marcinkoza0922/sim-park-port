//! The arrival queue (`objects.md`, Attraction and arrivals): the enqueue rules, and the
//! weekly arrival that takes one type off the front in the second park-wide update.
//!
//! The queue is a stack, stored newest first: a new type goes in at the front, the weekly
//! arrival takes the front (the most recently queued type), and adding to a full queue first
//! drops the oldest entry at the back.

use crate::object::ObjectType;
use crate::spawn::OnAdded;
use crate::state::{World, resolve};

/// The queue holds at most this many types.
pub const QUEUE_LEN: usize = 20;

/// Pushes `object_type` onto the front of the queue unless it is already queued. When the
/// queue is full the oldest entry (the back) is dropped first.
pub fn enqueue(queue: &mut Vec<ObjectType>, object_type: ObjectType) {
    if queue.contains(&object_type) {
        return;
    }
    queue.truncate(QUEUE_LEN - 1);
    queue.insert(0, object_type);
}

/// Takes the type that arrives next: the most recently queued one.
pub fn take_next(queue: &mut Vec<ObjectType>) -> Option<ObjectType> {
    (!queue.is_empty()).then(|| queue.remove(0))
}

impl World<'_> {
    /// Applies the queue rules for an individual of `object_type` that was just added to the
    /// park (placed, born or arriving): its *attracts* type is queued if that type's
    /// population lookup is 0 (the graph population of the last final pass, with a land form's
    /// water form added and cardless animals counting 0; `objects.md` as corrected by R6),
    /// and a structure with a *visitor draw* queues a visitor.
    pub fn on_added(&mut self, object_type: ObjectType) {
        let Some(record) = self.record(object_type) else { return };
        if let Some(n) = record.body.natural()
            && let Some(attracted) = resolve(self.tables, n.attracts)
            && self.population_lookup(attracted) == 0
        {
            enqueue(&mut self.state.arrivals, attracted);
        }
        if record.body.structure().is_some_and(|s| s.visitor_draw != 0) {
            enqueue(&mut self.state.arrivals, ObjectType::VISITOR);
        }
    }

    /// The weekly arrival (`objects.md`, Attraction and arrivals): the front of the queue
    /// arrives. A subsystem may take it ([`crate::Subsystem::place_arrival`]: visitors);
    /// otherwise a natural type appears on a random tile with 1 ≤ *x*, *y* ≤ 126 (*x* drawn
    /// first) if the tile accepts it and, for a plant, holds no fixed object, and is lost
    /// otherwise. A visitor nobody takes is lost.
    pub fn arrival(&mut self, subsystems: &mut [Box<dyn crate::Subsystem>]) {
        let Some(t) = take_next(&mut self.state.arrivals) else { return };
        if subsystems.iter_mut().any(|s| s.place_arrival(self, t)) {
            return;
        }
        let Some(record) = self.record(t).filter(|r| r.body.natural().is_some()) else {
            return;
        };
        let plant = record.category.is_plant();
        let x = 1 + self.state.rng.below(126);
        let y = 1 + self.state.rng.below(126);
        let Some(tile) =
            crate::Tile::new(i32::try_from(x).unwrap_or(0), i32::try_from(y).unwrap_or(0))
        else {
            return;
        };
        if !self.accepts(tile, t) || (plant && self.state.view.object_at(tile).is_some()) {
            return;
        }
        if plant {
            self.spawn_fixed(t, tile, OnAdded::Apply);
        } else {
            self.spawn_creature(t, tile, OnAdded::Apply);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn types(q: &[ObjectType]) -> Vec<u16> {
        q.iter().map(|t| t.0).collect()
    }

    #[test]
    fn new_types_go_in_front_and_arrive_first() {
        let mut q = Vec::new();
        for n in [5, 6, 7] {
            enqueue(&mut q, ObjectType(n));
        }
        assert_eq!(types(&q), [7, 6, 5]);
        enqueue(&mut q, ObjectType(5));
        assert_eq!(types(&q), [7, 6, 5], "already queued: no change, not moved to the front");
        assert_eq!(take_next(&mut q), Some(ObjectType(7)), "newest first");
        assert_eq!(take_next(&mut q), Some(ObjectType(6)));
        enqueue(&mut q, ObjectType(8));
        assert_eq!(take_next(&mut q), Some(ObjectType(8)));
        assert_eq!(take_next(&mut q), Some(ObjectType(5)));
        assert_eq!(take_next(&mut q), None);
    }

    #[test]
    fn a_full_queue_drops_its_oldest_entry() {
        let mut q = Vec::new();
        for n in 1..=20 {
            enqueue(&mut q, ObjectType(n));
        }
        assert_eq!(q.len(), QUEUE_LEN);
        assert_eq!((q[0], q[19]), (ObjectType(20), ObjectType(1)));
        enqueue(&mut q, ObjectType(5));
        assert_eq!(q.len(), 20, "a queued type is not added again");
        enqueue(&mut q, ObjectType(30));
        assert_eq!(q.len(), 20);
        assert_eq!(types(&q[..2]), [30, 20]);
        assert!(!q.contains(&ObjectType(1)), "the oldest went");
        assert_eq!(q[19], ObjectType(2));
        enqueue(&mut q, ObjectType(31));
        assert_eq!(types(&q[..3]), [31, 30, 20]);
        assert_eq!(q[19], ObjectType(3));
    }
}
