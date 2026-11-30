//! [`Sim`]'s read accessors for the shell, the renderer, tools and tests.

use park_formats::object_table::Category;

use crate::command::{Card, GraphSlots, Rating};
use crate::evaluation::Evaluation;
use crate::history::{GRAPH_POINTS, GraphYears, Histories, History};
use crate::mailbox::Mailbox;
use crate::money::Money;
use crate::object::{ObjectId, ObjectType};
use crate::session::{DisasterKind, Session};
use crate::state::{self, Individual};
use crate::tables::Tables;
use crate::tallies::Tally;
use crate::tile::{Level, Tile};
use crate::view::ParkView;
use crate::{Sim, cards, food, paths};

impl Sim {
    pub fn tables(&self) -> &Tables {
        &self.tables
    }

    pub fn view(&self) -> &ParkView {
        &self.state.view
    }

    /// Mutable access to the park for tools and tests (synthetic parks, scenario setup).
    /// Edits bypass the rules: masks, joins and indexes are the caller's to keep consistent.
    pub fn view_mut(&mut self) -> &mut ParkView {
        &mut self.state.view
    }

    /// The seed given to [`Sim::new`].
    pub fn seed(&self) -> u32 {
        self.state.seed
    }

    /// The random generator's current state.
    pub fn rng_state(&self) -> u32 {
        self.state.rng.state()
    }

    /// Ticks into the current week, 0 … [`crate::TICKS_PER_WEEK`] − 1.
    pub fn tick_in_week(&self) -> u32 {
        self.state.tick_in_week
    }

    /// Whether a park is running (started or loaded). Before that only setup commands work.
    pub fn park_open(&self) -> bool {
        self.state.park_open
    }

    /// Health and age of a plant, an animal, Garbage or the Garbage Dump.
    pub fn individual(&self, id: ObjectId) -> Option<Individual> {
        self.state.individuals.get(&id).copied()
    }

    /// Types waiting to arrive, newest first: the queue is a stack, and the weekly arrival
    /// takes the first entry (`objects.md`, Attraction and arrivals).
    pub fn arrival_queue(&self) -> &[ObjectType] {
        &self.state.arrivals
    }

    /// Whether the MERRYMERRY cheat has been typed since this park was started or opened. It
    /// isn't saved, and `NewMap`, `NewPark` and opening a park clear it (`objects.md`,
    /// MERRYMERRY).
    pub fn merry_cheat(&self) -> bool {
        self.state.session.merry
    }

    /// Whether `object_type`'s card is available (card picture, ranger class, cheat).
    pub fn is_available(&self, object_type: ObjectType) -> bool {
        cards::available(&self.tables, &self.state, object_type)
    }

    /// The invalid-terrain attempts counted so far for Rizzo's hint (`objects.md`, Natural
    /// species step 4). It keeps counting past [`crate::HINT_AFTER`] until Rizzo acts on it.
    pub fn terrain_hint_count(&self) -> u32 {
        self.state.hint.count
    }

    /// The species last refused on terrain, which the hint names.
    pub fn terrain_hint_species(&self) -> Option<ObjectType> {
        self.state.hint.species
    }

    /// The list price of `object_type`, ignoring free units.
    pub fn price(&self, object_type: ObjectType) -> Money {
        cards::price(&self.tables, &self.state, object_type)
    }

    /// The climate suitability of `object_type` in this park's climate.
    pub fn rating(&self, object_type: ObjectType) -> Option<Rating> {
        Some(cards::rating(self.tables.record(object_type)?, self.state.view.climate))
    }

    /// The entrance tile of fixed object `id`, if its type has one on the map.
    pub fn entrance(&self, id: ObjectId) -> Option<Tile> {
        paths::entrance_of(&self.tables, self.state.view.object(id)?)
    }

    /// Occupied land: a land tile inside a structure's footprint (not a ground covering).
    pub fn is_occupied(&self, tile: Tile) -> bool {
        let tables = &self.tables;
        self.state.view.is_occupied(tile, |t| state::is_structure(tables, t))
    }

