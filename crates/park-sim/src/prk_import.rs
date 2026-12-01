//! Importing original SimPark saved parks (`*.PRK`, M8). Spec: `docs/formats/prk.md`.
//!
//! Restores every chunk (`MAP `, `STAT`, `CRET`, `PERS`, `NSPC`, `EML `, `GRAF`) into a
//! [`State`] and fresh subsystems, then applies [`crate::Sim::open`]'s session carry-over rules.

use park_formats::object_table::Body;
use park_formats::prk;

use crate::LoadError;
use crate::clock::{Calendar, Climate, STEPS_PER_MONTH, STEPS_PER_YEAR, Vegetation, cold_level};
use crate::history::{History, RING_LENS};
use crate::mailbox::Mailbox;
use crate::mapgen;
use crate::money::{Budget, Difficulty, Money, RangerClass};
use crate::motion::{Motion, TurnState};
use crate::object::{
    ColourSet, Creature, InUse, ObjectId, ObjectType, PROGRESS_CENTRE, PROGRESS_MAX, PlacedObject,
    UsePhase,
};
use crate::rng::Rng;
use crate::save::{Reader, Writer};
use crate::state::{Individual, State, World, is_path, is_structure};
use crate::subsystem::{Subsystem, restore_sessions, session_bytes};
use crate::tallies::Tally;
use crate::tile::{Dir, Level, MAP_SIZE, TILE_COUNT, Terrain, Tile};
use crate::{Sim, events};

const MONTHS: [&str; 12] =
    ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// Maps `park_sim::Cause` index (`Climate`, `Water`, `Disturbance`, `Predation`, `Starvation`)
/// to `.PRK` `NSPC` cause index (`climate`, `disturbance`, `water`, `starvation`, `predation`).
const PRK_CAUSE_FOR_SIM: [usize; 5] = [0, 2, 1, 4, 3];

fn corrupt(what: impl Into<String>) -> LoadError {
    LoadError::Corrupt(what.into())
}

fn money_u32(v: u32) -> Money {
    Money(i32::try_from(v).unwrap_or(i32::MAX))
}

fn decode_motion(state: u8, progress: u8) -> Option<(Motion, u8)> {
    let p = progress.min(PROGRESS_MAX);
    match (state >> 4, state & 0x0F) {
        (1, 0) => Some((Motion::Walking(Dir::Ne), p)),
        (2, 0) => Some((Motion::Walking(Dir::Se), p)),
        (3, 0) => Some((Motion::Walking(Dir::Sw), p)),
        (4, 0) => Some((Motion::Walking(Dir::Nw), p)),
        (0, f @ 1..=8) => TurnState::new(f).map(|state| (Motion::Turning { state, tick: 0 }, p)),
        _ => None,
    }
}

fn tile_of(x: u16, y: u16, what: &str) -> Result<Tile, LoadError> {
    Tile::new(i32::from(x), i32::from(y)).ok_or_else(|| corrupt(format!("{what} tile ({x}, {y})")))
}

fn colour_set(raw: u32) -> Result<ColourSet, LoadError> {
    let n = u8::try_from(raw)
        .ok()
        .filter(|&v| v < ColourSet::COUNT)
        .ok_or_else(|| corrupt(format!("colour set {raw}")))?;
    Ok(ColourSet(n))
}

/// Imports a parsed `.PRK` park into `sim` with [`Sim::open`] session semantics.
/// On error, `sim` is unchanged.
pub(crate) fn import(sim: &mut Sim, park: &prk::Park) -> Result<(), LoadError> {
    let mut subsystems = sim.registry.build();
    let mut state = State::new(park.stat.rng_state);
    state.rng = Rng::new(park.stat.rng_state);
    state.tick_in_week = 0;
    state.park_open = true;

    load_map(&mut state, &park.map)?;
    load_stat(&mut state, &park.stat)?;
    load_individuals(sim, &mut state, &park.individuals)?;
    load_visitors(&mut state, &mut subsystems, &park.visitors)?;
    load_species(sim, &mut state, &park.species)?;
    load_emails(&mut state, &park.emails)?;
    load_graph(sim, &mut state, &park.graph)?;

    restore_sessions(&mut subsystems, &session_bytes(&sim.subsystems))?;
    state.view.free_units = std::mem::take(&mut sim.state.view.free_units);
    state.session = std::mem::take(&mut sim.state.session);
    state.session.park_changed();
    state.session.disaster_note = None;
    let identified = u32::try_from(state.identified.len()).unwrap_or(u32::MAX);
    state.session.identified_count = state.session.identified_count.saturating_add(identified);
    sim.state = state;
    sim.subsystems = subsystems;
    Ok(())
}

