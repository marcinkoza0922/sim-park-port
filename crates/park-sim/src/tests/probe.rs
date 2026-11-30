//! A probe subsystem that logs every hook it gets, keeps a park counter and a session counter
//! (to check what survives a new park, Park > Open and a restart), and can be told to act
//! inside hooks.

use std::sync::{Arc, Mutex};

use super::support::tables;
use crate::evaluation::{Evaluation, RizzoTry, Stage};
use crate::save::{Reader, Writer};
use crate::spawn::OnAdded;
use crate::state::World;
use crate::subsystem::Subsystem;
use crate::weekly::Phase;
use crate::{Command, LoadError, ObjectType, Sim, Tile};

/// What the probe does besides logging.
#[derive(Debug, Clone, Default)]
pub struct Script {
    /// When ticking the first type, spawn the second as a fixed object on the tile (once).
    pub spawn_on_tick: Option<(ObjectType, ObjectType, Tile)>,
    /// On the first pass A call: remove every individual of the first type, spawn the second
    /// on the tile (once).
    pub swap_in_pass_a: Option<(ObjectType, ObjectType, Tile)>,
    /// At `Schedule`, start a Rizzo try (as if an appearance started).
    pub start_try: bool,
    /// Handle `Command::Mail` (suppressing the core's bookkeeping).
    pub take_mail: bool,
    /// The cheat word the probe owns; typing it requests a re-rating.
    pub cheat: Option<String>,
    /// Take every arrival.
    pub take_arrivals: bool,
}

pub type Log = Arc<Mutex<Vec<String>>>;

#[derive(Debug, Clone, Default)]
pub struct Probe {
    pub log: Log,
    pub script: Arc<Mutex<Script>>,
    /// Park state: ticks seen in this park.
    pub park_ticks: u32,
    /// Session state: ticks seen in this session.
    pub session_ticks: u32,
}

impl Probe {
    fn note(&self, s: impl Into<String>) {
        self.log.lock().unwrap().push(s.into());
    }
}

fn read_u32(input: &mut Reader<'_>) -> Result<u32, LoadError> {
    input.u32()
}

impl Subsystem for Probe {
    fn name(&self) -> &'static str {
        "probe"
    }

    fn species(&mut self, world: &mut World<'_>, phase: Phase, species: ObjectType) {
        if phase == Phase::Final {
            return;
        }
        self.note(format!("{phase:?} {}", species.0));
        if phase == Phase::A {
            let swap = self.script.lock().unwrap().swap_in_pass_a.take();
            if let Some((gone, new, tile)) = swap {
                let ids: Vec<_> = world.state.view.of_type(gone).collect();
                for &id in &ids {
                    world.kill(id, crate::Removal::Died);
                }
                world.spawn_fixed(new, tile, OnAdded::Skip);
            }
        }
    }

    fn park_wide(&mut self, _: &mut World<'_>, phase: Phase) {
        self.note(format!("{phase:?}"));
    }

    fn place_arrival(&mut self, _: &mut World<'_>, object_type: ObjectType) -> bool {
        self.note(format!("arrival {}", object_type.0));
        self.script.lock().unwrap().take_arrivals
    }

    fn tick_species(&mut self, world: &mut World<'_>, species: ObjectType) {
        self.note(format!("tick {}", species.0));
        let mut script = self.script.lock().unwrap();
        if let Some((when, what, tile)) = script.spawn_on_tick
            && when == species
        {
            script.spawn_on_tick = None;
            world.spawn_fixed(what, tile, OnAdded::Skip);
        }
    }

    fn tick_visitors(&mut self, _: &mut World<'_>) {
        self.note("visitors");
        self.park_ticks += 1;
        self.session_ticks += 1;
    }

    fn disaster_roll(&mut self, _: &mut World<'_>) {
        self.note("roll");
    }

    fn evaluate(&mut self, _: &mut World<'_>, stage: Stage, eval: &mut Evaluation) {
        self.note(format!("{stage:?}"));
        if stage == Stage::Schedule && self.script.lock().unwrap().start_try {
            eval.rizzo.try_state = RizzoTry::Peeking;
        }
    }

    fn command(&mut self, _: &mut World<'_>, command: &Command) -> bool {
        self.note(format!("command {command:?}"));
        matches!(command, Command::Mail { .. }) && self.script.lock().unwrap().take_mail
    }

    fn cheat(&mut self, world: &mut World<'_>, word: &str) -> bool {
        self.note(format!("cheat {word}"));
        let mine = self.script.lock().unwrap().cheat.as_deref() == Some(word);
        if mine {
            world.state.session.evaluation.rerate_requested = true;
        }
        mine
    }

    fn new_park(&mut self, _: &mut World<'_>) {
        self.note("new park");
    }

    fn save(&self, out: &mut Writer) {
        out.u32(self.park_ticks);
    }

    fn load(&mut self, input: &mut Reader<'_>) -> Result<(), LoadError> {
        self.park_ticks = read_u32(input)?;
        Ok(())
    }

    fn save_session(&self, out: &mut Writer) {
        out.u32(self.session_ticks);
    }

    fn load_session(&mut self, input: &mut Reader<'_>) -> Result<(), LoadError> {
        self.session_ticks = read_u32(input)?;
        Ok(())
    }

    fn clone_box(&self) -> Box<dyn Subsystem> {
        Box::new(self.clone())
    }
}

/// A sim whose registry is a fresh probe sharing `probe`'s log and script, with an open
/// Easy park.
pub fn probed(probe: &Probe, seed: u32) -> Sim {
    let template = Probe { park_ticks: 0, session_ticks: 0, ..probe.clone() };
    let mut sim = Sim::with_subsystems(tables(), seed, move || {
        let probe: Box<dyn Subsystem> = Box::new(template.clone());
        vec![probe]
    });
    sim.apply(Command::NewPark {
        name: "Probe".into(),
        difficulty: crate::Difficulty::Easy,
        climate: crate::Climate::ContinentalWarm,
    });
    probe.log.lock().unwrap().clear();
    sim
}

/// The probe's (park, session) tick counters inside a sim, read through its save hooks.
pub fn counters(sim: &Sim) -> (u32, u32) {
    let probe = sim.subsystems.first().unwrap();
    let read = |write: &dyn Fn(&mut Writer)| {
        let mut w = Writer::new();
        write(&mut w);
        Reader::new(&w.into_bytes()).u32().unwrap()
    };
    (read(&|w| probe.save(w)), read(&|w| probe.save_session(w)))
}

/// Takes the log.
pub fn take(log: &Log) -> Vec<String> {
    std::mem::take(&mut *log.lock().unwrap())
}
