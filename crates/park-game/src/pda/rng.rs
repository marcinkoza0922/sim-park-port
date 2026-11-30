//! The PDA's own random generator and the random scan of `pda.md` §4.
//!
//! The original draws Identa-Species' and Name That Song's numbers from the sim's shared
//! generator; the port gives the PDA its own (`pda.md`, Edge cases, allows it; decided in
//! `parallel-work.md`, wave 3 step 0), so opening a page never changes the simulation. Only
//! outcomes reach the sim (`Identify`).

/// A 15-bit linear congruential generator, like the C library `rand` the original's
/// generator resembles (the values, not the sequence, matter here).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(seed)
    }

    /// The next 15-bit value.
    pub fn next15(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(214_013).wrapping_add(2_531_011);
        (self.0 >> 16) & 0x7FFF
    }

    /// rand(*m*): one value modulo `m` (0 for `m` = 0).
    pub fn below(&mut self, m: usize) -> usize {
        if m == 0 {
            return 0;
        }
        usize::try_from(self.next15()).unwrap_or(0) % m
    }
}

/// A random scan of the object types 1 … `n` (`pda.md` §4): draw *i* = rand(remaining),
/// remove the *i*-th remaining entry (the last one takes its place), draw the next *i* at once
/// if any remain, then test the removed type; stop at the first that qualifies. Every type is
/// equally likely at each position; a scan that stops at the *k*-th type has drawn *k* + 1
/// numbers (*n* when it runs through).
pub fn scan(rng: &mut Rng, n: u32, mut qualifies: impl FnMut(u32) -> bool) -> Option<u32> {
    let mut left: Vec<u32> = (1..=n).collect();
    if left.is_empty() {
        return None;
    }
    let mut i = rng.below(left.len());
    loop {
        if i >= left.len() {
            return None;
        }
        let t = left.swap_remove(i);
        if !left.is_empty() {
            i = rng.below(left.len());
        }
        if qualifies(t) {
            return Some(t);
        }
        if left.is_empty() {
            return None;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn values_are_15_bit_and_seeded() {
        let mut a = Rng::new(1);
        let mut b = Rng::new(1);
        let xs: Vec<u32> = (0..100).map(|_| a.next15()).collect();
        assert!(xs.iter().all(|&x| x < 0x8000));
        assert_eq!(xs, (0..100).map(|_| b.next15()).collect::<Vec<_>>());
        assert_eq!(Rng::new(5).below(0), 0);
    }

    #[test]
    fn a_scan_visits_every_type_once() {
        let mut rng = Rng::new(7);
        let mut seen = Vec::new();
        assert_eq!(
            scan(&mut rng, 50, |t| {
                seen.push(t);
                false
            }),
            None
        );
        assert_eq!(seen.len(), 50);
        assert_eq!(seen.iter().copied().collect::<BTreeSet<_>>(), (1..=50).collect());
    }

    #[test]
    fn a_scan_stops_at_the_first_qualifying_type_and_counts_its_draws() {
        // Counting draws: a scan that stops at the k-th type tested draws k + 1 numbers.
        let mut rng = Rng::new(3);
        let mut tested = 0;
        let found = scan(&mut rng, 207, |t| {
            tested += 1;
            t % 10 == 0
        });
        assert!(found.is_some_and(|t| t % 10 == 0));
        let mut replay = Rng::new(3);
        for _ in 0..=tested {
            replay.next15();
        }
        assert_eq!(rng, replay);
        assert_eq!(scan(&mut rng, 0, |_| true), None);
    }

    #[test]
    fn scans_are_roughly_uniform() {
        let mut rng = Rng::new(11);
        let mut counts = [0u32; 5];
        for _ in 0..5_000 {
            let t = scan(&mut rng, 5, |_| true).unwrap();
            counts[usize::try_from(t - 1).unwrap()] += 1;
        }
        assert!(counts.iter().all(|&n| (800..1200).contains(&n)), "{counts:?}");
    }
}
