//! Reading and answering messages (`events.md` §4.3–4.5): `Command::Mail` and the EMAIL
//! cheat.

use crate::command::Event;
use crate::mailbox::{MailAction, MailId};
use crate::money::Money;
use crate::state::World;

use super::entries::{Accept, GAZEBO, RentalTerms, accept_of, read_pay};
use crate::visitors::{Rental, rent_gazebo};

/// Adds `amount` to the money (no cap) and to Eco Awards.
pub fn pay_eco_awards(world: &mut World<'_>, amount: Money) {
    let budget = &mut world.state.view.budget;
    budget.eco_awards = budget.eco_awards.saturating_add(amount);
    let money = world.state.view.money.saturating_add(amount);
    world.set_money(money);
}

/// The player left message `id` by `action` (`events.md` §4.3). First the read-pay rule: an
/// unread paying message pays into Eco Awards. Then Leave, Back and No mark it read, Delete
/// removes it, and Yes accepts (on an unanswered Yes/No message) and marks it answered and
/// read, unless a rental aborted (then nothing is marked). An unknown id does nothing.
pub fn leave(world: &mut World<'_>, id: MailId, action: MailAction) {
    let Some(message) = world.state.mailbox.get(id).copied() else { return };
    if !message.read
        && let Some(amount) = read_pay(message.entry)
    {
        pay_eco_awards(world, amount);
    }
    let answered = match action {
        MailAction::Delete => {
            world.state.mailbox.delete(id);
            return;
        }
        MailAction::Leave | MailAction::Back | MailAction::No => false,
        // Yes and No are shown only on an unanswered Yes/No message; anything else just reads.
        MailAction::Yes => match accept_of(message.entry).filter(|_| !message.answered) {
            Some(accept) => {
                if !apply(world, accept) {
                    return;
                }
                true
            }
            None => false,
        },
    };
    if let Some(m) = world.state.mailbox.get_mut(id) {
        m.read = true;
        m.answered |= answered;
    }
}

/// What Yes does (`events.md` §4.4). False when a rental aborted: someone found no tile.
pub fn apply(world: &mut World<'_>, accept: Accept) -> bool {
    match accept {
        Accept::Rental(terms) => rental(world, terms),
        Accept::Gift { species, units } => {
            let free = &mut world.state.view.free_units;
            if units == 0 {
                free.remove(&species);
            } else {
                free.insert(species, units);
            }
            true
        }
        Accept::Camping(fee) => {
            let budget = &mut world.state.view.budget;
            budget.park_revenue = budget.park_revenue.saturating_add(fee);
            let money = world.state.view.money.saturating_add(fee);
            world.set_money(money);
            true
        }
        Accept::Nothing => true,
    }
}

/// A gazebo rental (`events.md` §4.5): the sound is queued first (even with no Gazebo), then
/// the individuals are placed around a random Gazebo and the fee paid. With no Gazebo nothing
/// else happens, and the message still counts as answered; an aborted rental pays nothing.
fn rental(world: &mut World<'_>, terms: RentalTerms) -> bool {
    world.emit(Event::FacilitySound { sound: terms.sound, facility: GAZEBO });
    match rent_gazebo(world, terms.individual, terms.count) {
        Rental::Placed => {
            pay_eco_awards(world, terms.fee);
            true
        }
        Rental::NoGazebo => true,
        Rental::Failed { .. } => false,
    }
}

/// The EMAIL cheat (`events.md` Edge cases): accepts every Yes/No message in the mailbox,
/// newest first, answered or not, read or not, without marking any. An aborted rental
/// doesn't stop the others (the spec doesn't say; decided).
pub fn accept_all(world: &mut World<'_>) {
    let accepts: Vec<Accept> =
        world.state.mailbox.messages().iter().filter_map(|m| accept_of(m.entry)).collect();
    for accept in accepts {
        apply(world, accept);
    }
}