/// Parses and imports a `.PRK` byte buffer into `sim`.
pub(crate) fn open_bytes(sim: &mut Sim, bytes: &[u8]) -> Result<(), LoadError> {
    if !bytes.starts_with(&prk::ChunkId::MIFF.to_disk()) {
        return Err(LoadError::BadMagic);
    }
    let park = prk::Park::parse(bytes).map_err(|e| corrupt(e.to_string()))?;
    import(sim, &park)
}

fn load_map(state: &mut State, map: &prk::Map) -> Result<(), LoadError> {
    let expected = u16::try_from(MAP_SIZE).unwrap_or(128);
    if map.width != expected || map.height != expected {
        return Err(corrupt(format!(
            "map size {}x{}, expected {expected}x{expected}",
            map.width, map.height
        )));
    }
    if map.terrain.len() != TILE_COUNT {
        return Err(corrupt(format!(
            "terrain length {}, expected {TILE_COUNT}",
            map.terrain.len()
        )));
    }
    let climate = Climate::from_index(map.climate)
        .ok_or_else(|| corrupt(format!("climate {}", map.climate)))?;
    let vegetation = match map.vegetation {
        1 => Vegetation::Green,
        2 => Vegetation::Autumn,
        3 => Vegetation::Winter,
        v => return Err(corrupt(format!("vegetation state {v}"))),
    };
    state.view.name = map.name();
    state.view.climate = climate;
    state.view.vegetation = vegetation;
    for (tile, &byte) in Tile::all().zip(&map.terrain) {
        let t = prk::Terrain(byte);
        let level = match t.level() {
            Some(prk::Level::Land) => Level::Land,
            Some(prk::Level::Shallow) => Level::Shallow,
            Some(prk::Level::Deep) => Level::Deep,
            None => {
                return Err(corrupt(format!(
                    "terrain byte {byte:#04x} at ({}, {})",
                    tile.x(),
                    tile.y()
                )));
            }
        };
        let edges = if level.is_water() { t.edge_mask().unwrap_or(0) } else { 0 };
        let moist = level.is_water() || t.moist();
        state.view.set_terrain(tile, Terrain { level, edges, moist });
    }
    Ok(())
}

fn load_stat(state: &mut State, stat: &prk::Stat) -> Result<(), LoadError> {
    let difficulty = match stat.difficulty {
        0 => Difficulty::Easy,
        1 => Difficulty::Medium,
        2 => Difficulty::Hard,
        d => return Err(corrupt(format!("difficulty {d}"))),
    };
    let ranger_class = RangerClass::ALL
        .get(usize::from(stat.ranger_class))
        .copied()
        .ok_or_else(|| corrupt(format!("ranger class {}", stat.ranger_class)))?;
    let b = stat.budget;
    let temperature = i32::from(stat.temperature);
    state.view.budget = Budget {
        balance_last_year: money_u32(b.balance_last_year),
        tax_revenue: money_u32(b.tax_revenue),
        park_revenue: money_u32(b.park_revenue),
        eco_awards: money_u32(b.eco_awards),
        plants: money_u32(b.plants),
        animals: money_u32(b.animals),
        people_stuff: money_u32(b.people_stuff),
    };
    state.view.money = Money(stat.money);
    state.view.calendar = Calendar { step: stat.step };
    state.view.temperature = temperature;
    state.view.cold_level = cold_level(temperature);
    state.view.ranger_class = ranger_class;
    state.view.difficulty = difficulty;
    state.no_disasters = stat.no_disasters();
    state.view.paused = false;
    state.view.start_origin = mapgen::start_origin(&mut state.rng, |t| state.view.level(t));
    Ok(())
}

