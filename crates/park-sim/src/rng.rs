//! The sim's one random generator (`docs/design/sim.md`, Randomness).
//!
//! It is the linear congruential generator `park-rendering.md` §13 and `clock-and-money.md`
//! (Q4) describe, so the map generator's statistics match the original's. The original's
//! sequences are not reproduced: the port draws in its own order and seeds from
//! [`crate::Sim::new`]'s seed.

/// state ← state · 1 103 515 245 + 12 345 (mod 2³²); each draw is bits 16–30 of the state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rng {
    state: u32,
}

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self { state: seed }
    }

    /// The raw state, as saved with a park.
    pub fn state(self) -> u32 {
        self.state
    }

    /// The next 15-bit output, 0…32 767.
    pub fn next_u15(&mut self) -> u32 {
        self.state = self.state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (self.state >> 16) & 0x7FFF
    }

    /// A value in 0…`n` − 1, taken as draw mod `n` (`rand(n)` in the specs). `n` = 0 gives 0
    /// without drawing.
    pub fn below(&mut self, n: u32) -> u32 {
        if n == 0 { 0 } else { self.next_u15() % n }
    }

    /// `below` for sizes and indexes.
    pub fn index(&mut self, n: usize) -> usize {
        let n32 = u32::try_from(n).unwrap_or(u32::MAX);
        usize::try_from(self.below(n32)).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_c_standard_example_generator() {
        // The C standard's rand() with srand(1) starts 16838, 5758, 10113.
        let mut rng = Rng::new(1);
        assert_eq!([rng.next_u15(), rng.next_u15(), rng.next_u15()], [16838, 5758, 10113]);
        assert_eq!(Rng::new(7).below(0), 0);
        let mut a = Rng::new(42);
        let mut b = a;
        assert_eq!(a.below(10), b.next_u15() % 10);
        assert_eq!(a.state(), b.state());
    }
}
