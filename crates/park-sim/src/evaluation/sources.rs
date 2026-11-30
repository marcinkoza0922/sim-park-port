//! The event sources (`rizzo.md` §5, `events.md` §3): one list with each source's mail and
//! Rizzo ratings. Each Rizzo appearance re-sorts the list by Rizzo rating (stably), and both
//! the ratings and the mail step follow the list's current order.

use crate::save::Writer;

/// An event source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Source {
    Jokes,
    Advice,
    Promotion,
    NatureFacts,
    BossReminders,
    GettingStarted,
    Trampling,
    GeneralMail,
    GazeboRequests,
    HydrantReminders,
    TrashReminders,
}

impl Source {
    /// The list before the first appearance (`rizzo.md` §3).
    pub const ALL: [Self; 11] = [
        Self::Jokes,
        Self::Advice,
        Self::Promotion,
        Self::NatureFacts,
        Self::BossReminders,
        Self::GettingStarted,
        Self::Trampling,
        Self::GeneralMail,
        Self::GazeboRequests,
        Self::HydrantReminders,
        Self::TrashReminders,
    ];

    /// Whether the source has a mail rating (the six "also mail" sources; the two reminders
    /// never produce mail, `events.md` §3). The others only drive Rizzo.
    pub fn can_mail(self) -> bool {
        matches!(
            self,
            Self::Promotion
                | Self::BossReminders
                | Self::GeneralMail
                | Self::GazeboRequests
                | Self::HydrantReminders
                | Self::TrashReminders
        )
    }

    fn index(self) -> usize {
        Self::ALL.iter().position(|&s| s == self).unwrap_or(0)
    }
}

/// The sources in their current order, with their ratings.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Sources {
    order: [Source; 11],
    /// By [`Source::ALL`] index.
    mail: [i32; 11],
    rizzo: [i32; 11],
}

impl Default for Sources {
    /// The session's start: the initial order, Rizzo ratings 1 (`rizzo.md` §5), mail
    /// ratings 0.
    fn default() -> Self {
        Self { order: Source::ALL, mail: [0; 11], rizzo: [1; 11] }
    }
}

impl Sources {
    /// The current order.
    pub fn order(&self) -> &[Source; 11] {
        &self.order
    }

    pub fn mail_rating(&self, source: Source) -> i32 {
        self.mail.get(source.index()).copied().unwrap_or(0)
    }

    pub fn set_mail_rating(&mut self, source: Source, rating: i32) {
        if let Some(r) = self.mail.get_mut(source.index()) {
            *r = rating;
        }
    }

    pub fn rizzo_rating(&self, source: Source) -> i32 {
        self.rizzo.get(source.index()).copied().unwrap_or(0)
    }

    pub fn set_rizzo_rating(&mut self, source: Source, rating: i32) {
        if let Some(r) = self.rizzo.get_mut(source.index()) {
            *r = rating;
        }
    }

    /// Sorts the list by Rizzo rating, highest first, keeping the current order for ties
    /// (`rizzo.md` §3 step 2).
    pub fn sort_by_rizzo(&mut self) {
        let rizzo = self.rizzo;
        let rating = |s: &Source| rizzo.get(s.index()).copied().unwrap_or(0);
        self.order.sort_by_key(|s| std::cmp::Reverse(rating(s)));
    }

    pub(crate) fn write(&self, w: &mut Writer) {
        for s in self.order {
            w.u8(u8::try_from(s.index()).unwrap_or(0));
        }
        for &r in self.mail.iter().chain(&self.rizzo) {
            w.i32(r);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sort_is_stable_and_keeps_its_order() {
        let mut s = Sources::default();
        assert_eq!(s.order()[0], Source::Jokes);
        s.set_rizzo_rating(Source::GeneralMail, 5);
        s.set_rizzo_rating(Source::Advice, 5);
        s.set_rizzo_rating(Source::Jokes, 0);
        s.sort_by_rizzo();
        assert_eq!(s.order()[..3], [Source::Advice, Source::GeneralMail, Source::Promotion]);
        assert_eq!(s.order()[10], Source::Jokes);
        // Ties keep the order of the previous sort.
        s.set_rizzo_rating(Source::Advice, 1);
        s.set_rizzo_rating(Source::GeneralMail, 1);
        s.sort_by_rizzo();
        assert_eq!(s.order()[..3], [Source::Advice, Source::GeneralMail, Source::Promotion]);
        assert_eq!(Source::ALL.iter().filter(|s| s.can_mail()).count(), 6);
        s.set_mail_rating(Source::Promotion, 3);
        assert_eq!(s.mail_rating(Source::Promotion), 3);
        assert_eq!(s.mail_rating(Source::Jokes), 0);
    }
}
