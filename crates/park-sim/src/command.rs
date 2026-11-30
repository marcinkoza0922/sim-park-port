//! What the shell sends the sim ([`Command`]) and what comes back ([`Event`]).

use park_formats::object_table::Category;

use crate::clock::{Calendar, Climate, Vegetation};
use crate::mailbox::{MailAction, MailId};
use crate::money::{Budget, Difficulty, Money, RangerClass};
use crate::object::{ObjectId, ObjectType};
use crate::session::{DisasterKind, Screen, ViewRect};
use crate::tile::{Level, Tile};
use crate::view::Layers;

/// The population-graph slots of the PDA (`pda.md` §9), saved with the park.
pub type GraphSlots = [Option<ObjectType>; 5];

/// A player action or setup step. Commands are the only way the shell changes the sim, so a
/// recorded command list plus the seed replays a game exactly.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Command {
    /// Setup "New map": regenerate the terrain (`park-rendering.md` §13). Consumes the sim's
    /// random generator.
    NewMap,
    /// Start a park on the current terrain: money, budget, calendar, objects and the start
    /// origin are reset (the start origin consumes the generator, §11).
    NewPark {
        name: String,
        difficulty: Difficulty,
        climate: Climate,
    },
    /// A card-strip placement (or the Water tool) at the cursor tile. For structures the tile
    /// is the footprint's south corner (largest x and y).
    Place {
        object_type: ObjectType,
        tile: Tile,
    },
    /// The bulldozer at `tile`. `target` is the topmost visible plant or structure under the
    /// pointer, from the renderer's pixel pick; with none, the fixed object on the tile is
    /// used, and with none of those the tile is dried by one level.
    Bulldoze {
        tile: Tile,
        target: Option<ObjectId>,
    },
    /// The net on the topmost visible animal under the pointer.
    Net {
        target: ObjectId,
    },
    /// The microphone on whatever is under the pointer (wave 3: the report).
    Microphone {
        tile: Tile,
        target: Option<ObjectId>,
    },
    /// A card page was built showing these types; each uses one free unit (`objects.md`,
    /// "Which objects can be bought").
    CardsShown(Vec<ObjectType>),
    SetPaused(bool),
    SetLayers(Layers),
    /// A cheat word, completed in the park view (e.g. `WARBUCKS`).
    Cheat(String),
    /// Wall time that passed with a park open but no ticks (paused, window inactive, a
    /// message box, Rizzo on screen), coalesced to one command per stretch. Advances the
    /// session clock only.
    Elapsed {
        ms: u32,
    },
    /// A mouse press (or drag step) in the park view, with any tool or none: Rizzo's idle
    /// time restarts (`rizzo.md` §5.1).
    Touch,
    /// The screen the shell now shows (the PDA or the map window opened or closed).
    SetScreen(Screen),
    /// The park view's camera changed (scrolling, resizing).
    SetViewRect(ViewRect),
    /// The Disasters menu (or a cheat word's equivalent): start one now.
    StartDisaster(DisasterKind),
    /// The Disasters menu's No Disasters option (saved with the park).
    SetNoDisasters(bool),
    /// Options › Rizzo Off (session state).
    SetRizzo(bool),
    /// A peek finished playing: whether the player clicked it.
    RizzoPeekEnded {
        clicked: bool,
    },
    /// An appearance finished playing.
    RizzoDone,
    /// The player left an open email message by `action` (`events.md` §4.3).
    Mail {
        id: MailId,
        action: MailAction,
    },
    /// A correct identification on the Identa-Species page.
    Identify(ObjectType),
    /// Park Information › Change Park Location (`pda.md` §9): the climate region changes,
    /// nothing else.
    SetClimate(Climate),
    /// The Population Graphs' five species slots.
    SetGraphSlots(GraphSlots),
}

/// Why a command did nothing. The shell decides the feedback: the natural-species refusals
/// play sound 20065, the others are silent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Refusal {
    CantAfford,
    /// The tile doesn't accept the type: its level isn't allowed, or (for a plant or an
    /// animal) it is occupied land inside a structure's footprint.
    Terrain,
    /// The tile or footprint is taken (a plant on a plant or a ground covering, a structure
    /// on any object), or off the map.
    Occupied,
    /// Fire and the Garbage Dump can't be bulldozed.
    NotRemovable,
    /// The command doesn't apply now (no park, unknown type, not buyable…).
    NotAllowed,
}

/// How an object left the park. Match with a wildcard arm: wave 3 may add causes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Removal {
    Bulldozer,
    Net,
    /// The terrain under it changed to a level it can't stand on, or a structure was built
    /// over it.
    Terrain,
    /// Other simulation causes: leaving, vanishing (jumping fish), replaced (litter).
    Sim,
    /// Burnt, or caught on a burning tile (`hazards.md` §2).
    Fire,
    /// Eaten by an animal.
    Eaten,
    /// Died (health 0, old age) with nothing left behind.
    Died,
    /// Cleared by a disaster other than fire (the dump, the aliens).
    Disaster,
}

