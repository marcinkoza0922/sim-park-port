//! The mailbox (`events.md` §4): the storage and its bookkeeping. Which messages arrive and
//! what reading or answering them does are the events subsystem's (3D).
//!
//! Messages have stable ids, since the list can change while the PDA shows it. The list is
//! trimmed when a message arrives (the original trims lazily when the list is next looked at;
//! decided in `docs/design/parallel-work.md`, Wave 3), and a deleted message goes at once.

use crate::clock::Calendar;

/// At most this many messages are kept; an arrival beyond it drops the oldest.
pub const MAILBOX_LEN: usize = 19;

/// A message's handle: from one counter per park, never reused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MailId(pub u32);

/// One message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Message {
    pub id: MailId,
    /// The email entry, `COMPUTER.SPD` type 7 group 16000 entry 0–102.
    pub entry: u16,
    /// The date it arrived (shown as `May. '00`).
    pub date: Calendar,
    pub read: bool,
    pub answered: bool,
}

/// What the player did with an open message (`events.md` §4.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MailAction {
    /// Left it another way: closed the PDA or switched tabs.
    Leave,
    Back,
    Delete,
    Yes,
    No,
}

impl MailAction {
    pub const ALL: [Self; 5] = [Self::Leave, Self::Back, Self::Delete, Self::Yes, Self::No];
}

/// The messages, newest first.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Mailbox {
    messages: Vec<Message>,
    next_id: u32,
}

impl Default for Mailbox {
    fn default() -> Self {
        Self { messages: Vec::new(), next_id: 1 }
    }
}

impl Mailbox {
    /// The messages, newest first.
    pub fn messages(&self) -> &[Message] {
        &self.messages
    }

    pub fn len(&self) -> usize {
        self.messages.len()
    }

    pub fn is_empty(&self) -> bool {
        self.messages.is_empty()
    }

    pub fn get(&self, id: MailId) -> Option<&Message> {
        self.messages.iter().find(|m| m.id == id)
    }

    pub fn get_mut(&mut self, id: MailId) -> Option<&mut Message> {
        self.messages.iter_mut().find(|m| m.id == id)
    }

    /// The handle the next message will get.
    pub fn next_id(&self) -> MailId {
        MailId(self.next_id)
    }

    /// Adds a message at the top, unread, dropping the oldest beyond [`MAILBOX_LEN`].
    pub fn deliver(&mut self, entry: u16, date: Calendar) -> MailId {
        let id = MailId(self.next_id);
        self.next_id = self.next_id.wrapping_add(1);
        self.messages.insert(0, Message { id, entry, date, read: false, answered: false });
        self.messages.truncate(MAILBOX_LEN);
        id
    }

    /// Removes a message; false if there is none.
    pub fn delete(&mut self, id: MailId) -> bool {
        let before = self.messages.len();
        self.messages.retain(|m| m.id != id);
        self.messages.len() != before
    }

    /// The plain bookkeeping of an action, with no money or gifts: Leave, Back and No mark the
    /// message read, Yes marks it answered and read, Delete removes it. The sim applies this
    /// when no subsystem handles a `Command::Mail`.
    pub fn apply(&mut self, id: MailId, action: MailAction) {
        if action == MailAction::Delete {
            self.delete(id);
            return;
        }
        if let Some(m) = self.get_mut(id) {
            m.read = true;
            m.answered |= action == MailAction::Yes;
        }
    }

    /// Rebuilds a mailbox from saved parts (loading).
    pub(crate) fn restore(messages: Vec<Message>, next_id: u32) -> Self {
        Self { messages, next_id }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_first_trimmed_with_stable_ids() {
        let mut mail = Mailbox::default();
        let date = Calendar { step: 17 };
        let ids: Vec<MailId> = (0..25).map(|e| mail.deliver(e, date)).collect();
        assert_eq!(mail.len(), MAILBOX_LEN);
        assert_eq!(mail.messages()[0].entry, 24);
        assert_eq!(mail.messages()[18].entry, 6, "the oldest went");
        assert!(mail.get(ids[5]).is_none());
        let id = ids[20];
        mail.apply(id, MailAction::No);
        assert!(mail.get(id).unwrap().read);
        assert!(!mail.get(id).unwrap().answered);
        mail.apply(id, MailAction::Yes);
        assert!(mail.get(id).unwrap().answered);
        mail.apply(id, MailAction::Delete);
        assert!(mail.get(id).is_none());
        assert_eq!(mail.len(), MAILBOX_LEN - 1);
        assert_eq!(mail.next_id(), MailId(26));
    }
}
