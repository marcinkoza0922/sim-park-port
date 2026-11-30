//! Name That Song's rules (`pda.md` §10): one or two players, five rounds each, a bird's call
//! and 3 (Easy) or 5 (Hard) cards; hints and wrong guesses cost a point of the round's score.
//! The page (`song_page`) draws it and plays the sounds.

use park_sim::ObjectType;

use super::rng::{self, Rng};

pub const ROUNDS: u32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Level {
    #[default]
    Easy,
    Hard,
}

impl Level {
    pub fn cards(self) -> usize {
        match self {
            Self::Easy => 3,
            Self::Hard => 5,
        }
    }

    /// The score a round starts with.
    pub fn max_score(self) -> u32 {
        match self {
            Self::Easy => 6,
            Self::Hard => 10,
        }
    }
}

/// One player's turn in a round.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Round {
    /// 1–5.
    pub number: u32,
    /// 0 or 1.
    pub player: usize,
    /// The birds on the cards (`None` if no bird was left to deal).
    pub cards: Vec<Option<ObjectType>>,
    /// The card whose bird sings.
    pub answer: usize,
    pub max_score: u32,
    hinted: Vec<bool>,
    wrong: Vec<bool>,
    /// The song has been played at least once (the pointer gives way to the card arrows).
    pub played: bool,
    /// The Play Song button shows its "played" picture (until a card is clicked).
    pub button_lit: bool,
    /// The card whose Hint was used last.
    pub hint: Option<usize>,
    /// The card last clicked carries the cover.
    pub cover: Option<usize>,
}

impl Round {
    pub fn answer_bird(&self) -> Option<ObjectType> {
        self.cards.get(self.answer).copied().flatten()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Setup,
    Round(Round),
    Over,
}

/// What a card click did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Guess {
    Right,
    Wrong,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Game {
    pub players: usize,
    pub level: Level,
    pub scores: [u32; 2],
    /// The answers of the rounds played so far (either player's).
    answers: Vec<ObjectType>,
    pub state: State,
}

impl Default for Game {
    fn default() -> Self {
        Self {
            players: 1,
            level: Level::Easy,
            scores: [0; 2],
            answers: Vec::new(),
            state: State::Setup,
        }
    }
}

impl Game {
    /// Play Again (`pda.md` §10, R13 question 8): a new set-up built as when the page is first
    /// built, one player, Easy; nothing of the finished game is kept.
    pub fn play_again(&mut self) {
        *self = Self::default();
    }

    /// Play: round 1 for player 1. `singer(t)` says whether type `t` can be dealt (a bird
    /// with a call); `n` is the number of object types.
    pub fn start(&mut self, rng: &mut Rng, n: u32, singer: &impl Fn(u32) -> bool) {
        self.scores = [0; 2];
        self.answers.clear();
        self.deal(1, 0, rng, n, singer);
    }

    /// Fills the cards in order, each with its own random scan for a singer not already on
    /// the table and not an earlier answer, then draws the answer.
    fn deal(
        &mut self,
        number: u32,
        player: usize,
        rng: &mut Rng,
        n: u32,
        singer: &impl Fn(u32) -> bool,
    ) {
        let count = self.level.cards();
        let mut cards: Vec<Option<ObjectType>> = Vec::with_capacity(count);
        for _ in 0..count {
            let taken = |t: u32| {
                let t = ObjectType(u16::try_from(t).unwrap_or(0));
                cards.contains(&Some(t)) || self.answers.contains(&t)
            };
            let found = rng::scan(rng, n, |t| singer(t) && !taken(t));
            cards.push(found.and_then(|t| u16::try_from(t).ok()).map(ObjectType));
        }
        let answer = rng.below(count);
        self.state = State::Round(Round {
            number,
            player,
            cards,
            answer,
            max_score: self.level.max_score(),
            hinted: vec![false; count],
            wrong: vec![false; count],
            played: false,
            button_lit: false,
            hint: None,
            cover: None,
        });
    }

    /// Play Song pressed.
    pub fn play(&mut self) {
        if let State::Round(r) = &mut self.state {
            r.played = true;
            r.button_lit = true;
            r.cover = None;
        }
    }

    /// Hint on card `k`: the first hint on each card costs a point.
    pub fn hint(&mut self, k: usize) {
        if let State::Round(r) = &mut self.state
            && let Some(h) = r.hinted.get_mut(k)
        {
            if !*h {
                *h = true;
                r.max_score = r.max_score.saturating_sub(1).max(1);
            }
            r.hint = Some(k);
        }
    }

