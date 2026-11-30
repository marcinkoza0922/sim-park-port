//! Pass A: the health update (`plants.md` §2, §7, §11).

use super::*;
use crate::plants::Stats;
use crate::plants::health::{
    Conditions, Losses, cold_loss, crowded, small_plant_week, tolerates, tree_week,
};
use crate::rng::Rng;
use crate::{Cause, Event, Level, Removal};

const DRY: u8 = 1;
const MODERATE: u8 = 2;
const WET: u8 = 4;

fn stats(object_type: ObjectType) -> Stats {
    let tables = tables();
    let mut state = crate::State::new(1);
    let world = World::new(&tables, &mut state);
    Stats::of(&world, object_type).unwrap()
}

/// Warm, tolerated rainfall, not developed, not crowded.
const FINE: Conditions =
    Conditions { temperature: 100, rain_ok: true, developed: false, crowded: false };

#[test]
fn rainfall_is_tolerated_directly_or_one_step_drier_on_moist_ground() {
    // Classes contain the park's class.
    assert!(tolerates(MODERATE, MODERATE, false));
    assert!(tolerates(DRY | WET, WET, false));
    assert!(!tolerates(WET, MODERATE, false));
    // Moist: wet → moderate, moderate → dry.
    assert!(tolerates(WET, MODERATE, true));
    assert!(tolerates(MODERATE, DRY, true));
    assert!(!tolerates(WET, DRY, true), "only one step");
    // A wet park: moisture doesn't help a dry or moderate plant.
    assert!(!tolerates(MODERATE, WET, true));
    assert!(!tolerates(DRY, WET, true));
}

#[test]
fn cold_loss_is_vigor_times_the_gap_over_16_capped_at_vigor() {
    assert_eq!(cold_loss(12, 1), 0, "⌊12/16⌋");
    assert_eq!(cold_loss(12, 4), 3);
    assert_eq!(cold_loss(12, 15), 11);
    assert_eq!(cold_loss(12, 16), 12);
    assert_eq!(cold_loss(12, 60), 12, "capped at v");
    assert_eq!(cold_loss(3, 5), 0);
}

#[test]
fn a_well_tree_gains_vigor_up_to_its_max() {
    let elm = stats(ELM);
    let mut rng = Rng::new(1);
    assert_eq!(tree_week(&elm, 100, FINE, &mut rng), (112, Losses::default()));
    assert_eq!(tree_week(&elm, 245, FINE, &mut rng).0, 250, "clamped");
    assert_eq!(rng, Rng::new(1), "no draws");
}

#[test]
fn a_cold_tree_loses_and_tallies_climate_then_still_takes_water_and_spacing() {
    let elm = stats(ELM); // v 12, cold limit 0
    let mut rng = Rng::new(1);
    let cold = Conditions { temperature: -8, ..FINE };
    let (h, l) = tree_week(&elm, 100, cold, &mut rng);
    assert_eq!((h, l), (94, Losses { climate: 6, ..Losses::default() }));
    // Cold, then spacing: −6, then −12 or −24.
    let (h, _) = tree_week(&elm, 100, Conditions { crowded: true, ..cold }, &mut rng);
    assert!(h == 82 || h == 70, "{h}");
}

#[test]
fn crowding_costs_v_or_2v_with_even_odds_and_is_not_tallied() {
    let elm = stats(ELM);
    let mut rng = Rng::new(5);
    let crowded = Conditions { crowded: true, ..FINE };
    let mut seen = [0u32; 2];
    for _ in 0..400 {
        let (h, l) = tree_week(&elm, 100, crowded, &mut rng);
        assert_eq!(l, Losses::default(), "spacing isn't attributed");
        match h {
            100 => seen[0] += 1, // +12 −12
            88 => seen[1] += 1,  // +12 −24
            other => panic!("{other}"),
        }
    }
    assert!(seen.iter().all(|&n| n > 150), "{seen:?}");
    // At full health the gain is wasted first: −v or −2v.
    let (h, _) = tree_week(&elm, 250, crowded, &mut rng);
    assert!(h == 238 || h == 226);
}

#[test]
fn untolerated_rain_costs_v_plus_rand_v_plus_1_and_replaces_spacing() {
    let elm = stats(ELM);
    let mut rng = Rng::new(9);
    let dry = Conditions { rain_ok: false, crowded: true, ..FINE };
    let mut losses = std::collections::BTreeSet::new();
    for _ in 0..300 {
        let (h, l) = tree_week(&elm, 100, dry, &mut rng);
        let loss = 112 - u32::from(h);
        assert_eq!(l.water, loss, "the whole water loss is tallied");
        assert_eq!((l.climate, l.disturbance), (0, 0));
        losses.insert(loss);
    }
    assert_eq!(losses, (12..=24).collect(), "v … 2v, and no spacing on top");
}

