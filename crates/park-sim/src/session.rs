//! Session state: what lives for the program run rather than the park. It isn't saved, a new
//! park and Park > Open (`Sim::open`) keep it, and a restart (`Sim::load`, `Sim::new`) starts
//! a fresh one. `Sim::state_hash` covers it.
//!
//! The free units are session state too (`objects.md`), but stay in `ParkView::free_units`
//! where the card strip reads them.

use crate::evaluation::Evaluation;
use crate::object::ObjectType;
use crate::save::Writer;

/// One of the four disasters (`hazards.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DisasterKind {
    Fire,
    Kudzu,
    GarbageDump,
    Aliens,
}

impl DisasterKind {
    pub const ALL: [Self; 4] = [Self::Fire, Self::Kudzu, Self::GarbageDump, Self::Aliens];

    /// The types whose presence means this disaster is in progress (`hazards.md` §1).
    pub fn types(self) -> &'static [ObjectType] {
        match self {
            Self::Fire => &ObjectType::FIRES,
            Self::Kudzu => &[ObjectType::KUDZU_GROUND, ObjectType::KUDZU_SHRUB],
            Self::GarbageDump => &[ObjectType::GARBAGE_DUMP],
            Self::Aliens => &[ObjectType::ALIEN_TILE],
        }
    }

    pub(crate) fn code(self) -> u8 {
        match self {
            Self::Fire => 0,
            Self::Kudzu => 1,
            Self::GarbageDump => 2,
            Self::Aliens => 3,
        }
    }
}

/// The screen the shell shows (Rizzo's peeks fail off the park view, `rizzo.md` §1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Screen {
    #[default]
    ParkView,
    /// The park map window over the view.
    Map,
    /// The PDA over the view.
    Pda,
    /// Anything else (setup screens, a message box).
    Other,
}

impl Screen {
    pub const ALL: [Self; 4] = [Self::ParkView, Self::Map, Self::Pda, Self::Other];
}

/// The park view's camera, for what the sim places where the player is looking (the jumping
/// fish, `animals.md` §17): the origin tile at the view's top-left pixel and the view's size
/// in pixels, as `park_render::Camera` has them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ViewRect {
    pub origin: (i32, i32),
    pub width: u32,
    pub height: u32,
}

/// Everything session-scoped the core holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    /// The session clock: 125 ms per running tick plus `Command::Elapsed`. It drives the
    /// evaluation interval, Rizzo's idle time, park age and peek retries.
    pub ms: u64,
    /// *I*, the identification count (`events.md` §2): +1 per correct identification, and
    /// +1 per identified species each time a park is loaded or opened.
    pub identified_count: u32,
    /// The last disaster that started, for the next email (`hazards.md` §7). Hazards set it;
    /// events read and clear it.
    pub disaster_note: Option<DisasterKind>,
    /// Options › Rizzo Off clears it.
    pub rizzo_on: bool,
    pub screen: Screen,
    /// `None` until the shell sends one.
    pub view_rect: Option<ViewRect>,
    /// When idle time starts (`rizzo.md` §5.1): the last press in the park view, the start
    /// or end of an appearance, or the park being created or loaded.
    pub idle_since_ms: u64,
    /// When the park was created or loaded (park age).
    pub park_since_ms: u64,
    /// The MERRYMERRY cheat (`objects.md`): cleared by `NewMap`, `NewPark` and loading.
    pub merry: bool,
    /// The evaluation clock, census, sources and Rizzo's scheduler state.
    pub evaluation: Evaluation,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            ms: 0,
            identified_count: 0,
            disaster_note: None,
            rizzo_on: true,
            screen: Screen::ParkView,
            view_rect: None,
            idle_since_ms: 0,
            park_since_ms: 0,
            merry: false,
            evaluation: Evaluation::default(),
        }
    }
}

impl Session {
    /// Rizzo's idle time in ms.
    pub fn idle_ms(&self) -> u64 {
        self.ms.saturating_sub(self.idle_since_ms)
    }

    /// The park's age in ms (since it was created or loaded).
    pub fn park_age_ms(&self) -> u64 {
        self.ms.saturating_sub(self.park_since_ms)
    }

    /// A park was created, loaded or opened: park age and idle time restart, the census is
    /// out of date, and MERRYMERRY is lost.
    pub(crate) fn park_changed(&mut self) {
        self.park_since_ms = self.ms;
        self.idle_since_ms = self.ms;
        self.evaluation.census_stale = true;
        self.merry = false;
    }

    /// The bytes `Sim::state_hash` covers (not a save format).
    pub(crate) fn write(&self, w: &mut Writer) {
        w.u64(self.ms);
        w.u32(self.identified_count);
        w.u8(self.disaster_note.map_or(0xFF, DisasterKind::code));
        w.bool(self.rizzo_on);
        w.u8(u8::try_from(Screen::ALL.iter().position(|&s| s == self.screen).unwrap_or(0))
            .unwrap_or(0));
        w.bool(self.view_rect.is_some());
        let r = self.view_rect.unwrap_or(ViewRect { origin: (0, 0), width: 0, height: 0 });
        w.i32(r.origin.0);
        w.i32(r.origin.1);
        w.u32(r.width);
        w.u32(r.height);
        w.u64(self.idle_since_ms);
        w.u64(self.park_since_ms);
        w.bool(self.merry);
        self.evaluation.write(w);
    }
}
