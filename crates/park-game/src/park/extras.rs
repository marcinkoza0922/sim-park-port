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

/// The new-mail flag: checks the mail count every 5 s; when it grew, plays 20084 and flashes
/// (visible and hidden alternately every 500 ms, 16 changes, then gone).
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

    pub fn new(now: u64, count: usize) -> Self {
        Self { count, next_check: now + Self::CHECK_MS, ..Self::default() }
    }

    /// Advances to `now` with the current mail count; true when the flag starts flashing
    /// (the caller plays the sound).
    pub fn update(&mut self, now: u64, count: usize) -> bool {
        let mut started = false;
        if now >= self.next_check {
            self.next_check = now + Self::CHECK_MS;
            if count > self.count {
                self.changes_left = Self::CHANGES;
                self.visible = false;
                self.next_change = now;
                started = true;
            }
            self.count = count;
        }
        while self.changes_left > 0 && now >= self.next_change {
            self.visible = !self.visible;
            self.changes_left -= 1;
            self.next_change += Self::CHANGE_MS;
        }
        if self.changes_left == 0 && now >= self.next_change {
            self.visible = false;
        }
        started
    }

    pub fn visible(&self) -> bool {
        self.visible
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
}