#[test]
fn disturbance_4_on_developed_land_costs_half_vigor() {
    let elm = stats(ELM); // disturbance 4
    let mut rng = Rng::new(1);
    let developed = Conditions { developed: true, ..FINE };
    let (h, l) = tree_week(&elm, 100, developed, &mut rng);
    assert_eq!((h, l.disturbance), (106, 6));
    let bluebell = stats(BLUEBELL); // disturbance 2
    let (h, l) = small_plant_week(&bluebell, 5, developed, &mut rng);
    assert_eq!((h, l), (8, Losses::default()));
}

#[test]
fn weak_small_plants_only_lose_half_vigor() {
    let bearberry = stats(BEARBERRY); // v 3, max 30: weak below 7
    let mut rng = Rng::new(1);
    let (h, l) = small_plant_week(&bearberry, 6, FINE, &mut rng);
    assert_eq!((h, l), (5, Losses::default()), "no gain, untallied");
    let (h, _) = small_plant_week(&bearberry, 7, FINE, &mut rng);
    assert_eq!(h, 10, "7 is not weak");
    // Weak takes precedence over cold and water.
    let bad = Conditions { temperature: -50, rain_ok: false, ..FINE };
    assert_eq!(small_plant_week(&bearberry, 1, bad, &mut rng), (0, Losses::default()));
}

#[test]
fn cold_small_plants_lose_only_the_cold_loss() {
    let ice = stats(ICE_PLANT); // v 3, cold 75
    let mut rng = Rng::new(1);
    let cold = Conditions { temperature: 59, rain_ok: false, developed: true, ..FINE };
    let (h, l) = small_plant_week(&ice, 10, cold, &mut rng);
    assert_eq!((h, l), (7, Losses { climate: 3, ..Losses::default() }));
    let (h, l) = small_plant_week(&ice, 10, Conditions { temperature: 74, ..cold }, &mut rng);
    assert_eq!((h, l.climate), (10, 0), "a 1 °F gap: ⌊3/16⌋ = 0, still no gain");
    assert_eq!(rng, Rng::new(1));
}

#[test]
fn well_small_plants_gain_then_lose_to_water() {
    let bluebell = stats(BLUEBELL); // v 3, max 10
    let mut rng = Rng::new(3);
    assert_eq!(small_plant_week(&bluebell, 5, FINE, &mut rng).0, 8);
    // At full health the gain is wasted before the water loss.
    let dry = Conditions { rain_ok: false, ..FINE };
    for _ in 0..50 {
        let (h, l) = small_plant_week(&bluebell, 10, dry, &mut rng);
        assert_eq!(u32::from(h), 10 - l.water);
        assert!((3..=6).contains(&l.water));
    }
}

#[test]
fn spacing_sees_live_mature_trees_within_two_tiles() {
    let mut sim = park(1);
    let centre = tile(20, 20);
    assert!(!with_world(&mut sim, |w| crowded(w, centre)));
    let pole = plant(&mut sim, ELM_POLE, tile(22, 22));
    assert!(!with_world(&mut sim, |w| crowded(w, centre)), "poles don't crowd");
    let far = plant(&mut sim, ELM, tile(23, 20));
    assert!(!with_world(&mut sim, |w| crowded(w, centre)), "three tiles away");
    let near = plant(&mut sim, COTTONWOOD, tile(18, 22));
    assert!(with_world(&mut sim, |w| crowded(w, centre)), "any species");
    with_world(&mut sim, |w| w.kill(near, Removal::Died));
    assert!(!with_world(&mut sim, |w| crowded(w, centre)), "dead trees don't");
    // A mature tree doesn't crowd itself; the square is clipped at the map edge.
    let corner = plant(&mut sim, ELM, tile(0, 0));
    assert!(!with_world(&mut sim, |w| crowded(w, tile(0, 0))));
    assert!(with_world(&mut sim, |w| crowded(w, tile(1, 2))));
    let _ = (pole, far, corner);
}

