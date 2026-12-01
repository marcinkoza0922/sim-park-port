//! Text dumps of the sim state: one summary line, or the full state. Both are stable and
//! diffable (ordered collections, no addresses; the tallies' floats print in Rust's
//! shortest round-trip form, the same on every platform).

mod wave3;

use park_sim::{Event, Level, Motion, ObjectType, Sim, Tile};

use crate::script::{climate_name, difficulty_name};

const MONTHS: [&str; 12] =
    ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// The date as the park view shows it, e.g. `May '00`.
pub fn date(sim: &Sim) -> String {
    let c = sim.view().calendar;
    let month = usize::try_from(c.month()).ok().and_then(|m| MONTHS.get(m)).unwrap_or(&"???");
    format!("{month} '{:02}", c.year())
}

pub fn type_name(sim: &Sim, t: ObjectType) -> String {
    if t == ObjectType::VISITOR {
        return "Visitor".into();
    }
    sim.tables().record(t).map_or_else(|| format!("?{}", t.0), |r| r.name.clone())
}

/// One line: tick, date, money, climate state, counts and the state hash.
pub fn summary(sim: &Sim, tick: u64) -> String {
    let v = sim.view();
    let c = v.calendar;
    format!(
        "tick {tick} step {} {} w{} money {} temp {} veg {:?} cold {} objects {} creatures {} \
         queue {} evals {} hash {:016x}",
        c.step,
        date(sim),
        c.week(),
        v.money.0,
        v.temperature,
        v.vegetation,
        v.cold_level,
        v.objects().count(),
        v.creatures().count(),
        sim.arrival_queue().len(),
        sim.evaluation().count,
        sim.state_hash()
    )
}

/// One line of populations: the step and date, then every type present as `name live`, with
/// `+Nd` for its dead plants, then the walking visitors and the structures in use. Types are in
/// type order, so lines of two runs line up for comparisons with the original's population
/// histories.
pub fn species(sim: &Sim) -> String {
    use std::collections::BTreeMap;
    let v = sim.view();
    // (live, dead) per type.
    let mut counts: BTreeMap<u16, (u32, u32)> = BTreeMap::new();
    let mut in_use = 0;
    for (_, o) in v.objects() {
        let c = counts.entry(o.object_type.0).or_default();
        if o.dead {
            c.1 += 1;
        } else {
            c.0 += 1;
        }
        in_use += u32::from(o.in_use.is_some());
    }
    let mut visitors = 0;
    for (_, cr) in v.creatures() {
        if cr.is_visitor() {
            visitors += 1;
        } else {
            counts.entry(cr.object_type.0).or_default().0 += 1;
        }
    }
    let mut parts = vec![format!("step {} {}", v.calendar.step, date(sim))];
    for (t, (live, dead)) in counts {
        let dead = if dead > 0 { format!("+{dead}d") } else { String::new() };
        parts.push(format!("{} {live}{dead}", type_name(sim, ObjectType(t))));
    }
    parts.push(format!("visitors {visitors}"));
    parts.push(format!("in-use {in_use}"));
    parts.join(" | ")
}

pub fn event(sim: &Sim, e: &Event) -> String {
    match e {
        Event::Placed { id, object_type } => {
            format!("  placed #{} {}", id.0, type_name(sim, *object_type))
        }
        Event::Removed { id, object_type, cause } => {
            format!("  removed #{} {} ({cause:?})", id.0, type_name(sim, *object_type))
        }
        Event::Refused { object_type: Some(t), reason } => {
            format!("  refused {} ({reason:?})", type_name(sim, *t))
        }
        Event::TerrainChanged { tile, level, cause } => {
            format!("  terrain ({}, {}) {level:?} ({cause:?})", tile.x(), tile.y())
        }
        other => format!("  {other:?}"),
    }
}

fn level_char(level: Level) -> char {
    match level {
        Level::Land => '.',
        Level::Shallow => '~',
        Level::Deep => '#',
    }
}

