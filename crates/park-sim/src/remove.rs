//! The bulldozer and the Net (`objects.md`, Removing objects), and the cheat words.

use park_formats::object_table::{ObjectRecord, SpecialKind};

use crate::command::{Event, Refusal, Removal};
use crate::money::CHEAT_MONEY;
use crate::object::ObjectId;
use crate::state::World;
use crate::tile::{Level, Tile};

impl World<'_> {
    /// `Command::Bulldoze`: the picked plant or structure, else the fixed object on the tile,
    /// else dry the tile one level. Fire and the Garbage Dump can't be removed, and the
    /// bulldozer then does nothing at all.
    pub fn bulldoze(&mut self, tile: Tile, target: Option<ObjectId>) {
        if !self.state.park_open {
            return self.emit(Event::Refused { object_type: None, reason: Refusal::NotAllowed });
        }
        let view = &self.state.view;
        let id = target.filter(|&id| view.object(id).is_some()).or_else(|| view.object_at(tile));
        if let Some(id) = id {
            let Some(object_type) = view.object(id).map(|o| o.object_type) else { return };
            let kind = self.record(object_type).map(ObjectRecord::special_kind);
            if matches!(kind, Some(SpecialKind::Fire | SpecialKind::GarbageDump)) {
                return self.emit(Event::Refused {
                    object_type: Some(object_type),
                    reason: Refusal::NotRemovable,
                });
            }
            return self.remove_object(id, Removal::Bulldozer);
        }
        match view.level(tile) {
            Level::Deep => self.change_level(tile, Level::Shallow, Removal::Bulldozer),
            Level::Shallow => self.change_level(tile, Level::Land, Removal::Bulldozer),
            Level::Land => {}
        }
    }

    /// `Command::Net`: removes the picked animal. Visitors, plants and structures are left
    /// alone.
    pub fn net(&mut self, target: ObjectId) {
        let is_animal = self.state.view.creature(target).is_some_and(|c| {
            !c.is_visitor() && self.record(c.object_type).is_some_and(|r| r.category.is_animal())
        });
        if self.state.park_open && is_animal {
            self.remove_creature(target, Removal::Net);
        }
    }

    /// The core's cheat words: WARBUCKS sets the money to $100,000, MERRYMERRY makes the
    /// Merry-Go-Round available at $200, BEAUREGARD toggles the one-colour visitors. `word`
    /// is upper case. Returns false for other words (the subsystems' or none).
    pub fn cheat(&mut self, word: &str) -> bool {
        let word = word.to_owned();
        match word.as_str() {
            "WARBUCKS" => {
                self.emit(Event::Cheat(word));
                self.set_money(CHEAT_MONEY);
            }
            "MERRYMERRY" => {
                self.state.session.merry = true;
                self.emit(Event::Cheat(word));
            }
            "BEAUREGARD" => {
                self.state.view.beauregard = !self.state.view.beauregard;
                self.emit(Event::Cheat(word));
            }
            _ => return false,
        }
        true
    }
}
