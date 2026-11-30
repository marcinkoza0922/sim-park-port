//! The wave 3 park sections of the save (version 5): identified species, graph slots, the
//! mailbox, the population histories and the cause tallies. Layout: `docs/design/sim.md`,
//! Save format.

use super::{Reader, Writer, corrupt};
use crate::LoadError;
use crate::clock::Calendar;
use crate::history::{History, RING_LENS};
use crate::mailbox::{MAILBOX_LEN, MailId, Mailbox, Message};
use crate::object::ObjectType;
use crate::state::State;
use crate::tallies::Tally;

pub fn write(w: &mut Writer, state: &State) {
    w.len(state.identified.len());
    for t in &state.identified {
        w.u16(t.0);
    }
    for slot in state.graph_slots {
        w.u16(slot.map_or(0, |t| t.0));
    }
    let mail = &state.mailbox;
    w.u32(mail.next_id().0);
    w.len(mail.len());
    for m in mail.messages() {
        w.u32(m.id.0);
        w.u16(m.entry);
        w.u32(m.date.step);
        w.bool(m.read);
        w.bool(m.answered);
    }
    let histories = &state.histories;
    w.u32(histories.samples);
    w.len(histories.iter().count());
    for (t, h) in histories.iter() {
        w.u16(t.0);
        for k in 0..RING_LENS.len() {
            for &v in h.ring(k) {
                w.u32(v);
            }
        }
    }
    w.len(state.tallies.iter().count());
    for (t, tally) in state.tallies.iter() {
        w.u16(t.0);
        for l in tally.weekly {
            w.u32(l);
        }
        for u in tally.running {
            w.f32(u);
        }
    }
}

/// A type number that names a type (not 0).
fn object_type(r: &mut Reader<'_>, what: &str) -> Result<ObjectType, LoadError> {
    match r.u16()? {
        0 => Err(corrupt(format!("{what}: type 0"))),
        n => Ok(ObjectType(n)),
    }
}

pub fn read(r: &mut Reader<'_>, state: &mut State) -> Result<(), LoadError> {
    for _ in 0..r.len(2)? {
        let t = object_type(r, "identified")?;
        if state.identified.last().is_some_and(|&last| last >= t) {
            return Err(corrupt("identified species out of order"));
        }
        state.identified.insert(t);
    }
    for slot in &mut state.graph_slots {
        *slot = match r.u16()? {
            0 => None,
            n => Some(ObjectType(n)),
        };
    }
    let next_id = r.u32()?;
    let count = r.len(12)?;
    if count > MAILBOX_LEN {
        return Err(corrupt(format!("{count} messages")));
    }
    let mut messages: Vec<Message> = Vec::with_capacity(count);
    for _ in 0..count {
        let id = MailId(r.u32()?);
        if id.0 >= next_id || messages.iter().any(|m| m.id == id) {
            return Err(corrupt(format!("message id {}", id.0)));
        }
        let (entry, step) = (r.u16()?, r.u32()?);
        let (read, answered) = (r.bool()?, r.bool()?);
        messages.push(Message { id, entry, date: Calendar { step }, read, answered });
    }
    state.mailbox = Mailbox::restore(messages, next_id);
    state.histories.samples = r.u32()?;
    let ring_len: usize = RING_LENS.iter().sum();
    let mut last = None;
    for _ in 0..r.len(2 + 4 * ring_len)? {
        let t = object_type(r, "history")?;
        if last.is_some_and(|l| l >= t) {
            return Err(corrupt("histories out of order"));
        }
        last = Some(t);
        let mut rings: [Vec<u32>; 5] = Default::default();
        for (ring, &n) in rings.iter_mut().zip(&RING_LENS) {
            for _ in 0..n {
                ring.push(r.u32()?);
            }
        }
        let history = History::from_rings(rings).ok_or_else(|| corrupt("history rings"))?;
        state.histories.insert(t, history);
    }
    last = None;
    // The running total *U* isn't saved: a load starts it at 0 (`animals.md` §13, R13).
    for _ in 0..r.len(2 + 4 * 10)? {
        let t = object_type(r, "tally")?;
        if last.is_some_and(|l| l >= t) {
            return Err(corrupt("tallies out of order"));
        }
        last = Some(t);
        let mut tally = Tally::default();
        for l in &mut tally.weekly {
            *l = r.u32()?;
        }
        for u in &mut tally.running {
            *u = r.f32()?;
        }
        state.tallies.insert(t, tally);
    }
    Ok(())
}