fn load_individuals(
    sim: &Sim,
    state: &mut State,
    individuals: &[prk::Individual],
) -> Result<(), LoadError> {
    for ind in individuals {
        let tile = tile_of(ind.x, ind.y, "individual")?;
        let object_type = ObjectType(ind.kind);
        let record = sim
            .tables
            .record(object_type)
            .ok_or_else(|| corrupt(format!("unknown object type {}", ind.kind)))?;
        if record.category.is_animal() {
            let (motion, progress) = decode_motion(ind.state, ind.progress).unwrap_or_else(|| {
                (World::new(&sim.tables, state).start_motion(record), PROGRESS_CENTRE)
            });
            let id = state.view.insert_creature(Creature {
                object_type,
                tile,
                progress,
                motion,
                colours: None,
            });
            let health = u8::try_from(ind.health).unwrap_or(u8::MAX);
            let age = u32::from(ind.age);
            state.individuals.insert(id, Individual { health, age });
            continue;
        }
        let footprint = match record.body {
            Body::Structure(s) => s.side(),
            _ => 1,
        };
        let dead = record.category.is_plant() && ind.dead();
        let joins = if is_path(&sim.tables, object_type) { ind.path_joins() } else { 0 };
        let in_use = if object_type.is_fire() {
            Some(InUse { colours: ColourSet(0), phase: UsePhase::Using, frame: 0 })
        } else if is_structure(&sim.tables, object_type) && ind.state == 2 {
            Some(InUse { colours: colour_set(ind.colour_set)?, phase: UsePhase::Using, frame: 0 })
        } else {
            None
        };
        let placed = PlacedObject { object_type, anchor: tile, footprint, dead, joins, in_use };
        let id = state
            .view
            .insert_object(placed)
            .map_err(|e| corrupt(format!("object {} at ({}, {}): {e}", ind.kind, ind.x, ind.y)))?;
        let has_ind = World::new(&sim.tables, state).has_individual(object_type);
        if has_ind {
            let health = if dead { 0 } else { u8::try_from(ind.health).unwrap_or(u8::MAX) };
            let age = u32::from(ind.age);
            state.individuals.insert(id, Individual { health, age });
        }
    }
    Ok(())
}

fn load_visitors(
    state: &mut State,
    subsystems: &mut [Box<dyn Subsystem>],
    visitors: &[prk::Individual],
) -> Result<(), LoadError> {
    let mut ages: Vec<(ObjectId, u32)> = Vec::new();
    for v in visitors {
        if v.kind != 0 {
            return Err(corrupt(format!("visitor type {}, expected 0", v.kind)));
        }
        let tile = tile_of(v.x, v.y, "visitor")?;
        let colours = colour_set(v.colour_set)?;
        let (motion, progress) = decode_motion(v.state, v.progress).unwrap_or_else(|| {
            let dir = Dir::ALL.get(state.rng.index(Dir::ALL.len())).copied().unwrap_or(Dir::Se);
            (Motion::Walking(dir), PROGRESS_CENTRE)
        });
        let id = state.view.insert_creature(Creature {
            object_type: ObjectType::VISITOR,
            tile,
            progress,
            motion,
            colours: Some(colours),
        });
        let age = u32::from(v.age);
        if age > 0 {
            ages.push((id, age));
        }
    }
    if !ages.is_empty() {
        let mut w = Writer::new();
        w.len(ages.len());
        for (id, age) in ages {
            w.u32(id.0);
            w.u32(age);
        }
        let bytes = w.into_bytes();
        for s in subsystems {
            if s.name() == "visitors" {
                let mut r = Reader::new(&bytes);
                s.load(&mut r)?;
                break;
            }
        }
    }
    Ok(())
}

