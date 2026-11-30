//! Buying from the card strip and the Water tool (`objects.md`, Placing objects;
//! `clock-and-money.md`, Spending).

use park_formats::object_table::{Category, ObjectRecord, SpecialKind, Structure};

use crate::cards::{available, price, use_free_unit};
use crate::command::{Event, Refusal, Removal};
use crate::money::Money;
use crate::motion::Motion;
use crate::object::{Creature, ObjectId, ObjectType, PROGRESS_CENTRE, PlacedObject};
use crate::state::{HintCounter, World, resolve};
use crate::tile::{Dir, Level, Tile};

/// The invalid-terrain hint is first raised on this many consecutive attempts, then again on
/// every further one until Rizzo acts on it ([`World::clear_terrain_hint`]).
pub const HINT_AFTER: u32 = 3;

impl World<'_> {
    fn refuse(&mut self, object_type: ObjectType, reason: Refusal) {
        self.emit(Event::Refused { object_type: Some(object_type), reason });
    }

    /// `Command::Place`: a card-strip click (or the Water tool) on `tile`.
    pub fn place(&mut self, object_type: ObjectType, tile: Tile) {
        let record = self.record(object_type);
        let Some(record) = record
            .filter(|_| self.state.park_open && available(self.tables, self.state, object_type))
        else {
            return self.refuse(object_type, Refusal::NotAllowed);
        };
        if record.category == Category::PeopleStuff {
            self.place_structure(record, tile);
        } else {
            self.place_natural(record, tile);
        }
    }

    /// Takes the money for a successful purchase and books it on the category's line.
    fn charge(&mut self, category: Category, amount: Money) {
        if amount.0 == 0 {
            return;
        }
        let budget = &mut self.state.view.budget;
        let line = match category {
            Category::Tree | Category::Shrub | Category::GrassOrFlower => &mut budget.plants,
            Category::PeopleStuff => &mut budget.people_stuff,
            Category::Mammal | Category::Bird | Category::ReptileOrAmphibian => &mut budget.animals,
        };
        *line = line.saturating_add(amount);
        let money = self.state.view.money.saturating_sub(amount);
        self.set_money(money);
    }

    /// The price of one click: 0 (using a free unit) while the type has free units. Free
    /// units are used before validity, so an invalid click wastes one.
    fn click_price(&mut self, object_type: ObjectType) -> Money {
        if use_free_unit(self.state, object_type) {
            Money(0)
        } else {
            price(self.tables, self.state, object_type)
        }
    }

    fn place_natural(&mut self, card: &ObjectRecord, tile: Tile) {
        let c = ObjectType(card.id);
        let cost = self.click_price(c);
        if cost > self.state.view.money {
            return self.refuse(c, Refusal::CantAfford);
        }
        // What gets placed: the offspring type (a tree card plants its sapling), or for the
        // four species with a water form, whichever form the terrain takes.
        let offspring = card.body.natural().and_then(|n| resolve(self.tables, n.offspring));
        let water_form = offspring.filter(|&o| {
            o != c && self.record(o).is_some_and(|r| r.special_kind() == SpecialKind::WaterForm)
        });
        // The tile must accept the type: its level allowed and not occupied land (inside a
        // structure's footprint). Occupied land is a terrain refusal, with sound and hint
        // count, for plants and animals alike.
        let placed = match water_form {
            Some(w) if self.accepts(tile, w) => w,
            Some(_) if self.accepts(tile, c) => c,
            None if self.accepts(tile, c) => offspring.unwrap_or(c),
            _ => return self.invalid_terrain(c, tile),
        };
        let Some(record) = self.record(placed) else {
            return self.refuse(c, Refusal::NotAllowed);
        };
        // A plant on an accepting tile that holds a fixed object (a plant or a ground
        // covering) fails silently and leaves the hint count alone.
        if record.category.is_plant() && self.state.view.object_at(tile).is_some() {
            return self.refuse(c, Refusal::Occupied);
        }
        let id = if record.category.is_plant() {
            let object = PlacedObject {
                object_type: placed,
                anchor: tile,
                footprint: 1,
                dead: false,
                joins: 0,
                in_use: None,
            };
            match self.state.view.insert_object(object) {
                Ok(id) => id,
                Err(_) => return self.refuse(c, Refusal::Occupied),
            }
        } else {
            let motion = self.start_motion(record);
            self.state.view.insert_creature(Creature {
                object_type: placed,
                tile,
                progress: PROGRESS_CENTRE,
                motion,
                colours: None,
            })
        };
        self.add_individual(id, placed);
        // Only a successful natural-species placement resets the hint count.
        self.state.hint = HintCounter::default();
        self.placed(id, placed, card.category, cost);
    }

    /// A new animal's motion (`animals.md` §8): walking from its tile's centre in a random
    /// direction. Birds without an `Away` list start down the screen (SE or SW), birds with one
    /// and the jumping fish up it (NE or NW), and every other animal in any of the four
    /// directions. One draw.
    pub fn start_motion(&mut self, record: &ObjectRecord) -> Motion {
        let has_away = self
            .tables
            .anim(ObjectType(record.id))
            .and_then(|d| d.away.as_ref())
            .is_some_and(|f| !f.is_empty());
        let choices: &[Dir] = if record.special_kind() == SpecialKind::JumpingFish
            || (record.category == Category::Bird && has_away)
        {
            &[Dir::Ne, Dir::Nw]
        } else if record.category == Category::Bird {
            &[Dir::Se, Dir::Sw]
        } else {
            &Dir::ALL
        };
        let n = u32::try_from(choices.len()).unwrap_or(1);
        let i = usize::try_from(self.state.rng.below(n)).unwrap_or(0);
        Motion::Walking(choices.get(i).copied().unwrap_or(Dir::Se))
    }

    /// The common end of every successful placement.
    fn placed(&mut self, id: ObjectId, placed: ObjectType, category: Category, cost: Money) {
        self.emit(Event::Placed { id, object_type: placed });
        self.charge(category, cost);
        self.on_added(placed);
    }

    /// Refuses on terrain and counts toward Rizzo's hint (`objects.md`, Natural species step
    /// 4): on land, consecutive attempts on the same complete tile state count up, and the
    /// third and every later one raise the hint. Attempts on water neither count nor change
    /// the remembered state.
    fn invalid_terrain(&mut self, c: ObjectType, tile: Tile) {
        self.refuse(c, Refusal::Terrain);
        if self.state.view.level(tile) != Level::Land {
            return;
        }
        let state = self.tile_state(tile);
        let hint = &mut self.state.hint;
        if hint.last == Some(state) {
            hint.count = hint.count.saturating_add(1);
        } else {
            *hint = HintCounter { last: Some(state), count: 1, species: None };
        }
        hint.species = Some(c);
        if hint.count >= HINT_AFTER {
            self.emit(Event::TerrainHint { species: c });
        }
    }

    /// Rizzo has acted on the terrain hint: the count goes back to 0 (`rizzo.md`, terrain
    /// hint). The remembered tile state and species are kept, so the next matching attempt
    /// counts 1.
    pub fn clear_terrain_hint(&mut self) {
        self.state.hint.count = 0;
    }

    fn place_structure(&mut self, card: &ObjectRecord, tile: Tile) {
        let c = ObjectType(card.id);
        let cost = self.click_price(c);
        if cost > self.state.view.money {
            return self.refuse(c, Refusal::CantAfford);
        }
        if card.special_kind() == SpecialKind::Water {
            return self.water_tool(c, tile, cost);
        }
        let side = card.body.structure().map_or(1, Structure::side);
        let n = i32::from(side);
        let mut tiles = Vec::new();
        for dy in 0..n {
            for dx in 0..n {
                let Some(t) = tile.offset(-dx, -dy) else {
                    return self.refuse(c, Refusal::Occupied);
                };
                tiles.push(t);
            }
        }
        if tiles.iter().any(|&t| self.state.view.object_at(t).is_some()) {
            return self.refuse(c, Refusal::Occupied);
        }
        if tiles.iter().any(|&t| !self.terrain_allows(t, c)) {
            return self.refuse(c, Refusal::Terrain);
        }
        // The anchor is the footprint's west corner (smallest x, largest y).
        let Some(anchor) = tile.offset(1 - n, 0) else {
            return self.refuse(c, Refusal::Occupied);
        };
        let object = PlacedObject {
            object_type: c,
            anchor,
            footprint: side,
            dead: false,
            joins: 0,
            in_use: None,
        };
        let Ok(id) = self.state.view.insert_object(object) else {
            return self.refuse(c, Refusal::Occupied);
        };
        if !c.is_ground_covering() {
            // A structure clears the animals and visitors off its land tiles. Ground
            // coverings (Dirt Path, Packed Earth, Garbage) don't: creatures walk on them.
            for &t in &tiles {
                if self.state.view.level(t) != Level::Land {
                    continue;
                }
                for creature in self.state.view.creatures_on(t).to_vec() {
                    self.remove_creature(creature, Removal::Terrain);
                }
            }
        }
        let mut touched = tiles.clone();
        touched.extend(self.entrance(id));
        self.refresh_joins_around(&touched);
        self.placed(id, c, Category::PeopleStuff, cost);
    }

    /// The Water tool: land becomes shallow, shallow becomes deep; deep water is left alone
    /// (and nothing is charged).
    fn water_tool(&mut self, c: ObjectType, tile: Tile, cost: Money) {
        let next = match self.state.view.level(tile) {
            Level::Land => Level::Shallow,
            Level::Shallow => Level::Deep,
            Level::Deep => return self.refuse(c, Refusal::Terrain),
        };
        self.change_level(tile, next, Removal::Terrain);
        self.charge(Category::PeopleStuff, cost);
    }
}
