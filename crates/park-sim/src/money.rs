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

/// The money cap applied at each year-end.
pub const MONEY_CAP: Money = Money(999_999);
/// Park Revenue per visitor per year.
pub const REVENUE_PER_VISITOR: u32 = 10;
/// What the WARBUCKS cheat sets the money to.
pub const CHEAT_MONEY: Money = Money(100_000);

impl Money {
    #[must_use]
    pub fn saturating_add(self, other: Self) -> Self {
        Self(self.0.saturating_add(other.0))
    }

    #[must_use]
    pub fn saturating_sub(self, other: Self) -> Self {
        Self(self.0.saturating_sub(other.0))
    }
}

impl Budget {
    /// The budget at a new game: everything 0 except Park Revenue, which shows the starting
    /// money.
    pub fn new_game(difficulty: Difficulty) -> Self {
        Self { park_revenue: difficulty.starting_money(), ..Self::default() }
    }

    /// Total Earned: Tax Revenue + Park Revenue + Eco Awards.
    pub fn total_earned(&self) -> Money {
        self.tax_revenue.saturating_add(self.park_revenue).saturating_add(self.eco_awards)
    }

    /// Total Spent: Plants + Animals + People Stuff.
    pub fn total_spent(&self) -> Money {
        self.plants.saturating_add(self.animals).saturating_add(self.people_stuff)
    }
}

/// The year-end budget, in R1's order: last year's balance, the grant, the visitor income
/// (10 · `visitors`, kept to 16 bits), the other lines cleared, then the money raised and
/// capped at [`MONEY_CAP`]. Returns the new money.
pub fn year_end(money: Money, budget: &mut Budget, difficulty: Difficulty, visitors: u32) -> Money {
    let grant = difficulty.yearly_grant();
    let revenue = visitors.wrapping_mul(REVENUE_PER_VISITOR) % 65_536;
    let revenue = Money(i32::try_from(revenue).unwrap_or(0));
    *budget = Budget {
        balance_last_year: money,
        tax_revenue: grant,
        park_revenue: revenue,
        ..Budget::default()
    };
    money.saturating_add(grant).saturating_add(revenue).min(MONEY_CAP)
}

impl Difficulty {
    pub const ALL: [Self; 3] = [Self::Easy, Self::Medium, Self::Hard];
}

impl RangerClass {
    pub const ALL: [Self; 5] = [Self::Skink, Self::Duck, Self::Owl, Self::Wolf, Self::Elk];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn year_end_follows_r1() {
        let mut budget =
            Budget { plants: Money(50), eco_awards: Money(2_500), ..Budget::default() };
        let money = year_end(Money(7_000), &mut budget, Difficulty::Easy, 12);
        assert_eq!(money, Money(7_000 + 5_000 + 120));
        assert_eq!(
            budget,
            Budget {
                balance_last_year: Money(7_000),
                tax_revenue: Money(5_000),
                park_revenue: Money(120),
                ..Budget::default()
            }
        );
        assert_eq!(budget.total_earned(), Money(5_120));
        assert_eq!(budget.total_spent(), Money(0));
        // The visitor income wraps at 16 bits; the cap applies to the total.
        let money = year_end(Money(998_000), &mut budget, Difficulty::Hard, 6_554);
        assert_eq!(budget.park_revenue, Money(4));
        assert_eq!(money, MONEY_CAP);
        let money = year_end(Money(2_000_000), &mut budget, Difficulty::Medium, 0);
        assert_eq!(money, MONEY_CAP);
    }

    #[test]
    fn new_game_budget_shows_starting_money_as_revenue() {
        let b = Budget::new_game(Difficulty::Medium);
        assert_eq!(b.park_revenue, Money(10_000));
        assert_eq!(b.total_earned(), Money(10_000));
    }
}
