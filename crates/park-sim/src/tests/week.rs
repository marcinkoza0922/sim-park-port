//! The week: climate update, subsystem phases and the year-end (`clock-and-money.md`).

use std::sync::{Arc, Mutex};

use super::support::*;
use crate::state::World;
use crate::subsystem::Subsystem;
use crate::weekly::Phase;
use crate::{
    Budget, Calendar, Climate, Command, Creature, Difficulty, Event, Money, Motion, ObjectType,
    PROGRESS_CENTRE, START_STEP, Sim, TICKS_PER_WEEK, Vegetation,
};

fn week(sim: &mut Sim) -> Vec<Event> {
    (0..TICKS_PER_WEEK).flat_map(|_| sim.tick()).collect()
}

fn start(climate: Climate, difficulty: Difficulty) -> Sim {
    let mut sim = Sim::new(tables(), 3);
    sim.apply(Command::NewPark { name: "W".into(), difficulty, climate });
    sim
}

#[test]
fn a_week_is_forty_ticks_and_pause_stops_them() {
    let mut sim = start(Climate::Arid, Difficulty::Hard);
    assert_eq!(sim.view().money, Money(5_000));
    assert_eq!(sim.view().calendar.step, START_STEP);
    for _ in 0..TICKS_PER_WEEK - 1 {
        assert_eq!(sim.tick(), Vec::<Event>::new());
    }
    assert_eq!(sim.tick(), [Event::DateChanged(Calendar { step: START_STEP + 1 })]);
    sim.apply(Command::SetPaused(true));
    for _ in 0..100 {
        sim.tick();
    }
    assert_eq!(sim.view().calendar.step, START_STEP + 1);
    assert!(Sim::new(tables(), 1).tick().is_empty(), "no park, no clock");
}

#[test]
fn climate_events_follow_continental_cool() {
    let mut sim = start(Climate::ContinentalCool, Difficulty::Easy);
    let mut seen = Vec::new();
    for _ in 0..49 {
        for e in week(&mut sim) {
            match e {
                Event::VegetationChanged(v) => seen.push((sim.view().calendar.step, v)),
                // Mail and Rizzo's peeks come at the evaluations (3G: the old trajectory
                // happened to bring no mail).
                Event::ColdLevelChanged(_)
                | Event::DateChanged(_)
                | Event::YearEnd(_)
                | Event::MoneyChanged(_)
                | Event::MailArrived(_)
                | Event::RizzoPeek { .. } => {}
                other => panic!("unexpected {other:?}"),
            }
        }
    }
    // Each step's look shows with that step's date: autumn at t = 30 (Aug week 2), winter at
    // 35 (Sep week 3), green at 17 (R1 verify item 10; the M4 comparison, difference B).
    assert_eq!(
        seen,
        [(30, Vegetation::Autumn), (35, Vegetation::Winter), (48 + 17, Vegetation::Green)]
    );
    assert_eq!(sim.view().temperature, Climate::ContinentalCool.temperature(48 + 17 + 1));
}

#[test]
fn the_climate_update_runs_at_the_start_of_each_week() {
    // A new park has its first climate update at once: Mountain (20 … 120) is still bare at
    // t = 17 (T = 90), though without snow.
    let mut sim = Sim::new(tables(), 3);
    let ev = sim.apply(Command::NewPark {
        name: "W".into(),
        difficulty: Difficulty::Easy,
        climate: Climate::Mountain,
    });
    assert_eq!(ev, [Event::ParkStarted, Event::VegetationChanged(Vegetation::Winter)]);
    assert_eq!(sim.view().temperature, 90);
    // At the week's end, the date changes and then the new week's climate update runs, so the
    // state always matches the step on screen.
    for _ in 0..60 {
        week(&mut sim);
        let v = sim.view();
        let t = v.calendar.t();
        let temperature = Climate::Mountain.temperature(t);
        assert_eq!(v.temperature, temperature, "t = {t}");
        assert_eq!(v.vegetation, Vegetation::for_temperature(t, temperature), "t = {t}");
        assert_eq!(v.cold_level, crate::cold_level(temperature), "t = {t}");
    }
    // The year-end comes before January's first climate update.
    let mut sim = start(Climate::ContinentalCool, Difficulty::Easy);
    while sim.view().calendar.step < 47 {
        week(&mut sim);
    }
    // January's cold level equals December's here; a stale one makes the update visible.
    sim.view_mut().cold_level = 0;
    let ev = week(&mut sim);
    let kinds: Vec<_> = ev
        .iter()
        .map(|e| match e {
            Event::DateChanged(_) => "date",
            Event::YearEnd(_) => "year-end",
            Event::MoneyChanged(_) => "money",
            Event::ColdLevelChanged(_) => "cold",
            other => panic!("unexpected {other:?}"),
        })
        .collect();
    assert_eq!(kinds, ["date", "year-end", "money", "cold"]);
}