    /// Card `k` clicked. A right guess scores the round and deals the next turn (or ends the
    /// game); a wrong one costs a point the first time on each card.
    pub fn pick(
        &mut self,
        k: usize,
        rng: &mut Rng,
        n: u32,
        singer: &impl Fn(u32) -> bool,
    ) -> Option<Guess> {
        let State::Round(r) = &mut self.state else { return None };
        if k >= r.cards.len() {
            return None;
        }
        r.button_lit = false;
        r.cover = Some(k);
        if k != r.answer {
            if let Some(w) = r.wrong.get_mut(k)
                && !*w
            {
                *w = true;
                r.max_score = r.max_score.saturating_sub(1).max(1);
            }
            return Some(Guess::Wrong);
        }
        let (number, player, score) = (r.number, r.player, r.max_score);
        if let Some(t) = r.answer_bird() {
            self.answers.push(t);
        }
        if let Some(s) = self.scores.get_mut(player) {
            *s += score;
        }
        let (number, player) =
            if player + 1 < self.players { (number, player + 1) } else { (number + 1, 0) };
        if number > ROUNDS {
            self.state = State::Over;
        } else {
            self.deal(number, player, rng, n, singer);
        }
        Some(Guess::Right)
    }

    /// The game-over message for two players.
    pub fn winner_text(&self) -> String {
        let [a, b] = self.scores;
        match a.cmp(&b) {
            std::cmp::Ordering::Equal => "You tied!".to_owned(),
            std::cmp::Ordering::Greater => "Congratulations Player 1--|you won!".to_owned(),
            std::cmp::Ordering::Less => "Congratulations Player 2--|you won!".to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Types 130–156 are birds with calls.
    fn singer(t: u32) -> bool {
        (130..=156).contains(&t)
    }

    fn round(g: &Game) -> &Round {
        match &g.state {
            State::Round(r) => r,
            other => panic!("not in a round: {other:?}"),
        }
    }

    #[test]
    fn dealing_gives_distinct_birds_and_never_repeats_an_answer() {
        let mut rng = Rng::new(9);
        let mut g = Game { level: Level::Hard, players: 2, ..Game::default() };
        g.start(&mut rng, 207, &singer);
        let mut answers = Vec::new();
        while let State::Round(r) = &g.state {
            assert_eq!(r.cards.len(), 5);
            let birds: Vec<u16> = r.cards.iter().map(|c| c.unwrap().0).collect();
            assert!(birds.iter().all(|&b| singer(u32::from(b))));
            let mut unique = birds.clone();
            unique.sort_unstable();
            unique.dedup();
            assert_eq!(unique.len(), 5, "{birds:?}");
            let answer = r.answer_bird().unwrap();
            assert!(!answers.contains(&answer), "an earlier answer came back");
            assert!(answers.iter().all(|a| !r.cards.contains(&Some(*a))));
            answers.push(answer);
            let k = r.answer;
            assert_eq!(g.pick(k, &mut rng, 207, &singer), Some(Guess::Right));
        }
        assert_eq!(g.state, State::Over);
        assert_eq!(answers.len(), 10, "five rounds for each of two players");
        assert_eq!(g.scores, [50, 50]);
        assert_eq!(g.winner_text(), "You tied!");
        g.play_again();
        assert_eq!((g.players, g.level, &g.state), (1, Level::Easy, &State::Setup), "reset");
        assert_eq!(g.scores, [0, 0]);
    }

    #[test]
    fn hints_and_wrong_guesses_cost_once_per_card_down_to_one() {
        let mut rng = Rng::new(2);
        let mut g = Game::default();
        g.start(&mut rng, 207, &singer);
        let answer = round(&g).answer;
        let wrong: Vec<usize> = (0..3).filter(|&k| k != answer).collect();
        g.hint(0);
        g.hint(0);
        assert_eq!(round(&g).max_score, 5, "the second hint on a card is free");
        g.pick(wrong[0], &mut rng, 207, &singer);
        g.pick(wrong[0], &mut rng, 207, &singer);
        assert_eq!(round(&g).max_score, 4);
        assert_eq!(round(&g).cover, Some(wrong[0]));
        g.pick(wrong[1], &mut rng, 207, &singer);
        g.hint(1);
        g.hint(2);
        assert_eq!(round(&g).max_score, 1, "6 − 2 wrong − 3 hints, never below 1");
        g.play();
        assert!(round(&g).played && round(&g).cover.is_none());
        assert_eq!(g.pick(answer, &mut rng, 207, &singer), Some(Guess::Right));
        assert_eq!(g.scores[0], 1);
        assert_eq!((round(&g).number, round(&g).player), (2, 0));
    }

    #[test]
    fn two_players_take_turns_within_a_round() {
        let mut rng = Rng::new(4);
        let mut g = Game { players: 2, ..Game::default() };
        g.start(&mut rng, 207, &singer);
        let k = round(&g).answer;
        g.pick(k, &mut rng, 207, &singer);
        assert_eq!((round(&g).number, round(&g).player), (1, 1));
        let k = round(&g).answer;
        g.hint(k);
        g.pick(k, &mut rng, 207, &singer);
        assert_eq!((round(&g).number, round(&g).player), (2, 0));
        assert_eq!(g.scores, [6, 5]);
        assert_eq!(g.winner_text(), "Congratulations Player 1--|you won!");
    }

    #[test]
    fn too_few_birds_leaves_cards_empty() {
        let mut rng = Rng::new(1);
        let mut g = Game::default();
        g.start(&mut rng, 207, &|t| t == 140);
        assert_eq!(round(&g).cards.iter().flatten().count(), 1);
    }
}
