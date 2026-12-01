//! Runs a parsed script against a [`Sim`], writing dumps and recording a command log.

use std::fmt;

use park_sim::{Command, Event, Layers, ObjectId, ObjectType, Sim, TICKS_PER_WEEK, Tables, Tile};

use crate::dump;
use crate::script::{
    Field, IdRef, NetTarget, Op, Statement, TypeRef, climate_name, difficulty_name, wave3_command,
    wave3_command_line,
};

/// What the run writes as it goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DumpMode {
    /// Only `dump` statements and the final hash.
    #[default]
    None,
    /// Every command's and tick's events.
    Events,
    /// A summary line at each date change, with the events.
    Week,
    /// A summary line every tick, with the events.
    Tick,
    /// A population line ([`dump::species`]) at each date change, nothing else.
    Species,
}

#[derive(Debug, Clone, Default)]
pub struct Options {
    /// Overrides the script's `seed`.
    pub seed: Option<u32>,
    pub dump: DumpMode,
    /// Periodic dumps (week or tick mode) write the full state instead of a summary line.
    pub full: bool,
    /// Full dumps include the terrain map.
    pub terrain: bool,
}

/// The result of a run.
#[derive(Debug)]
pub struct Outcome {
    /// Everything the dump mode asked for.
    pub output: String,
    /// The command log: a script that replays this run exactly and checks its final hash.
    pub log: String,
    pub hash: u64,
    pub ticks: u64,
    pub sim: Option<Sim>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunError {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for RunError {}

/// The canonical script form of a command, as the log records it.
pub fn command_line(command: &Command) -> String {
    if let Some(line) = wave3_command_line(command) {
        return line;
    }
    let id = |id: Option<ObjectId>| id.map_or_else(String::new, |i| format!(" {}", i.0));
    match command {
        Command::NewMap => "newmap".into(),
        Command::NewPark { name, difficulty, climate } => format!(
            "newpark \"{name}\" {} {}",
            difficulty_name(*difficulty),
            climate_name(*climate)
        ),
        Command::Place { object_type, tile } => {
            format!("place {} {} {}", object_type.0, tile.x(), tile.y())
        }
        Command::Bulldoze { tile, target } => {
            format!("bulldoze {} {}{}", tile.x(), tile.y(), id(*target))
        }
        Command::Net { target } => format!("net {}", target.0),
        Command::Microphone { tile, target } => {
            format!("mic {} {}{}", tile.x(), tile.y(), id(*target))
        }
        Command::CardsShown(types) => {
            let list: Vec<String> = types.iter().map(|t| t.0.to_string()).collect();
            format!("cards-shown {}", list.join(" "))
        }
        Command::SetPaused(p) => format!("pause {}", if *p { "on" } else { "off" }),
        Command::SetLayers(l) => format!("layers {:#04x}", l.0),
        Command::Cheat(word) => format!("cheat {word}"),
        // The wave 3 commands were written above; a command added later shows up here.
        other => format!("# unrecorded {other:?}"),
    }
}

struct Runner<'a> {
    tables: Tables,
    options: &'a Options,
    seed: u32,
    sim: Option<Sim>,
    ticks: u64,
    output: String,
    log: Vec<String>,
    /// Ticks run since the last logged command.
    pending: u64,
    last_placed: Option<ObjectId>,
}

impl Runner<'_> {
    fn sim(&mut self) -> &mut Sim {
        let (tables, seed) = (&self.tables, self.seed);
        self.sim.get_or_insert_with(|| Sim::new(tables.clone(), seed))
    }

    fn write(&mut self, s: &str) {
        self.output.push_str(s);
        self.output.push('\n');
    }

    fn events(&mut self, events: &[Event]) {
        for e in events {
            if let Event::Placed { id, .. } = e {
                self.last_placed = Some(*id);
            }
        }
        if matches!(self.options.dump, DumpMode::None | DumpMode::Species) {
            return;
        }
        let sim = self.sim.as_ref();
        let lines: Vec<String> =
            sim.map_or_else(Vec::new, |s| events.iter().map(|e| dump::event(s, e)).collect());
        for l in lines {
            self.write(&l);
        }
    }