#[test]
fn pass_a_crowds_a_sapling_beside_a_mature_tree() {
    let mut sim = park(2);
    sim.view_mut().temperature = 100;
    let alone = plant(&mut sim, ELM_SAPLING, tile(10, 10));
    let crowded = plant(&mut sim, ELM_SAPLING, tile(30, 30));
    plant(&mut sim, ELM, tile(31, 31));
    set_life(&mut sim, alone, 20, 0);
    set_life(&mut sim, crowded, 20, 0);
    run_phase(&mut sim, Phase::A, ELM_SAPLING);
    assert_eq!(life(&sim, alone).health, 23);
    assert!([20, 17].contains(&life(&sim, crowded).health));
}

#[test]
fn moist_land_saves_a_wet_tree_in_a_moderate_park_and_losses_are_tallied() {
    let mut sim = park(4);
    sim.view_mut().temperature = 100;
    let dry = plant(&mut sim, COTTONWOOD, tile(10, 10));
    let wet = plant(&mut sim, COTTONWOOD, tile(40, 40));
    moisten(&mut sim, tile(40, 40));
    for id in [dry, wet] {
        set_life(&mut sim, id, 150, 0);
    }
    run_phase(&mut sim, Phase::A, COTTONWOOD);
    assert_eq!(life(&sim, wet).health, 160);
    let loss = 160 - u32::from(life(&sim, dry).health);
    assert!((10..=20).contains(&loss));
    assert_eq!(sim.tally(COTTONWOOD).weekly(Cause::Water), loss);
}

#[test]
fn sapling_losses_go_to_the_mature_stage() {
    let mut sim = park(4);
    sim.view_mut().temperature = -50; // cold limit 0: a 50° gap, loss v = 3
    let id = plant(&mut sim, ELM_SAPLING, tile(10, 10));
    run_phase(&mut sim, Phase::A, ELM_SAPLING);
    assert_eq!(life(&sim, id).health, 37);
    assert_eq!(sim.tally(ELM).weekly(Cause::Climate), 3);
    assert_eq!(sim.tally(ELM_SAPLING).weekly(Cause::Climate), 0);
}

#[test]
fn a_plant_at_zero_dies_at_once_and_stays_if_it_has_a_dead_image() {
    let mut sim = park(4);
    sim.view_mut().temperature = 0;
    let ice = plant(&mut sim, ICE_PLANT, tile(10, 10));
    set_life(&mut sim, ice, 3, 0);
    let events = with_world(&mut sim, |w| {
        Plants.species(w, Phase::A, ICE_PLANT);
        std::mem::take(&mut w.events)
    });
    assert!(is_dead(&sim, ice));
    assert_eq!(life(&sim, ice).health, 0);
    assert!(events.contains(&Event::PlantDied { id: ice, object_type: ICE_PLANT }));
    assert_eq!(sim.population(ICE_PLANT), 0, "dead plants don't count");
    // A dead plant takes no update.
    sim.view_mut().temperature = 100;
    run_phase(&mut sim, Phase::A, ICE_PLANT);
    assert_eq!(life(&sim, ice).health, 0);
}

#[test]
fn uber_garbage_never_loses_health_at_the_coldest_climate_low() {
    let mut sim = park(4);
    let (low, _) = Climate::Mountain.range();
    sim.view_mut().temperature = low;
    let uber = plant(&mut sim, UBER, tile(12, 10));
    run_phase(&mut sim, Phase::A, UBER);
    assert_eq!(life(&sim, uber).health, 255);
}

#[test]
fn a_plant_without_a_dead_or_winter_image_is_removed() {
    let mut sim = park(4);
    let id = plant(&mut sim, CHARRED, tile(10, 10));
    set_life(&mut sim, id, 0, 0);
    let events = with_world(&mut sim, |w| {
        Plants.species(w, Phase::A, CHARRED);
        std::mem::take(&mut w.events)
    });
    assert!(sim.view().object(id).is_none());
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::Removed { object_type: CHARRED, cause: Removal::Died, .. }
        ))
    );
}

#[test]
fn water_plants_are_moist_and_animals_are_not_plants() {
    let mut sim = park(4);
    sim.view_mut().temperature = 100;
    set_level(&mut sim, tile(10, 10), Level::Shallow);
    let cattail = plant(&mut sim, CATTAIL, tile(10, 10));
    set_life(&mut sim, cattail, 20, 0);
    run_phase(&mut sim, Phase::A, CATTAIL);
    assert_eq!(life(&sim, cattail).health, 24);
    let deer = with_world(&mut sim, |w| w.spawn_creature(DEER, tile(5, 5), OnAdded::Skip)).unwrap();
    set_life(&mut sim, deer, 7, 0);
    run_phase(&mut sim, Phase::A, DEER);
    assert_eq!(life(&sim, deer).health, 7, "not a plant: untouched");
}
