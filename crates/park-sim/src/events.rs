//! Email, the census and promotions (`events.md`, R8; money and gifts in
//! `clock-and-money.md`, rentals in `visitors.md` §1b): the events subsystem, after hazards in the
//! registry.
//!
//! - `Census` stage: the census of the counted species, visitors and facilities, and the
//!   running total *D* ([`census`]);
//! - `Rate` stage: the mail ratings of the four mail-capable sources (promotion, boss
//!   reminders, general mail, gazebo requests) and the two dead reminders ([`rate`]);
//! - `Mail` stage: the mail step over the sources' current order ([`pick`]), delivering into
//!   the core mailbox; a promotion raises the ranger class at once;
//! - `Command::Mail`: money on first read and close, Yes/No outcomes (rentals, gifts, the
//!   camping fee) ([`read`]), and the EMAIL cheat.
//!
//! What other parts call: [`asks`] and [`mail_date`] (the PDA), [`deliver`] and
//! [`crate::Sim::deliver_mail`] (tests and tools), [`promotion_due`] (Rizzo's promotion
//! rating, 3G). Decisions and deviations: `docs/design/sim.md`, "Events and mail (3D)".

mod census;
mod entries;
mod pick;
mod rate;
mod read;

#[cfg(test)]
mod tests;

use crate::LoadError;
use crate::command::{Command, Event};
use crate::evaluation::{EVALUATION_MS, Evaluation, Stage};
use crate::mailbox::MailId;
use crate::place::HINT_AFTER;
use crate::save::{Reader, Writer};
use crate::state::World;
use crate::subsystem::Subsystem;

pub use census::{HYDRANT, TRASH_CAN, is_counted};
pub use entries::{
    Accept, DEER, ENTRIES, GAZEBO, GIFT_UNITS, RentalTerms, accept_of, asks, mail_date, read_pay,
    rental_terms,
};
pub use rate::{MAIL_ON, PROMOTION_ON, promotion_due};

/// The events subsystem. Its only state is session state: when the mail step last ran while a
/// terrain hint was pending (the guard of [`Events::hint_blocks_mail`]).
#[derive(Debug, Clone, Copy, Default)]
pub struct Events {
    /// The session time of the mail step that ran while the current terrain hint was pending;
    /// `None` when no hint is pending.
    hint_mail_ms: Option<u64>,
}

/// Whether a terrain hint is pending and forcing evaluations (`evaluation.rs`).
fn hint_pending(world: &World<'_>) -> bool {
    world.state.session.rizzo_on && world.state.hint.count >= HINT_AFTER
}

impl Events {
    /// A guard for the known transient of `docs/design/sim.md`: until Rizzo (3G) clears the
    /// hint when an appearance starts, a pending terrain hint forces an evaluation on every
    /// tick, and every one of them would make a mail step. Here, while the hint is still
    /// pending at the mail step, only the first mail step runs (the hint's extra chance of
    /// mail, `events.md` §1) and then one per [`EVALUATION_MS`]. Once Rizzo clears the hint
    /// in the `Schedule` stage, the hint is never pending at the mail step and this does
    /// nothing.
    fn hint_blocks_mail(&mut self, world: &World<'_>) -> bool {
        if !hint_pending(world) {
            self.hint_mail_ms = None;
            return false;
        }
        let now = world.state.session.ms;
        match self.hint_mail_ms {
            Some(at) if now < at.saturating_add(EVALUATION_MS) => true,
            _ => {
                self.hint_mail_ms = Some(now);
                false
            }
        }
    }
}

impl Subsystem for Events {
    fn name(&self) -> &'static str {
        "events"
    }

    fn evaluate(&mut self, world: &mut World<'_>, stage: Stage, eval: &mut Evaluation) {
        match stage {
            Stage::Census => {
                eval.census = census::count(world, &mut eval.totals);
            }
            Stage::Rate => rate::rate(world, eval),
            Stage::Mail => {
                if !self.hint_blocks_mail(world) {
                    pick::mail_step(world, eval);
                }
            }
            Stage::Pass => {
                if !hint_pending(world) {
                    self.hint_mail_ms = None;
                }
            }
            Stage::Schedule | Stage::Rerated => {}
        }
    }

    fn command(&mut self, world: &mut World<'_>, command: &Command) -> bool {
        if let Command::Mail { id, action } = *command {
            read::leave(world, id, action);
            return true;
        }
        false
    }

    fn cheat(&mut self, world: &mut World<'_>, word: &str) -> bool {
        if word != "EMAIL" {
            return false;
        }
        world.emit(Event::Cheat(word.to_owned()));
        read::accept_all(world);
        true
    }

    fn save_session(&self, out: &mut Writer) {
        out.bool(self.hint_mail_ms.is_some());
        out.u64(self.hint_mail_ms.unwrap_or(0));
    }

    fn load_session(&mut self, input: &mut Reader<'_>) -> Result<(), LoadError> {
        let some = input.bool()?;
        let at = input.u64()?;
        self.hint_mail_ms = some.then_some(at);
        Ok(())
    }

    fn clone_box(&self) -> Box<dyn Subsystem> {
        Box::new(*self)
    }
}

/// Adds a message with email entry `entry` at the top of the mailbox, dated today, and emits
/// `Event::MailArrived` (`events.md` §3). Beyond [`crate::MAILBOX_LEN`] the oldest goes.
pub fn deliver(world: &mut World<'_>, entry: u16) -> MailId {
    let date = world.state.view.calendar;
    let id = world.state.mailbox.deliver(entry, date);
    world.emit(Event::MailArrived(id));
    id
}

impl crate::Sim {
    /// Delivers a message with email entry `entry` as the mail step would (for tests and
    /// tools: a message to read without waiting for the sources). `None`, and nothing
    /// delivered, without an open park or for an entry past the last (102).
    pub fn deliver_mail(&mut self, entry: u16) -> Option<(MailId, Vec<Event>)> {
        if !self.state.park_open || entry >= ENTRIES {
            return None;
        }
        let mut world = World::new(&self.tables, &mut self.state);
        let id = deliver(&mut world, entry);
        Some((id, world.events))
    }
}
