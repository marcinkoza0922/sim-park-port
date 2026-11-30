//! The game data the sim needs, separated from the archives so tests can build it by hand.

use std::collections::BTreeMap;

use park_assets::GameData;
use park_formats::anim_def::AnimDef;
use park_formats::object_table::{ObjectRecord, ObjectTable, resource};

use crate::object::ObjectType;

/// Which optional images a type has. The game checks these once at load; they decide whether
/// a type is buyable (card), seasonal, and whether a dead plant stays on the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[expect(clippy::struct_excessive_bools, reason = "four independent existence flags")]
pub struct Art {
    /// 8000 + *N*: the type has a card, so it's buyable.
    pub card: bool,
    /// 6000 + *N*.
    pub autumn: bool,
    /// 7000 + *N*.
    pub winter: bool,
    /// 4000 + *N*.
    pub dead: bool,
}

/// Object table, art flags and animation definitions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tables {
    pub objects: ObjectTable,
    pub art: BTreeMap<ObjectType, Art>,
    /// By object type (0 = visitor).
    pub anims: BTreeMap<ObjectType, AnimDef>,
}

impl Tables {
    pub fn new(
        objects: ObjectTable,
        art: BTreeMap<ObjectType, Art>,
        anims: BTreeMap<ObjectType, AnimDef>,
    ) -> Self {
        Self { objects, art, anims }
    }

    pub fn from_game_data(data: &GameData) -> Self {
        let objects = data.objects().clone();
        let mut art = BTreeMap::new();
        let mut anims = BTreeMap::new();
        if let Some(def) = data.anim_def_for(0) {
            anims.insert(ObjectType::VISITOR, def.clone());
        }
        for record in objects.records() {
            let n = record.id;
            art.insert(
                ObjectType(n),
                Art {
                    card: data.has_sprite(resource::card_sprite(n)),
                    autumn: data.has_sprite(resource::autumn_sprite(n)),
                    winter: data.has_sprite(resource::winter_sprite(n)),
                    dead: data.has_sprite(resource::dead_sprite(n)),
                },
            );
            if let Some(def) = data.anim_def_for(n) {
                anims.insert(ObjectType(n), def.clone());
            }
        }
        Self { objects, art, anims }
    }

    pub fn record(&self, object_type: ObjectType) -> Option<&ObjectRecord> {
        self.objects.get(object_type.0)
    }

    pub fn art(&self, object_type: ObjectType) -> Art {
        self.art.get(&object_type).copied().unwrap_or_default()
    }

    pub fn anim(&self, object_type: ObjectType) -> Option<&AnimDef> {
        self.anims.get(&object_type)
    }
}