fn load_species(sim: &Sim, state: &mut State, species: &[prk::Species]) -> Result<(), LoadError> {
    let mut max_weeks = 0u32;
    for sp in species {
        let kind = u16::try_from(sp.kind)
            .ok()
            .filter(|&k| k != 0)
            .ok_or_else(|| corrupt(format!("species type {}", sp.kind)))?;
        let object_type = ObjectType(kind);
        if sim.tables.record(object_type).is_none() {
            return Err(corrupt(format!("unknown species type {kind}")));
        }
        max_weeks = max_weeks.max(sp.weeks);
        let mut rings: [Vec<u32>; 5] = Default::default();
        for ((dst, src), &expected) in rings.iter_mut().zip(&sp.histories).zip(&RING_LENS) {
            *dst = unwrap_ring(src, expected)?;
        }
        let history = History::from_rings(rings).ok_or_else(|| corrupt("history rings"))?;
        state.histories.insert(object_type, history);

        let mut tally = Tally::default();
        for ((dst_run, dst_week), prk_i) in
            tally.running.iter_mut().zip(&mut tally.weekly).zip(PRK_CAUSE_FOR_SIM)
        {
            let running = f32::from_bits(sp.running.get(prk_i).copied().unwrap_or(0));
            if !running.is_finite() {
                return Err(corrupt(format!("non-finite tally for type {kind}")));
            }
            *dst_run = if running == 0.0 { 0.0 } else { running };
            *dst_week = u32::from(sp.week.get(prk_i).copied().unwrap_or(0));
        }
        // Running total U is not saved in .PRK (R13): starts at 0 until the next final pass.
        tally.total = 0.0;
        state.tallies.insert(object_type, tally);

        if sp.flags & 1 != 0 {
            state.identified.insert(object_type);
        }
    }
    state.histories.samples = max_weeks;
    Ok(())
}

/// Converts a `.PRK` ring (circular buffer with newest sample at `position`) into `History`'s
/// newest-first `Vec<u32>`.
fn unwrap_ring(ring: &prk::History, expected_len: usize) -> Result<Vec<u32>, LoadError> {
    if ring.samples.len() != expected_len {
        return Err(corrupt(format!(
            "history ring length {}, expected {expected_len}",
            ring.samples.len()
        )));
    }
    let pos =
        usize::try_from(ring.position).ok().filter(|&p| p < expected_len).ok_or_else(|| {
            corrupt(format!("history ring position {} >= {expected_len}", ring.position))
        })?;
    let mut out = Vec::with_capacity(expected_len);
    for i in 0..expected_len {
        let slot = (pos + expected_len - i) % expected_len;
        let sample = ring.samples.get(slot).copied().unwrap_or(0);
        out.push(u32::from(sample));
    }
    Ok(out)
}

fn load_emails(state: &mut State, emails: &[prk::Email]) -> Result<(), LoadError> {
    let mut mailbox = Mailbox::default();
    let fallback = state.view.calendar;
    for email in emails {
        // `fields[1]` (+0x08) is the deleted flag (`events.md` §4.6); drop deleted messages.
        if email.fields[1] != 0 {
            continue;
        }
        let entry = email
            .entry()
            .and_then(|n| u16::try_from(n).ok())
            .filter(|&n| n < events::ENTRIES)
            .ok_or_else(|| corrupt(format!("email message id {}", email.message)))?;
        let date = parse_mail_date(&email.date, fallback);
        let id = mailbox.deliver(entry, date);
        if let Some(msg) = mailbox.get_mut(id) {
            msg.read = email.read();
            msg.answered = email.accepted();
        }
    }
    state.mailbox = mailbox;
    Ok(())
}

/// Parses a `.PRK` email date like `May. '00` or `Jan. '100` into a [`Calendar`]; falls back
/// to `fallback` if the text isn't in that form.
fn parse_mail_date(text: &str, fallback: Calendar) -> Calendar {
    let trimmed = text.trim();
    let Some(prefix) = trimmed.get(..3) else {
        return fallback;
    };
    let Some(month) = MONTHS.iter().position(|m| m.eq_ignore_ascii_case(prefix)) else {
        return fallback;
    };
    let Some((_, rest)) = trimmed.split_once('\'') else {
        return fallback;
    };
    let Ok(year) = rest.trim().parse::<u32>() else {
        return fallback;
    };
    let month = u32::try_from(month).unwrap_or(0);
    Calendar { step: year.saturating_mul(STEPS_PER_YEAR).saturating_add(month * STEPS_PER_MONTH) }
}

fn load_graph(sim: &Sim, state: &mut State, graph: &prk::Graph) -> Result<(), LoadError> {
    for (dst, &raw) in state.graph_slots.iter_mut().zip(&graph.slots) {
        *dst = match raw {
            0 => None,
            n => {
                let id =
                    u16::try_from(n).ok().ok_or_else(|| corrupt(format!("graph slot type {n}")))?;
                let t = ObjectType(id);
                if sim.tables.record(t).is_none() {
                    return Err(corrupt(format!("unknown graph slot type {id}")));
                }
                Some(t)
            }
        };
    }
    Ok(())
}