    fn periodic(&mut self) {
        let Some(sim) = self.sim.as_ref() else { return };
        let text = if self.options.full {
            dump::full(sim, self.ticks, self.options.terrain)
        } else {
            dump::summary(sim, self.ticks)
        };
        self.write(text.trim_end());
    }

    fn tick(&mut self) {
        let events = self.sim().tick();
        self.ticks += 1;
        self.pending += 1;
        let date_changed = events.iter().any(|e| matches!(e, Event::DateChanged(_)));
        match self.options.dump {
            DumpMode::Tick => self.periodic(),
            DumpMode::Week if date_changed => self.periodic(),
            DumpMode::Species if date_changed => {
                let line = self.sim.as_ref().map_or_else(String::new, dump::species);
                self.write(&line);
            }
            DumpMode::Events if !events.is_empty() => {
                let line = format!("tick {}", self.ticks);
                self.write(&line);
            }
            _ => {}
        }
        self.events(&events);
    }

    fn apply(&mut self, command: Command) {
        if self.pending > 0 {
            self.log.push(format!("tick {}", self.pending));
            self.pending = 0;
        }
        let line = command_line(&command);
        self.log.push(line.clone());
        if !matches!(self.options.dump, DumpMode::None | DumpMode::Species) {
            self.write(&format!("> {line}"));
        }
        let events = self.sim().apply(command);
        self.events(&events);
    }

    fn object_type(&mut self, r: &TypeRef) -> Result<ObjectType, String> {
        match r {
            TypeRef::Number(n) => Ok(ObjectType(*n)),
            TypeRef::Name(name) => {
                let records = self.sim().tables().objects.records();
                let record = records.iter().find(|rec| &rec.name == name);
                record.map(|rec| ObjectType(rec.id)).ok_or_else(|| format!("no type {name:?}"))
            }
        }
    }

    fn id(&self, r: IdRef) -> Result<ObjectId, String> {
        match r {
            IdRef::Id(n) => Ok(ObjectId(n)),
            IdRef::Last => self.last_placed.ok_or_else(|| "nothing placed yet".to_owned()),
        }
    }

