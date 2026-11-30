//! The arrival queue's enqueue rules (`objects.md`, Attraction and arrivals). Taking one
//! type off the front each week and placing it is wave 3's.

use crate::object::ObjectType;
use crate::state::{World, resolve};

/// The queue holds at most this many types.
pub const QUEUE_LEN: usize = 20;

/// Adds `object_type` to the queue unless it is already there. When the queue is full, the
/// most recently queued type is replaced, so the oldest entries are kept.
pub fn enqueue(queue: &mut Vec<ObjectType>, object_type: ObjectType) {
    if queue.contains(&object_type) {
        return;
    }
    if queue.len() >= QUEUE_LEN {
        if let Some(last) = queue.last_mut() {
            *last = object_type;
        }
    } else {
        queue.push(object_type);
    }
}

impl World<'_> {
    /// Applies the queue rules for an individual of `object_type` that was just added to the
    /// park (placed, born or arriving): its *attracts* type is queued if the park has none of
    /// it, and a structure with a *visitor draw* queues a visitor.
    pub fn on_added(&mut self, object_type: ObjectType) {
        let Some(record) = self.record(object_type) else { return };
        if let Some(n) = record.body.natural()
            && let Some(attracted) = resolve(self.tables, n.attracts)
            && self.population(attracted) == 0
        {
            enqueue(&mut self.state.arrivals, attracted);
        }
        if record.body.structure().is_some_and(|s| s.visitor_draw != 0) {
            enqueue(&mut self.state.arrivals, ObjectType::VISITOR);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queue_keeps_each_type_once_and_replaces_the_newest_when_full() {
        let mut q = Vec::new();
        for n in 1..=20 {
            enqueue(&mut q, ObjectType(n));
        }
        enqueue(&mut q, ObjectType(5));
        assert_eq!(q.len(), 20);
        enqueue(&mut q, ObjectType(30));
        assert_eq!(q.len(), 20);
        assert_eq!(q[18], ObjectType(19));
        assert_eq!(q[19], ObjectType(30));
        enqueue(&mut q, ObjectType(31));
        assert_eq!(q[19], ObjectType(31));
        assert_eq!(q[0], ObjectType(1));
    }
}
