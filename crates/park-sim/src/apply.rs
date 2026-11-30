//! [`Sim::apply`]: command dispatch, and the park lifecycle (new map, new park).

use crate::clock::Climate;
use crate::command::{Command, Event};
use crate::evaluation::{self, RizzoTry};
use crate::mapgen;
use crate::money::{Budget, Difficulty};
use crate::state::{State, World};
use crate::tile::Tile;
use crate::view::ParkView;
use crate::{Sim, cards, weekly};

impl Sim {
    /// Applies one command and returns what happened.
    pub fn apply(&mut self, command: Command) -> Vec<Event> {
        match &command {
            Command::NewMap | Command::NewPark { .. } => self.renew_subsystems(),
            _ => {}
        }
        let mut world = World::new(&self.tables, &mut self.state);
        let subsystems = &mut self.subsystems;
        let open = world.state.park_open;
        match command {
            Command::NewMap => {
                let terrain = mapgen::generate(&mut world.state.rng);
                let mut view = ParkView::new();
                for (t, terrain) in Tile::all().zip(terrain) {
                    view.set_terrain(t, terrain);
                }
                reset_park(world.state, view);
                world.state.park_open = false;
                world.emit(Event::MapGenerated);
            }
            Command::NewPark { name, difficulty, climate } => {
                new_park(world.state, name, difficulty, climate);
                world.emit(Event::ParkStarted);
                for s in subsystems.iter_mut() {
                    s.new_park(&mut world);
                }
                // The first week starts with the park: its climate update runs now.
                weekly::climate_update(&mut world);
            }
            Command::Place { object_type, tile } => world.place(object_type, tile),
            Command::Bulldoze { tile, target } => world.bulldoze(tile, target),
            Command::Net { target } => world.net(target),
            Command::CardsShown(types) => {
                for t in types {
                    cards::use_free_unit(world.state, t);
                }
            }
            Command::SetPaused(paused) => {
                world.state.view.paused = paused;
                world.emit(Event::Paused(paused));
            }
            Command::SetLayers(layers) => world.state.view.layers = layers,
            Command::Cheat(word) => {
                let word = word.to_ascii_uppercase();
                if open && !world.cheat(&word) {
                    for s in subsystems.iter_mut() {
                        if s.cheat(&mut world, &word) {
                            break;
                        }
                    }
                }
            }
            Command::Elapsed { ms } => {
                let session = &mut world.state.session;
                session.ms = session.ms.saturating_add(u64::from(ms));
            }
            Command::Touch => world.state.session.idle_since_ms = world.state.session.ms,
            Command::SetScreen(screen) => world.state.session.screen = screen,
            Command::SetViewRect(rect) => world.state.session.view_rect = Some(rect),
            Command::SetNoDisasters(on) => world.state.no_disasters = on,
            Command::SetRizzo(on) => {
                world.state.session.rizzo_on = on;
                if !on {
                    world.state.session.evaluation.rizzo.try_state = RizzoTry::Idle;
                }
            }
            Command::Identify(t) => {
                if open && world.record(t).is_some() {
                    world.state.identified.insert(t);
                    let session = &mut world.state.session;
                    session.identified_count = session.identified_count.saturating_add(1);
                }
            }
            Command::SetClimate(climate) => {
                if open {
                    world.state.view.climate = climate;
                }
            }
            Command::SetGraphSlots(slots) => world.state.graph_slots = slots,
            Command::Mail { id, action } => {
                let handled =
                    open && subsystems.iter_mut().any(|s| s.command(&mut world, &command));
                if open && !handled {
                    world.state.mailbox.apply(id, action);
                }
            }
            Command::Microphone { .. } | Command::StartDisaster(_) => {
                if open {
                    subsystems.iter_mut().any(|s| s.command(&mut world, &command));
                }
            }
            Command::RizzoPeekEnded { .. } | Command::RizzoDone => {
                subsystems.iter_mut().any(|s| s.command(&mut world, &command));
            }
        }
        evaluation::rerate_if_requested(&mut world, subsystems);
        world.events
    }
}

/// Replaces the park with `view`, clearing everything that belongs to a park. The session
/// carries over (free units included: `objects.md`, neither Park > New nor Open resets
/// them), except that the MERRYMERRY cheat is lost (the ranger-class unlocks are reapplied
/// at every park start) and park age, idle time and the census restart.
fn reset_park(state: &mut State, mut view: ParkView) {
    view.free_units = std::mem::take(&mut state.view.free_units);
    let session = std::mem::take(&mut state.session);
    let (seed, rng) = (state.seed, state.rng);
    *state = State::new(seed);
    state.rng = rng;
    state.view = view;
    state.session = session;
    state.session.park_changed();
}

/// Starts a park on the current terrain: R1's starting money and budget, the start step, and
/// R2's start origin. The caller then runs the first week's climate update.
fn new_park(state: &mut State, name: String, difficulty: Difficulty, climate: Climate) {
    let mut view = ParkView::new();
    for t in Tile::all() {
        view.set_terrain(t, state.view.terrain(t));
    }
    view.name = name;
    view.difficulty = difficulty;
    view.climate = climate;
    view.money = difficulty.starting_money();
    view.budget = Budget::new_game(difficulty);
    view.start_origin = mapgen::start_origin(&mut state.rng, |t| view.level(t));
    reset_park(state, view);
    state.park_open = true;
}