    /// Developed land: a land tile under a path or a structure's footprint.
    pub fn is_developed(&self, tile: Tile) -> bool {
        let view = &self.state.view;
        view.level(tile) == Level::Land
            && view.object_at(tile).and_then(|id| view.object(id)).is_some_and(|o| {
                let record = self.tables.record(o.object_type);
                record.is_some_and(|r| r.category == Category::PeopleStuff)
            })
    }

    /// The cards a category tool shows, in strip order.
    pub fn cards(&self, category: Category) -> Vec<Card> {
        cards::cards(&self.tables, &self.state, category)
    }

    // --- wave 3 ---

    /// The session state (clock, *I*, Rizzo, screen, evaluation).
    pub fn session(&self) -> &Session {
        &self.state.session
    }

    /// The evaluation clock, census, sources and Rizzo's scheduler.
    pub fn evaluation(&self) -> &Evaluation {
        &self.state.session.evaluation
    }

    /// The mailbox, newest first.
    pub fn mailbox(&self) -> &Mailbox {
        &self.state.mailbox
    }

    /// Whether a species has been identified on the Identa-Species page.
    pub fn is_identified(&self, object_type: ObjectType) -> bool {
        self.state.identified.contains(&object_type)
    }

    /// The identified species, in type order.
    pub fn identified(&self) -> impl Iterator<Item = ObjectType> + '_ {
        self.state.identified.iter().copied()
    }

    /// *I*, the session's identification count (`events.md` §2).
    pub fn identification_count(&self) -> u32 {
        self.state.session.identified_count
    }

    /// The Population Graphs' slots.
    pub fn graph_slots(&self) -> GraphSlots {
        self.state.graph_slots
    }

    /// Every type's population history and the sample counter.
    pub fn histories(&self) -> &Histories {
        &self.state.histories
    }

    /// One type's own history (no stage or form sums).
    pub fn history(&self, object_type: ObjectType) -> History {
        self.state.histories.get(object_type)
    }

    /// The 50 values the Population Graphs plot for a type (stage and form sums included).
    pub fn graph_values(&self, object_type: ObjectType, years: GraphYears) -> [u32; GRAPH_POINTS] {
        self.state.histories.graph_values(&self.tables, object_type, years)
    }

    /// The population the PDA shows for a type: its graph population with stage and form
    /// sums (`pda.md` § Game state).
    pub fn graph_population(&self, object_type: ObjectType) -> u32 {
        self.state.histories.graph_population(&self.tables, object_type)
    }

    /// The population lookup of overpopulation and attraction (`animals.md` §11).
    pub fn population_lookup(&self, object_type: ObjectType) -> u32 {
        self.state.histories.lookup(&self.tables, object_type)
    }

    /// The live number of individuals of a type now (dead plants excluded).
    pub fn population(&self, object_type: ObjectType) -> usize {
        self.state.view.live_count(object_type)
    }

    /// A type's cause tallies (read on the report type: mature tree, land form).
    pub fn tally(&self, object_type: ObjectType) -> Tally {
        self.state.tallies.get(object_type)
    }

    /// Every type with tallies, in type order.
    pub fn tallies(&self) -> impl Iterator<Item = (ObjectType, &Tally)> {
        self.state.tallies.iter()
    }

    /// The food mark of a tile (`plants.md` §10).
    pub fn food_marks(&self, tile: Tile) -> u32 {
        food::marks(&self.tables, &self.state.view, tile)
    }

    /// Whether a disaster of this kind is in progress (its types are in the park; the
    /// Disasters menu checks the item).
    pub fn disaster_in_progress(&self, kind: DisasterKind) -> bool {
        kind.types().iter().any(|&t| self.state.view.of_type(t).next().is_some())
    }

    /// Whether any fire burns (the shell's fire ambience).
    pub fn any_fire(&self) -> bool {
        self.disaster_in_progress(DisasterKind::Fire)
    }

    /// The last disaster noted for the mail (`hazards.md` §7).
    pub fn disaster_note(&self) -> Option<DisasterKind> {
        self.state.session.disaster_note
    }

    /// The No Disasters option.
    pub fn no_disasters(&self) -> bool {
        self.state.no_disasters
    }
}