/// The full state. With `terrain`, the map too: one line per row, `.` land, `~` shallow,
/// `#` deep.
pub fn full(sim: &Sim, tick: u64, terrain: bool) -> String {
    let v = sim.view();
    let mut out = String::new();
    let mut line = |s: String| {
        out.push_str(&s);
        out.push('\n');
    };
    line(format!("== state at tick {tick} =="));
    line(format!(
        "park {:?} {} {} open {}",
        v.name,
        difficulty_name(v.difficulty),
        climate_name(v.climate),
        sim.park_open()
    ));
    let c = v.calendar;
    line(format!(
        "date step {} {} year {} month {} week {} t {} season {:?} tick-in-week {}",
        c.step,
        date(sim),
        c.year(),
        c.month(),
        c.week(),
        c.t(),
        c.season(),
        sim.tick_in_week()
    ));
    line(format!("climate temp {} veg {:?} cold {}", v.temperature, v.vegetation, v.cold_level));
    let b = v.budget;
    line(format!("money {} ranger {:?}", v.money.0, v.ranger_class));
    line(format!(
        "budget last-year {} tax {} park {} eco {} plants {} animals {} people {}",
        b.balance_last_year.0,
        b.tax_revenue.0,
        b.park_revenue.0,
        b.eco_awards.0,
        b.plants.0,
        b.animals.0,
        b.people_stuff.0
    ));
    let free: Vec<String> = v.free_units.iter().map(|(t, n)| format!("{}x{n}", t.0)).collect();
    line(format!("free-units [{}]", free.join(" ")));
    line(format!(
        "layers {:#04x} beauregard {} paused {} merry {} origin {:?}",
        v.layers.0,
        v.beauregard,
        v.paused,
        sim.merry_cheat(),
        v.start_origin
    ));
    line(format!("seed {} rng {:#010x}", sim.seed(), sim.rng_state()));
    let queue: Vec<String> = sim.arrival_queue().iter().map(|t| type_name(sim, *t)).collect();
    line(format!("arrivals [{}]", queue.join(", ")));
    for l in wave3::lines(sim) {
        line(l);
    }
    line(format!("objects {}", v.objects().count()));
    for (id, o) in v.objects() {
        let life = sim.individual(id).map(|i| format!(" health {} age {}", i.health, i.age));
        line(format!(
            "  #{} {} at ({}, {}) size {} dead {} joins {:#x}{}{}",
            id.0,
            type_name(sim, o.object_type),
            o.anchor.x(),
            o.anchor.y(),
            o.footprint,
            o.dead,
            o.joins,
            o.in_use.map_or_else(String::new, |u| format!(
                " {:?} frame {} colours {}",
                u.phase, u.frame, u.colours.0
            )),
            life.unwrap_or_default()
        ));
    }
    line(format!("creatures {}", v.creatures().count()));
    for (id, cr) in v.creatures() {
        let motion = match cr.motion {
            Motion::Walking(dir) => format!("walking {dir:?}"),
            Motion::Turning { state, tick } => format!("turning {} tick {tick}", state.number()),
        };
        let colours = cr.colours.map_or_else(String::new, |c| format!(" colours {}", c.0));
        let life = sim.individual(id).map(|i| format!(" health {} age {}", i.health, i.age));
        line(format!(
            "  #{} {} at ({}, {}) v {} {motion}{colours}{}",
            id.0,
            type_name(sim, cr.object_type),
            cr.tile.x(),
            cr.tile.y(),
            cr.progress,
            life.unwrap_or_default()
        ));
    }
    let (mut land, mut shallow, mut deep, mut moist) = (0, 0, 0, 0);
    for t in Tile::all() {
        let terrain = v.terrain(t);
        match terrain.level {
            Level::Land => land += 1,
            Level::Shallow => shallow += 1,
            Level::Deep => deep += 1,
        }
        moist += usize::from(terrain.moist);
    }
    line(format!("terrain land {land} shallow {shallow} deep {deep} moist {moist}"));
    if terrain {
        for y in 0..park_sim::MAP_SIZE {
            let row: String = (0..park_sim::MAP_SIZE)
                .filter_map(|x| Tile::new(x, y))
                .map(|t| level_char(v.level(t)))
                .collect();
            line(row);
        }
    }
    line(format!("hash {:016x}", sim.state_hash()));
    out
}