/// Something the shell may react to (sounds, redraws, messages). Wave 3 adds variants, so
/// match with a wildcard arm.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Event {
    MapGenerated,
    ParkStarted,
    Placed {
        id: ObjectId,
        object_type: ObjectType,
    },
    Removed {
        id: ObjectId,
        object_type: ObjectType,
        cause: Removal,
    },
    /// A tile's level changed (bulldozer, Water tool, the deep/land rule on a neighbour).
    TerrainChanged {
        tile: Tile,
        level: Level,
        cause: Removal,
    },
    Refused {
        object_type: Option<ObjectType>,
        reason: Refusal,
    },
    /// The third invalid-terrain attempt in a row on the same tile state: Rizzo's hint about
    /// the species last tried.
    TerrainHint {
        species: ObjectType,
    },
    /// The step changed (end of a week).
    DateChanged(Calendar),
    VegetationChanged(Vegetation),
    ColdLevelChanged(u8),
    MoneyChanged(Money),
    /// The year-end budget was applied; the new lines.
    YearEnd(Budget),
    /// A cheat word took effect; the shell shows its message.
    Cheat(String),
    Paused(bool),
    /// The simulation added an individual (birth, arrival, seed, fire, litter…).
    Spawned {
        id: ObjectId,
        object_type: ObjectType,
    },
    /// A plant died and stays as a dead plant.
    PlantDied {
        id: ObjectId,
        object_type: ObjectType,
    },
    /// A disaster started (sound 4000 for fire, 4001 for the dump; `hazards.md`).
    DisasterStarted(DisasterKind),
    /// A message arrived at the top of the mailbox.
    MailArrived(MailId),
    /// The ranger class went up.
    Promoted(RangerClass),
    /// A facility sound to play the next time a facility of this type is drawn in use
    /// (`visitors.md` §5, `events.md` §4.5): one pending slot, a later one replaces it.
    FacilitySound {
        sound: u32,
        facility: ObjectType,
    },
    /// Rizzo peeks (`rizzo.md` §2): the shell plays the peek video and the call, then sends
    /// `Command::RizzoPeekEnded`.
    RizzoPeek {
        /// 0 `WAVESI01` (left), 1 `WAVBOT1` (bottom), 2 `HEDAPS01` (left).
        video: u8,
        /// The call clip, 1000–1004.
        call: u32,
    },
    /// Rizzo appears: the shell plays it, then sends `Command::RizzoDone`.
    RizzoAppearance(Appearance),
    /// The microphone's report on an animal or plant: voice clips to queue, in order.
    MicReport(Vec<u32>),
    /// The microphone on a visitor: one remark clip.
    Remark(u32),
    /// The microphone on Kudzu (sound 4003).
    MicKudzu,
}

/// Which side Rizzo appears on (`rizzo.md` §2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AppearanceSide {
    Left,
    Bottom,
}

/// Everything the shell needs to play an appearance, with every random draw made up front
/// (`rizzo.md` §3, §6–8). The Rizzo subsystem builds it and may add fields.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Appearance {
    pub side: AppearanceSide,
    /// Greeting clip 1100 + *a*.
    pub greeting: u32,
    /// The lines, in order (voice clip IDs).
    pub lines: Vec<u32>,
    /// Farewell clip 2200 + *a*.
    pub farewell: u32,
    /// Exit sound 1800 + *e*.
    pub exit_sound: u32,
    /// The snack scene before the greeting (bottom side only, 1 in 30), then clip 2703.
    pub snack: Option<SnackScene>,
    /// Per line, the filler clip (6000–6013) spoken before it: always `None` for the first
    /// line, 1 in 3 for the others. As long as `lines`.
    pub fillers: Vec<Option<u32>>,
}

/// The rare snack scene of a bottom appearance (`rizzo.md` §6 step 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SnackScene {
    /// `PICTEE`: Rizzo sits and eats.
    Pictee,
    /// `CATFLY01`: Rizzo sits and catches a fly.
    CatchFly,
}

impl Appearance {
    /// An appearance with these clips, no snack and no fillers (for shells and tests outside
    /// the crate, which can't build a `#[non_exhaustive]` struct).
    pub fn new(
        side: AppearanceSide,
        greeting: u32,
        lines: Vec<u32>,
        farewell: u32,
        exit_sound: u32,
    ) -> Self {
        let fillers = vec![None; lines.len()];
        Self { side, greeting, lines, farewell, exit_sound, snack: None, fillers }
    }

    /// With a snack scene.
    #[must_use]
    pub fn with_snack(mut self, snack: Option<SnackScene>) -> Self {
        self.snack = snack;
        self
    }

    /// With these fillers (padded or cut to the number of lines).
    #[must_use]
    pub fn with_fillers(mut self, mut fillers: Vec<Option<u32>>) -> Self {
        fillers.resize(self.lines.len(), None);
        self.fillers = fillers;
        self
    }
}

/// Card frame colour from the climate suitability rating (`objects.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rating {
    /// Frame 3100.
    Good,
    /// Frame 3101.
    Fair,
    /// Frame 3102.
    Poor,
}

/// One card of the strip.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Card {
    pub object_type: ObjectType,
    pub category: Category,
    /// What a click costs now: 0 while the type has free units.
    pub price: Money,
    pub rating: Rating,
}
