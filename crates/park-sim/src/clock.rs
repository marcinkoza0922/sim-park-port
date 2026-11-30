//! Calendar, climate and the weekly climate state (`clock-and-money.md`).

/// One sim tick is one 125 ms frame.
pub const TICK_MS: u32 = 125;
/// A week is 40 ticks (5 s). Its work runs at once on its last tick, and the date changes then.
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