    fn statement(&mut self, op: &Op) -> Result<(), String> {
        if let Some(command) = wave3_command(op, |t| self.object_type(t)) {
            self.apply(command?);
            return Ok(());
        }
        let tile =
            |x: i32, y: i32| Tile::new(x, y).ok_or_else(|| format!("({x}, {y}) is off the map"));
        match op {
            Op::Seed(seed) => {
                if self.sim.is_some() {
                    return Err("seed must come before the first sim statement".into());
                }
                self.seed = self.options.seed.unwrap_or(*seed);
            }
            Op::Open(path) => {
                if self.pending > 0 {
                    self.log.push(format!("tick {}", self.pending));
                    self.pending = 0;
                }
                let bytes = std::fs::read(path).map_err(|e| format!("reading {path:?}: {e}"))?;
                self.sim().open_any(&bytes).map_err(|e| format!("opening {path:?}: {e}"))?;
                self.last_placed = None;
                let line = format!("open \"{path}\"");
                self.log.push(line.clone());
                if !matches!(self.options.dump, DumpMode::None | DumpMode::Species) {
                    self.write(&format!("> {line}"));
                }
            }
            Op::NewMap => self.apply(Command::NewMap),
            Op::NewPark { name, difficulty, climate } => self.apply(Command::NewPark {
                name: name.clone(),
                difficulty: *difficulty,
                climate: *climate,
            }),
            Op::Place { object_type, x, y } => {
                let object_type = self.object_type(object_type)?;
                self.apply(Command::Place { object_type, tile: tile(*x, *y)? });
            }
            Op::Bulldoze { x, y, target } => {
                let target = target.map(|t| self.id(t)).transpose()?;
                self.apply(Command::Bulldoze { tile: tile(*x, *y)?, target });
            }
            Op::Net(NetTarget::Id(r)) => {
                let target = self.id(*r)?;
                self.apply(Command::Net { target });
            }
            Op::Net(NetTarget::Tile(x, y)) => {
                let t = tile(*x, *y)?;
                let view = self.sim().view();
                let animal = view
                    .creatures_on(t)
                    .iter()
                    .rev()
                    .copied()
                    .find(|&id| view.creature(id).is_some_and(|c| !c.is_visitor()));
                match animal {
                    Some(target) => self.apply(Command::Net { target }),
                    None => self.write(&format!("  net: no animal on ({x}, {y})")),
                }
            }
            Op::Microphone { x, y, target } => {
                let target = target.map(|t| self.id(t)).transpose()?;
                self.apply(Command::Microphone { tile: tile(*x, *y)?, target });
            }
            Op::CardsShown(types) => {
                let types = types.iter().map(|t| self.object_type(t)).collect::<Result<_, _>>()?;
                self.apply(Command::CardsShown(types));
            }
            Op::Pause(p) => self.apply(Command::SetPaused(*p)),
            Op::Layers(mask) => self.apply(Command::SetLayers(Layers(*mask))),
            Op::Cheat(word) => self.apply(Command::Cheat(word.clone())),
            Op::Tick(n) => (0..*n).for_each(|_| self.tick()),
            Op::Week(n) => (0..n * u64::from(TICKS_PER_WEEK)).for_each(|_| self.tick()),
            Op::Until(step) => {
                // Guard against a paused or closed park.
                let mut budget = u64::from(TICKS_PER_WEEK) * 48 * 1000;
                while self.sim().view().calendar.step < *step {
                    if budget == 0 || !self.sim().park_open() || self.sim().view().paused {
                        return Err(format!("the clock isn't running toward step {step}"));
                    }
                    budget -= 1;
                    self.tick();
                }
            }
            Op::Dump => {
                let (ticks, terrain) = (self.ticks, self.options.terrain);
                let text = dump::full(self.sim(), ticks, terrain);
                self.write(text.trim_end());
            }
            Op::ExpectHash(expected) => {
                let hash = self.sim().state_hash();
                if hash != *expected {
                    return Err(format!("state hash {hash:#018x}, expected {expected:#018x}"));
                }
            }
            Op::Expect(field, expected) => {
                let sim = self.sim();
                let v = sim.view();
                let actual = match field {
                    Field::Money => i64::from(v.money.0),
                    Field::Step => i64::from(v.calendar.step),
                    Field::Objects => i64::try_from(v.objects().count()).unwrap_or(-1),
                    Field::Creatures => i64::try_from(v.creatures().count()).unwrap_or(-1),
                    Field::Evaluations => i64::from(sim.evaluation().count),
                    Field::Mail => i64::try_from(sim.mailbox().len()).unwrap_or(-1),
                    Field::Identified => i64::from(sim.identification_count()),
                };
                if actual != *expected {
                    return Err(format!("{field:?} is {actual}, expected {expected}"));
                }
            }
            // The wave 3 statements were sent above.
            _ => {}
        }
        Ok(())
    }
}

/// Runs `statements` on a sim built from `tables`.
pub fn run(
    statements: &[Statement],
    tables: Tables,
    options: &Options,
) -> Result<Outcome, RunError> {
    let mut runner = Runner {
        tables,
        options,
        seed: options.seed.unwrap_or(1),
        sim: None,
        ticks: 0,
        output: String::new(),
        log: Vec::new(),
        pending: 0,
        last_placed: None,
    };
    for s in statements {
        runner.statement(&s.op).map_err(|message| RunError { line: s.line, message })?;
    }
    if runner.pending > 0 {
        runner.log.push(format!("tick {}", runner.pending));
    }
    let hash = runner.sim().state_hash();
    runner.log.insert(0, format!("seed {}", runner.seed));
    runner.log.insert(0, "# sim-harness command log".to_owned());
    runner.log.push(format!("expect-hash {hash:#018x}"));
    let log = runner.log.join("\n") + "\n";
    let output = std::mem::take(&mut runner.output) + &format!("final hash {hash:016x}\n");
    Ok(Outcome { output, log, hash, ticks: runner.ticks, sim: runner.sim })
}
