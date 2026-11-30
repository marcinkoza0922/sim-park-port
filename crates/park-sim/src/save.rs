//! Our own save format (roadmap D5), version 5. Layout: `docs/design/sim.md`, Save format.
//! It covers the whole park state; `Sim::state_hash` hashes it followed by the session state
//! ([`session`]).

mod codec;
mod motion;
mod park;

use std::collections::BTreeMap;

pub use codec::{Reader, Writer};

use crate::LoadError;
use crate::clock::{Calendar, Climate, Vegetation};
use crate::money::{Budget, Difficulty, Money, RangerClass};
use crate::object::{Creature, ObjectId, ObjectType, PROGRESS_MAX, PlacedObject};
use crate::state::{HintCounter, Individual, State, TileState};
use crate::subsystem::{Subsystem, session_bytes};
use crate::tile::{Level, TILE_COUNT, Terrain, Tile};
use crate::view::{Layers, ParkView};

pub const MAGIC: &[u8; 4] = b"SPRK";
pub const VERSION: u32 = 5;

fn corrupt(what: impl Into<String>) -> LoadError {
    LoadError::Corrupt(what.into())
}

fn level_code(level: Level) -> u8 {
    match level {
        Level::Land => 0,
        Level::Shallow => 1,
        Level::Deep => 2,
    }
}

fn level_from(code: u8) -> Result<Level, LoadError> {
    match code {
        0 => Ok(Level::Land),
        1 => Ok(Level::Shallow),
        2 => Ok(Level::Deep),
        v => Err(corrupt(format!("terrain level {v}"))),
    }
}

/// One byte per tile: bits 0–1 level, bit 2 clear, bit 3 moist, bits 4–7 edge mask.
fn pack_terrain(t: Terrain) -> u8 {
    level_code(t.level) | u8::from(t.moist) << 3 | (t.edges & 0x0F) << 4
}

fn unpack_terrain(b: u8) -> Result<Terrain, LoadError> {
    if b & 4 != 0 {
        return Err(corrupt(format!("terrain byte {b:#04x}")));
    }
    Ok(Terrain { level: level_from(b & 3)?, moist: b & 8 != 0, edges: b >> 4 })
}

fn tile(w: &mut Writer, t: Tile) {
    w.u8(u8::try_from(t.x()).unwrap_or(0));
    w.u8(u8::try_from(t.y()).unwrap_or(0));
}

fn read_tile(r: &mut Reader<'_>) -> Result<Tile, LoadError> {
    let (x, y) = (r.u8()?, r.u8()?);
    Tile::new(i32::from(x), i32::from(y)).ok_or_else(|| corrupt(format!("tile ({x}, {y})")))
}

fn index_of<T: PartialEq>(all: &[T], v: &T) -> u8 {
    u8::try_from(all.iter().position(|a| a == v).unwrap_or(0)).unwrap_or(0)
}

fn from_index<T: Copy>(all: &[T], i: u8, what: &str) -> Result<T, LoadError> {
    all.get(usize::from(i)).copied().ok_or_else(|| corrupt(format!("{what} {i}")))
}

const VEGETATION: [Vegetation; 3] = [Vegetation::Green, Vegetation::Autumn, Vegetation::Winter];

/// Serializes the state and the subsystems' sections.
pub fn save(state: &State, subsystems: &[Box<dyn Subsystem>]) -> Vec<u8> {
    let mut w = Writer::new();
    w.bytes(MAGIC);
    w.u32(VERSION);
    w.u32(state.seed);
    w.u32(state.rng.state());
    w.u32(state.tick_in_week);
    w.bool(state.park_open);
    w.bool(state.hint.last.is_some());
    let h = state.hint.last.unwrap_or(TileState {
        level: Level::Land,
        edges: 0,
        moist: false,
        developed: false,
        occupied: false,
    });
    w.u8(level_code(h.level));
    w.u8(h.edges);
    for flag in [h.moist, h.developed, h.occupied] {
        w.bool(flag);
    }
    w.u32(state.hint.count);
    w.u16(state.hint.species.map_or(0, |t| t.0));
    w.len(state.arrivals.len());
    for t in &state.arrivals {
        w.u16(t.0);
    }
    save_view(&mut w, &state.view, state.no_disasters);
    w.len(state.individuals.len());
    for (id, i) in &state.individuals {
        w.u32(id.0);
        w.u8(i.health);
        w.u32(i.age);
    }
    park::write(&mut w, state);
    w.len(subsystems.len());
    for s in subsystems {
        let mut section = Writer::new();
        s.save(&mut section);
        let bytes = section.into_bytes();
        w.str(s.name());
        w.len(bytes.len());
        w.bytes(&bytes);
    }
    w.into_bytes()
}