#[test]
fn year_end_runs_when_the_step_reaches_a_multiple_of_48() {
    let mut sim = start(Climate::Tropical, Difficulty::Easy);
    placed_id(&place(&mut sim, ELM, tile(4, 4)));
    for x in 0..3 {
        sim.view_mut().insert_creature(Creature {
            object_type: ObjectType::VISITOR,
            tile: tile(x, 0),
            progress: PROGRESS_CENTRE,
            motion: Motion::Walking(crate::Dir::Se),
            colours: None,
        });
    }
    let mut events = Vec::new();
    while sim.view().calendar.step < 48 {
        events = week(&mut sim);
    }
    let budget = Budget {
        balance_last_year: Money(14_950),
        tax_revenue: Money(5_000),
        park_revenue: Money(30),
        ..Budget::default()
    };
    assert_eq!(
        events,
        [
            Event::DateChanged(Calendar { step: 48 }),
            Event::YearEnd(budget),
            Event::MoneyChanged(Money(14_950 + 5_030))
        ]
    );
    assert_eq!(sim.view().budget, budget);
}

type Log = Arc<Mutex<Vec<(Phase, Option<ObjectType>)>>>;

/// Records every call it gets.
#[derive(Debug, Clone)]
struct Probe {
    log: Log,
}

impl Subsystem for Probe {
    fn name(&self) -> &'static str {
        "probe"
    }
    fn species(&mut self, _: &mut World<'_>, phase: Phase, species: ObjectType) {
        self.log.lock().unwrap().push((phase, Some(species)));
    }
    fn park_wide(&mut self, _: &mut World<'_>, phase: Phase) {
        self.log.lock().unwrap().push((phase, None));
    }
    fn clone_box(&self) -> Box<dyn Subsystem> {
        Box::new(self.clone())
    }
}

#[test]
fn subsystems_run_in_r1_order_with_monthly_gating() {
    let log = Arc::new(Mutex::new(Vec::new()));
    let probe = Probe { log: Arc::clone(&log) };
    let mut sim = Sim { subsystems: vec![Box::new(probe)], ..park() };
    placed_id(&place(&mut sim, ELM, tile(1, 1)));
    placed_id(&place(&mut sim, DEER, tile(2, 2)));
    placed_id(&place(&mut sim, BLUEBELL, tile(3, 3)));
    // Step 17 is week 1 of May: no monthly pass.
    week(&mut sim);
    let phases: Vec<Phase> = log.lock().unwrap().iter().map(|e| e.0).collect();
    let all = 3;
    let mut expected = vec![Phase::A; all];
    expected.extend([Phase::B]); // trees only
    expected.extend(vec![Phase::D; all]);
    expected.extend([Phase::ParkWide1, Phase::ParkWide2]);
    // The final pass visits every type in the table, absent ones included (plants.md §1).
    let types = sim.tables().objects.len();
    expected.extend(vec![Phase::Final; types]);
    assert_eq!(phases, expected);
    let of = |phase| -> std::collections::BTreeSet<_> {
        log.lock().unwrap().iter().filter(|e| e.0 == phase).map(|e| e.1).collect()
    };
    assert_eq!(of(Phase::A).len(), 3, "each present species once");
    assert_eq!(of(Phase::Final).len(), types, "each type once");
    // Steps 18, 19, then 20 (week 0 of June) has the monthly pass. (The squirrel the elm
    // attracted has arrived or been lost by now; keep the species to the three placed.)
    for _ in 0..2 {
        week(&mut sim);
    }
    let squirrels: Vec<_> = sim.view().of_type(SQUIRREL).collect();
    for &id in &squirrels {
        sim.view_mut().remove_creature(id);
    }
    log.lock().unwrap().clear();
    week(&mut sim);
    assert_eq!(sim.view().calendar.step, 21);
    assert_eq!(log.lock().unwrap().iter().filter(|e| e.0 == Phase::C).count(), 3);
}
