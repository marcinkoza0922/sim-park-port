//! Per-type drawing data, resolved once from the game data: category, special kind, the
//! sprite for each look with R2's fallbacks (`park-rendering.md` §4), and the expanded
//! animation definition.

use park_assets::GameData;
use park_formats::object_table::{Category, ObjectRecord, SpecialKind};
use park_sim::{Look, ObjectType};

use crate::anim::Anim;
use crate::ids;

/// How one object type is drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeArt {
    /// The object table's category byte; 0 for the visitor and unknown types.
    pub category_byte: u8,
    pub kind: SpecialKind,
    /// The still sprite per look: green, autumn, winter, dead (fallbacks resolved).
    pub looks: [u32; 4],
    pub anim: Option<Anim>,
}

impl TypeArt {
    fn new(data: &GameData, n: u16) -> Self {
        let n32 = u32::from(n);
        let has = |id: u32| data.has_sprite(id).then_some(id);
        let green = ids::STILL_BASE + n32;
        let autumn = has(ids::AUTUMN_BASE + n32).unwrap_or(green);
        let winter = has(ids::WINTER_BASE + n32).unwrap_or(autumn);
        let dead =
            has(ids::DEAD_BASE + n32).or_else(|| has(ids::WINTER_BASE + n32)).unwrap_or(green);
        let record = data.objects().get(n);
        Self {
            category_byte: record.map_or(0, |r| r.common.category_byte),
            kind: record.map_or(SpecialKind::Ordinary, ObjectRecord::special_kind),
            looks: [green, autumn, winter, dead],
            anim: data.anim_def_for(n).map(Anim::new),
        }
    }

    pub fn still(&self, look: Look) -> u32 {
        let i = match look {
            Look::Green => 0,
            Look::Autumn => 1,
            Look::Winter => 2,
            Look::Dead => 3,
        };
        self.looks.get(i).copied().unwrap_or(self.looks[0])
    }

    /// The category, from the category byte.
    pub fn category(&self) -> Option<Category> {
        Category::from_byte(self.category_byte)
    }

    pub fn is_plant(&self) -> bool {
        self.category().is_some_and(Category::is_plant)
    }

    pub fn is_fire(&self) -> bool {
        self.kind == SpecialKind::Fire
    }

    pub fn is_path(&self) -> bool {
        self.kind == SpecialKind::DirtPath
    }

    /// Drawn in strips (`park-rendering.md` §8) unless `Simple 1`.
    pub fn simple(&self) -> bool {
        self.anim.as_ref().is_some_and(|a| a.simple)
    }
}

/// [`TypeArt`] for type 0 (the visitor) and every type in the object table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtTable {
    types: Vec<TypeArt>,
    /// For types outside the table.
    unknown: TypeArt,
}

impl ArtTable {
    pub fn new(data: &GameData) -> Self {
        let last = u16::try_from(data.objects().len()).unwrap_or(u16::MAX);
        let types = (0..=last).map(|n| TypeArt::new(data, n)).collect();
        let unknown = TypeArt {
            category_byte: 0,
            kind: SpecialKind::Ordinary,
            looks: [u32::MAX; 4],
            anim: None,
        };
        Self { types, unknown }
    }

    pub fn get(&self, object_type: ObjectType) -> &TypeArt {
        self.types.get(usize::from(object_type.0)).unwrap_or(&self.unknown)
    }
}