fn save_view(w: &mut Writer, v: &ParkView, no_disasters: bool) {
    w.str(&v.name);
    w.u8(index_of(&Difficulty::ALL, &v.difficulty));
    w.u8(v.climate.index());
    w.u32(v.calendar.step);
    w.i32(v.temperature);
    w.u8(index_of(&VEGETATION, &v.vegetation));
    w.u8(v.cold_level);
    w.i32(v.money.0);
    let b = v.budget;
    for m in [
        b.balance_last_year,
        b.tax_revenue,
        b.park_revenue,
        b.eco_awards,
        b.plants,
        b.animals,
        b.people_stuff,
    ] {
        w.i32(m.0);
    }
    w.u8(index_of(&RangerClass::ALL, &v.ranger_class));
    w.u8(v.layers.0);
    w.bool(v.beauregard);
    w.bool(v.paused);
    w.bool(no_disasters);
    w.i32(v.start_origin.0);
    w.i32(v.start_origin.1);
    for t in Tile::all() {
        w.u8(pack_terrain(v.terrain(t)));
    }
    w.u32(v.next_id().0);
    w.len(v.objects().count());
    for (id, o) in v.objects() {
        w.u32(id.0);
        w.u16(o.object_type.0);
        tile(w, o.anchor);
        w.u8(o.footprint);
        w.bool(o.dead);
        w.u8(o.joins);
        motion::write_in_use(w, o.in_use);
    }
    // Creatures grouped by tile in arrival order, so loading rebuilds the per-tile lists.
    w.len(v.creatures().count());
    for (_, ids) in v.creature_tiles() {
        for &id in ids {
            let Some(c) = v.creature(id) else { continue };
            w.u32(id.0);
            w.u16(c.object_type.0);
            tile(w, c.tile);
            w.u8(c.progress);
            motion::write_motion(w, c.motion);
            w.bool(c.colours.is_some());
            w.u8(c.colours.map_or(0, |s| s.0));
        }
    }
}

/// The state a save leaves out, for the state hash: the free units (count, then type u16 and
/// units u16 each, in type order), the core session (`Session::write`), each subsystem's
/// session section (count; name, length u32, bytes), then the tallies' running totals *U*
/// (count; type u16 and total f32 bits each, in type order). Neither the original nor the
/// port saves them (`docs/design/sim.md`, Save format).
pub fn session(state: &State, subsystems: &[Box<dyn Subsystem>]) -> Vec<u8> {
    let mut w = Writer::new();
    w.len(state.view.free_units.len());
    for (t, n) in &state.view.free_units {
        w.u16(t.0);
        w.u16(*n);
    }
    state.session.write(&mut w);
    let sections = session_bytes(subsystems);
    w.len(sections.len());
    for (name, bytes) in sections {
        w.str(name);
        w.len(bytes.len());
        w.bytes(&bytes);
    }
    w.len(state.tallies.iter().count());
    for (t, tally) in state.tallies.iter() {
        w.u16(t.0);
        w.f32(tally.total);
    }
    w.into_bytes()
}

