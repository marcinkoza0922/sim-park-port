//! Money, the budget lines, difficulty and ranger class (`clock-and-money.md`).

/// A whole-dollar amount (the original keeps a signed 32-bit balance).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Money(pub i32);

/// The seven per-year lines of the budget panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Budget {
    pub balance_last_year: Money,
    pub tax_revenue: Money,
    /// Visitor income; in year 0, the starting money.
    pub park_revenue: Money,
    /// Money from email events this year.
    pub eco_awards: Money,
    pub plants: Money,
    pub animals: Money,
    pub people_stuff: Money,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Difficulty {
    /// Preselected on the setup screen.
    #[default]
    Easy,
    Medium,
    Hard,
}

impl Difficulty {
    pub fn starting_money(self) -> Money {
        Money(match self {
            Self::Easy => 15_000,
            Self::Medium => 10_000,
            Self::Hard => 5_000,
        })
    }

    /// The yearly grant ("Tax Revenue").
    pub fn yearly_grant(self) -> Money {
        Money(match self {
            Self::Easy => 5_000,
            Self::Medium => 4_000,
            Self::Hard => 3_000,
        })
    }
}

/// The ranger class, raised by one with each promotion email.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum RangerClass {
    #[default]
    Skink,
    Duck,
    Owl,
    Wolf,
    Elk,
}
