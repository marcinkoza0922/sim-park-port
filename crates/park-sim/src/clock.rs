//! Calendar, climate and the weekly climate state (`clock-and-money.md`).

/// One sim tick is one 125 ms frame.
pub const TICK_MS: u32 = 125;
/// A week is 40 ticks (5 s). Its climate update runs as it starts; the rest of its work runs
/// at once on its last tick, and the date changes then.
pub const TICKS_PER_WEEK: u32 = 40;
pub const STEPS_PER_YEAR: u32 = 48;
pub const STEPS_PER_MONTH: u32 = 4;
/// A new park starts in year 0, May, week 1.
pub const START_STEP: u32 = 17;

/// The calendar: one step counter *s* from which everything else is derived.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Calendar {
    pub step: u32,
}

impl Default for Calendar {
    fn default() -> Self {
        Self { step: START_STEP }
    }
}

impl Calendar {
    /// *t*: step within the year, 0–47.
    pub fn t(self) -> u32 {
        self.step % STEPS_PER_YEAR
    }

    /// Month 0 (January) … 11 (December).
    pub fn month(self) -> u32 {
        self.t() / STEPS_PER_MONTH
    }

    /// Week within the month, 0–3. Monthly work runs on week 0.
    pub fn week(self) -> u32 {
        self.t() % STEPS_PER_MONTH
    }

    /// Year number, starting at 0.
    pub fn year(self) -> u32 {
        self.step / STEPS_PER_YEAR
    }

    /// The season icon shown in the park view.
    pub fn season(self) -> Season {
        match self.t() {
            0..=9 | 46.. => Season::Winter,
            10..=21 => Season::Spring,
            22..=33 => Season::Summer,
            _ => Season::Autumn,
        }
    }
}

/// The season icon (sprites 60–63), a pure function of the calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Season {
    Spring,
    Summer,
    Autumn,
    Winter,
}

/// The vegetation state, recomputed weekly from the temperature. It picks the object image
/// set ([`crate::Look`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Vegetation {
    #[default]
    Green,
    Autumn,
    Winter,
}

/// Rainfall class of a climate (object-table rainfall bits: dry 1, moderate 2, wet 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rainfall {
    Dry,
    Moderate,
    Wet,
}

/// The nine climates, in setup-screen order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Climate {
    Tropical,
    Subtropical,
    Maritime,
    ContinentalWarm,
    ContinentalCool,
    /// The default before a climate is chosen.
    #[default]
    SemiArid,
    Arid,
    Mountain,
    Mediterranean,
}

impl Climate {
    pub const ALL: [Self; 9] = [
        Self::Tropical,
        Self::Subtropical,
        Self::Maritime,
        Self::ContinentalWarm,
        Self::ContinentalCool,
        Self::SemiArid,
        Self::Arid,
        Self::Mountain,
        Self::Mediterranean,
    ];

    /// The game's visible name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Tropical => "Tropical",
            Self::Subtropical => "Subtropical",
            Self::Maritime => "Maritime",
            Self::ContinentalWarm => "Continental Warm",
            Self::ContinentalCool => "Continental Cool",
            Self::SemiArid => "Semi-Arid",
            Self::Arid => "Arid",
            Self::Mountain => "Mountain",
            Self::Mediterranean => "Mediterranean",
        }
    }

    /// (yearly low *L*, yearly high *H*) in °F + 50.
    pub fn range(self) -> (i32, i32) {
        match self {
            Self::Tropical => (115, 143),
            Self::Subtropical => (80, 140),
            Self::Maritime => (80, 125),
            Self::ContinentalWarm => (40, 130),
            Self::ContinentalCool => (30, 120),
            Self::SemiArid => (30, 134),
            Self::Arid => (60, 145),
            Self::Mountain => (20, 120),
            Self::Mediterranean => (80, 137),
        }
    }

    /// Rain shown on the location screen, inches per year.
    pub fn rain_inches(self) -> u32 {
        match self {
            Self::Tropical | Self::Maritime => 60,
            Self::Subtropical => 45,
            Self::ContinentalWarm => 35,
            Self::ContinentalCool => 30,
            Self::SemiArid => 25,
            Self::Arid => 10,
            Self::Mountain | Self::Mediterranean => 20,
        }
    }

    pub fn rainfall(self) -> Rainfall {
        match self {
            Self::Tropical | Self::Subtropical | Self::Maritime => Rainfall::Wet,
            Self::Arid => Rainfall::Dry,
            _ => Rainfall::Moderate,
        }
    }
}