/// Restores what [`save`] wrote into `state` and `subsystems` (fresh ones from the registry).
pub fn load(bytes: &[u8], subsystems: &mut [Box<dyn Subsystem>]) -> Result<State, LoadError> {
    let rest = bytes.strip_prefix(MAGIC).ok_or(LoadError::BadMagic)?;
    let mut r = Reader::new(rest);
    let version = r.u32()?;
    if version != VERSION {
        return Err(LoadError::Version(version));
    }
    let mut state = State::new(r.u32()?);
    state.rng = crate::rng::Rng::new(r.u32()?);
    state.tick_in_week = r.u32()?;
    state.park_open = r.bool()?;
    let has_hint = r.bool()?;
    let hint = TileState {
        level: level_from(r.u8()?)?,
        edges: r.u8()?,
        moist: r.bool()?,
        developed: r.bool()?,
        occupied: r.bool()?,
    };
    let count = r.u32()?;
    let species = match r.u16()? {
        0 => None,
        n => Some(ObjectType(n)),
    };
    state.hint = HintCounter { last: has_hint.then_some(hint), count, species };
    for _ in 0..r.len(2)? {
        state.arrivals.push(ObjectType(r.u16()?));
    }
    (state.view, state.no_disasters) = load_view(&mut r)?;
    for _ in 0..r.len(9)? {
        let id = ObjectId(r.u32()?);
        state.individuals.insert(id, Individual { health: r.u8()?, age: r.u32()? });
    }
    park::read(&mut r, &mut state)?;
    let mut sections = BTreeMap::new();
    for _ in 0..r.len(8)? {
        let name = r.str()?;
        let n = r.len(1)?;
        sections.insert(name, r.bytes(n)?);
    }
    if !r.is_empty() {
        return Err(corrupt("trailing bytes"));
    }
    for s in subsystems.iter_mut() {
        if let Some(bytes) = sections.remove(s.name()) {
            let mut section = Reader::new(bytes);
            s.load(&mut section)?;
            if !section.is_empty() {
                return Err(corrupt(format!("trailing bytes in section {}", s.name())));
            }
        }
    }
    if let Some(name) = sections.keys().next() {
        return Err(corrupt(format!("unknown subsystem section {name}")));
    }
    Ok(state)
}

fn load_view(r: &mut Reader<'_>) -> Result<(ParkView, bool), LoadError> {
    let mut v = ParkView::new();
    v.name = r.str()?;
    v.difficulty = from_index(&Difficulty::ALL, r.u8()?, "difficulty")?;
    v.climate = from_index(&Climate::ALL, r.u8()?, "climate")?;
    v.calendar = Calendar { step: r.u32()? };
    v.temperature = r.i32()?;
    v.vegetation = from_index(&VEGETATION, r.u8()?, "vegetation")?;
    v.cold_level = r.u8()?;
    v.money = Money(r.i32()?);
    let mut m = || r.i32().map(Money);
    v.budget = Budget {
        balance_last_year: m()?,
        tax_revenue: m()?,
        park_revenue: m()?,
        eco_awards: m()?,
        plants: m()?,
        animals: m()?,
        people_stuff: m()?,
    };
    v.ranger_class = from_index(&RangerClass::ALL, r.u8()?, "ranger class")?;
    v.layers = Layers(r.u8()?);
    v.beauregard = r.bool()?;
    v.paused = r.bool()?;
    let no_disasters = r.bool()?;
    v.start_origin = (r.i32()?, r.i32()?);
    let terrain = r.bytes(TILE_COUNT)?;
    for (t, &b) in Tile::all().zip(terrain) {
        v.set_terrain(t, unpack_terrain(b)?);
    }
    let next_id = ObjectId(r.u32()?);
    for _ in 0..r.len(15)? {
        let id = ObjectId(r.u32()?);
        let object = PlacedObject {
            object_type: ObjectType(r.u16()?),
            anchor: read_tile(r)?,
            footprint: r.u8()?,
            dead: r.bool()?,
            joins: r.u8()?,
            in_use: motion::read_in_use(r)?,
        };
        if id >= next_id || v.object(id).is_some() {
            return Err(corrupt(format!("object handle {}", id.0)));
        }
        v.restore_object(id, object).map_err(|e| corrupt(format!("object {}: {e}", id.0)))?;
    }
    for _ in 0..r.len(14)? {
        let id = ObjectId(r.u32()?);
        let object_type = ObjectType(r.u16()?);
        let tile = read_tile(r)?;
        let progress = r.u8()?;
        if progress > PROGRESS_MAX {
            return Err(corrupt(format!("creature progress {progress}")));
        }
        let motion = motion::read_motion(r)?;
        let has_colours = r.bool()?;
        let colours = motion::read_colours(r)?;
        let colours = has_colours.then_some(colours);
        if id >= next_id || v.creature(id).is_some() || v.object(id).is_some() {
            return Err(corrupt(format!("creature handle {}", id.0)));
        }
        v.restore_creature(id, Creature { object_type, tile, progress, motion, colours });
    }
    v.set_next_id(next_id);
    Ok((v, no_disasters))
}
