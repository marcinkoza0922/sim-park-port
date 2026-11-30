//! Small park-view helpers: cheat-word typing, the new-mail flag. (The PDA is `crate::pda`.)

/// The cheat words (`interface.md`, Keyboard).
pub const CHEATS: [&str; 9] = [
    "WARBUCKS",
    "CATSNDOGS",
    "PAVEME",
    "SDI",
    "HIALIENS",
    "MERRYMERRY",
    "BEAUREGARD",
    "RIZME",
    "EMAIL",
];

/// The last ten characters typed in the park view, upper-cased.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CheatBuffer {
    typed: String,
}

impl CheatBuffer {
    pub const LEN: usize = 10;

    /// Adds a typed character; returns the cheat word it completes, if any.
    pub fn push(&mut self, c: char) -> Option<&'static str> {
        self.typed.extend(c.to_uppercase());
        let excess = self.typed.chars().count().saturating_sub(Self::LEN);
        if excess > 0 {
            self.typed = self.typed.chars().skip(excess).collect();
        }
        CHEATS.iter().copied().find(|w| self.typed.ends_with(w))
    }
}

/// The new-mail flag (`events.md` §5): every 5 s, once it isn't flashing, it compares the
/// mailbox size with the size it saw at its previous check; when it grew, the caller plays
/// 20084 and the flag flashes (visible and hidden alternately every 500 ms, 16 changes, then
/// gone). The size seen is remembered at every check, and the shell keeps it across parks
/// (`Common::mail_seen`), so a loaded park with more mail than the last mailbox flashes too.
/// The caller runs it only while the park view is the active screen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MailFlag {
    count: usize,
    next_check: u64,
    changes_left: u32,
    next_change: u64,
    visible: bool,
}

impl MailFlag {
    pub const CHECK_MS: u64 = 5_000;
    pub const CHANGE_MS: u64 = 500;
    pub const CHANGES: u32 = 16;
    pub const SPRITE: u32 = 312;

    /// A flag that last saw `seen` messages; its first check is 5 s from `now`.
    pub fn new(now: u64, seen: usize) -> Self {
        Self { count: seen, next_check: now + Self::CHECK_MS, ..Self::default() }
    }

    /// Advances to `now` with the current mail count; true when the flag starts flashing
    /// (the caller plays the sound). No check is made while it flashes: one that fell due
    /// meanwhile is made as soon as the flash ends.
    pub fn update(&mut self, now: u64, count: usize) -> bool {
        while self.changes_left > 0 && now >= self.next_change {
            self.visible = !self.visible;
            self.changes_left -= 1;
            self.next_change += Self::CHANGE_MS;
        }
        if self.changes_left > 0 || now < self.next_check {
            return false;
        }
        self.next_check = now + Self::CHECK_MS;
        let grew = count > self.count;
        self.count = count;
        if grew {
            self.changes_left = Self::CHANGES - 1;
            self.visible = true;
            self.next_change = now + Self::CHANGE_MS;
        }
        grew
    }

    pub fn visible(&self) -> bool {
        self.visible
    }

    /// The mailbox size seen at the last check.
    pub fn seen(&self) -> usize {
        self.count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cheat_words_complete_on_the_last_letter() {
        let mut b = CheatBuffer::default();
        let hits: Vec<_> = "xxwarbucks".chars().filter_map(|c| b.push(c)).collect();
        assert_eq!(hits, ["WARBUCKS"]);
        let hits: Vec<_> = "merrymerry".chars().filter_map(|c| b.push(c)).collect();
        assert_eq!(hits, ["MERRYMERRY"]);
        let hits: Vec<_> = "Sdi".chars().filter_map(|c| b.push(c)).collect();
        assert_eq!(hits, ["SDI"]);
        let mut b = CheatBuffer::default();
        assert!("WARBUCKX".chars().all(|c| b.push(c).is_none()));
    }

    #[test]
    fn mail_flag_flashes_16_times() {
        let mut f = MailFlag::new(0, 0);
        assert!(!f.update(4_999, 1));
        assert!(f.update(5_000, 1), "the count grew at the 5 s check");
        assert!(f.visible());
        f.update(5_499, 1);
        assert!(f.visible());
        f.update(5_500, 1);
        assert!(!f.visible());
        // 16 changes from 5 s: on at 5.0, 6.0 … 12.0 s, off for good at 12.5 s.
        let mut shown = 0;
        for t in (6_000..14_000).step_by(500) {
            f.update(t, 1);
            shown += u32::from(f.visible());
        }
        assert_eq!(shown, 7, "seven more after the first");
        f.update(20_000, 1);
        assert!(!f.visible());
        assert!(!f.update(30_000, 1), "no new mail");
    }

    #[test]
    fn mail_flag_checks_only_when_not_flashing() {
        let mut f = MailFlag::new(0, 2);
        assert!(f.update(5_000, 3));
        // More mail during the flash: not checked until it ends at 12.5 s, then at once.
        assert!(!f.update(10_000, 4));
        assert!(!f.update(12_000, 4));
        assert!(f.update(12_500, 4), "checked as soon as the flash ended");
        assert_eq!(f.seen(), 4);
    }

    #[test]
    fn mail_flag_ignores_a_full_mailbox_and_remembers_across_parks() {
        // Full: an arrival drops the oldest, the size stays 19.
        let mut f = MailFlag::new(0, 19);
        assert!(!f.update(5_000, 19));
        // A deletion and an arrival between checks cancel out.
        let mut f = MailFlag::new(0, 5);
        assert!(!f.update(5_000, 5));
        // A new park view built from the size seen before: a loaded park with more mail
        // flashes at its first check; one with less doesn't, and lowers the size seen.
        let mut f = MailFlag::new(100_000, 3);
        assert!(f.update(105_000, 6));
        let mut f = MailFlag::new(0, 6);
        assert!(!f.update(5_000, 1));
        assert_eq!(f.seen(), 1);
    }
}
