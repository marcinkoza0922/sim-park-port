//! What the shell sends the sim ([`Command`]) and what comes back ([`Event`]).

use park_formats::object_table::Category;

use crate::clock::{Calendar, Climate, Vegetation};
use crate::money::{Budget, Difficulty, Money};
use crate::object::{ObjectId, ObjectType};
use crate::tile::{Level, Tile};
use crate::view::Layers;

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

/// How an object left the park.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Removal {
    Bulldozer,
    Net,
    /// The terrain under it changed to a level it can't stand on, or a structure was built
    /// over it.
    Terrain,
    /// Death, leaving, and other simulation causes (wave 3).
    Sim,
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