impl Climate {
    /// The temperature *T* (°F + 50) at step-within-year `t`: a symmetric triangle from *L*
    /// in the first week of January to *H* in the first week of July.
    pub fn temperature(self, t: u32) -> i32 {
        let (low, high) = self.range();
        let t = i32::try_from(t % STEPS_PER_YEAR).unwrap_or(0);
        let half = i32::try_from(STEPS_PER_YEAR / 2).unwrap_or(24);
        let x = if t < half { t } else { 2 * half - t };
        low + (high - low) * x / half
    }

    /// The climate's index in setup-screen order (as saved).
    pub fn index(self) -> u8 {
        let i = Self::ALL.iter().position(|&c| c == self).unwrap_or(5);
        u8::try_from(i).unwrap_or(5)
    }

    pub fn from_index(index: u8) -> Option<Self> {
        Self::ALL.get(usize::from(index)).copied()
    }
}

impl Rainfall {
    /// The class's bit in an object type's rainfall classes (dry 1, moderate 2, wet 4).
    pub fn bit(self) -> u8 {
        match self {
            Self::Dry => 1,
            Self::Moderate => 2,
            Self::Wet => 4,
        }
    }
}

impl Vegetation {
    /// The vegetation state for temperature `temperature` (°F + 50) at step-within-year `t`.
    /// The rising half of the year goes straight from winter to green; the falling half
    /// passes through autumn.
    pub fn for_temperature(t: u32, temperature: i32) -> Self {
        if t % STEPS_PER_YEAR < STEPS_PER_YEAR / 2 {
            if temperature > 90 { Self::Green } else { Self::Winter }
        } else if temperature < 80 {
            Self::Winter
        } else if temperature < 100 {
            Self::Autumn
        } else {
            Self::Green
        }
    }
}

/// The cold level 0–3 for temperature `temperature` (°F + 50): clamp(trunc((82 − *T*) / 12)).
pub fn cold_level(temperature: i32) -> u8 {
    u8::try_from(((82 - temperature) / 12).clamp(0, 3)).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_fields_derive_from_the_step() {
        let c = Calendar::default();
        assert_eq!((c.year(), c.month(), c.week(), c.t()), (0, 4, 1, 17));
        let jan = Calendar { step: 48 };
        assert_eq!((jan.year(), jan.month(), jan.week()), (1, 0, 0));
        let seasons: Vec<_> =
            [9, 10, 21, 22, 34, 45, 46].map(|t| Calendar { step: t }.season()).into();
        assert_eq!(
            seasons,
            [
                Season::Winter,
                Season::Spring,
                Season::Spring,
                Season::Summer,
                Season::Autumn,
                Season::Autumn,
                Season::Winter
            ]
        );
    }

    #[test]
    fn temperature_is_a_triangle_between_low_and_high() {
        let c = Climate::ContinentalCool; // 30 … 120
        assert_eq!(c.temperature(0), 30);
        assert_eq!(c.temperature(24), 120);
        assert_eq!(c.temperature(12), 75);
        assert_eq!(c.temperature(36), 75);
        assert_eq!(c.temperature(47), 30 + 90 / 24);
    }

    #[test]
    fn continental_cool_switch_points_match_r1() {
        // R1 "How to verify" 10: autumn at t = 30, winter at t = 35, green again at t = 17.
        let c = Climate::ContinentalCool;
        let veg = |t| Vegetation::for_temperature(t, c.temperature(t));
        assert_eq!(veg(29), Vegetation::Green);
        assert_eq!(veg(30), Vegetation::Autumn);
        assert_eq!(veg(34), Vegetation::Autumn);
        assert_eq!(veg(35), Vegetation::Winter);
        assert_eq!(veg(16), Vegetation::Winter);
        assert_eq!(veg(17), Vegetation::Green);
        assert!((0..48).all(|t| Climate::Tropical.temperature(t) > 100));
    }

    #[test]
    fn cold_level_steps_every_twelve_degrees() {
        assert_eq!(cold_level(83), 0);
        assert_eq!(cold_level(71), 0);
        assert_eq!(cold_level(70), 1);
        assert_eq!(cold_level(58), 2);
        assert_eq!(cold_level(46), 3);
        assert_eq!(cold_level(0), 3);
        assert_eq!(cold_level(200), 0);
    }

    #[test]
    fn climate_indexes_round_trip() {
        for c in Climate::ALL {
            assert_eq!(Climate::from_index(c.index()), Some(c));
        }
        assert_eq!(Climate::default().index(), 5);
        assert_eq!(Climate::from_index(9), None);
    }
}
