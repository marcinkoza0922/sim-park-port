//! Tests for original `.PRK` park import (`Sim::import_prk`, `Sim::open_prk`, `Sim::open_any`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use park_assets::GameData;
use park_formats::game_dir::GameDir;
use park_formats::object_table::ObjectTable;
use park_formats::prk::build::{self, Builder};
use park_formats::prk::{ChunkId, Individual as PrkInd, Park, container, species};
use park_sim::{
    Cause, Climate, ColourSet, Command, Difficulty, Dir, DisasterKind, Layers, Level, LoadError,
    MAILBOX_LEN, MERRY_GO_ROUND, Money, Motion, ObjectType, PROGRESS_MAX, RANGER_AWARD,
    RIZZO_AWARD, RangerClass, Screen, Sim, TICKS_PER_WEEK, Tables, Tile, TurnState, UsePhase,
    Vegetation, ViewRect, events,
};

const ELM_SAP: u16 = 1;
const ELM_MATURE: u16 = 3;
const BEARBERRY: u16 = 58;
const BLUEBELL: u16 = 70;
const DEER: u16 = 111;
const BLUE_JAY: u16 = 130;
const PATH: u16 = 173;
const GAZEBO: u16 = 178;
const MERRY: u16 = 181;
const SWINGSET: u16 = 183;
const GARBAGE: u16 = 188;
const DUMP: u16 = 189;
const FIRE_GROUND: u16 = 190;
const KUDZU_GROUND: u16 = 194;
const ALIEN_TILE: u16 = 196;
const RANGER_STATUE: u16 = 203;
const RIZZO_STATUE: u16 = 204;

fn rec_head(id: u16, special: u16, name: &str, cat: u8, ter: u8, price: u16, hp: u8) -> Vec<u8> {
    let mut b = [id.to_le_bytes(), special.to_le_bytes()].concat();
    let [p0, p1] = price.to_le_bytes();
    b.push(u8::try_from(name.len()).unwrap_or(0));
    b.extend_from_slice(name.as_bytes());
    b.extend_from_slice(&[cat, ter, p0, p1, 8, 2, 3, 0, 2, hp]);
    b
}

fn nat(id: u16, special: u16, name: &str, cat: u8, hp: u8, offspring: u16) -> Vec<u8> {
    let mut b = rec_head(id, special, name, cat, 1, 50, hp);
    b.extend_from_slice(&[0x10, 0x08, 0, 2]);
    b.extend_from_slice(&u32::from(offspring).to_le_bytes());
    b.extend_from_slice(&[0, 0, 0, 0, 0, 0x07, 2, 0, 0, 0, 0]);
    let extra = if cat & 0x7F == 1 {
        9
    } else if cat & 0x70 != 0 {
        4
    } else {
        0
    };
    b.resize(b.len() + extra, 0);
    b
}

fn struc(id: u16, special: u16, name: &str, ter: u8, side: u8, ent: (i8, i8)) -> Vec<u8> {
    let mut b = rec_head(id, special, name, 0x08, ter, 200, 10);
    b.extend_from_slice(&[side, 1, ent.0.to_le_bytes()[0], ent.1.to_le_bytes()[0], 0]);
    b
}

#[expect(clippy::unwrap_used, reason = "test helper: synthetic table always parses")]
fn synthetic_tables() -> Tables {
    let mut recs: BTreeMap<u16, Vec<u8>> =
        (1..=RIZZO_STATUE).map(|id| (id, nat(id, 0, "Filler", 0x04, 10, 0))).collect();
    for (id, sp, name, cat, hp, off) in [
        (ELM_SAP, 0, "Am Elm (sap)", 0x01, 40, 0),
        (ELM_MATURE, 0, "American Elm", 0x01, 80, ELM_SAP),
        (BEARBERRY, 0, "Bearberry", 0x02, 30, 0),
        (BLUEBELL, 0, "Bluebell", 0x04, 10, 0),
        (DEER, 0, "Deer", 0x10, 25, 0),
        (BLUE_JAY, 0, "Blue Jay", 0xA0, 10, 0),
        (KUDZU_GROUND, 4, "Kudzu", 0x04, 20, 0),
    ] {
        recs.insert(id, nat(id, sp, name, cat, hp, off));
    }
    for (id, sp, name, ter, side, ent) in [
        (PATH, 1, "Dirt Path", 7, 1, (0, 0)),
        (GAZEBO, 0, "Gazebo", 1, 2, (0, 0)),
        (MERRY, 0, "Merry-Go-Round", 1, 2, (0, 1)),
        (SWINGSET, 0, "Swingset", 1, 2, (0, 1)),
        (GARBAGE, 8, "Garbage", 1, 1, (0, 0)),
        (DUMP, 2, "Garbage Dump", 1, 5, (0, 0)),
        (FIRE_GROUND, 3, "Fire", 1, 1, (0, 0)),
        (ALIEN_TILE, 5, "Alien Tile", 7, 1, (0, 0)),
        (RANGER_STATUE, 9, "Ranger Award", 1, 1, (0, 0)),
        (RIZZO_STATUE, 9, "Rizzo Award", 1, 1, (0, 0)),
    ] {
        recs.insert(id, struc(id, sp, name, ter, side, ent));
    }
    let objects = ObjectTable::parse(recs.values().map(Vec::as_slice)).unwrap();
    let no_card = [ELM_SAP, GARBAGE, DUMP, FIRE_GROUND, KUDZU_GROUND, ALIEN_TILE];
    let art = objects
        .records()
        .iter()
        .map(|r| {
            let card = r.name != "Filler" && !no_card.contains(&r.id);
            (
                ObjectType(r.id),
                park_sim::Art { card, dead: r.category.is_plant(), ..Default::default() },
            )
        })
        .collect();
    Tables::new(objects, art, BTreeMap::new())
}

fn open_default_park(sim: &mut Sim) {
    sim.apply(Command::NewPark {
        name: "Pre".into(),
        difficulty: Difficulty::Easy,
        climate: Climate::Tropical,
    });
}

#[expect(clippy::unwrap_used, reason = "test helper: failing is the point")]
fn load_game_tables() -> Option<Tables> {
    let workspace_copy = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../SIMPARK");
    let dir = GameDir::locate(None).or_else(|_| GameDir::new(workspace_copy)).ok()?;
    Some(Tables::from_game_data(&GameData::load(dir).unwrap()))
}

fn put_bytes(buf: &mut [u8], at: usize, src: &[u8]) {
    if let Some(dst) = buf.get_mut(at..at + src.len()) {
        dst.copy_from_slice(src);
    }
}

fn build_chunks(chunks: &[(ChunkId, Vec<u8>)]) -> Vec<u8> {
    let refs: Vec<(ChunkId, &[u8])> = chunks.iter().map(|(id, b)| (*id, b.as_slice())).collect();
    container::write(build::form_size(&refs), &refs)
}

fn assert_view_invariants(sim: &Sim) {
    let v = sim.view();
    assert!(sim.park_open() && v.cold_level <= 3);
    for t in Tile::all() {
        let ter = v.terrain(t);
        let ok =
            if ter.level == Level::Land { ter.edges == 0 } else { ter.moist && ter.edges < 16 };
        assert!(ok, "terrain {ter:?} at {t:?}");
    }
    for (id, o) in v.objects() {
        assert_eq!(o.tiles().count(), usize::from(o.footprint.max(1)).pow(2), "footprint {id:?}");
        assert!(o.joins <= 0x0F && o.in_use.is_none_or(|u| u.colours.0 < ColourSet::COUNT));
    }
    for (id, c) in v.creatures() {
        let has_ind = sim.individual(id).is_some();
        assert!(c.progress <= PROGRESS_MAX && (c.is_visitor() != has_ind));
        assert!(if c.is_visitor() {
            c.colours.is_some_and(|s| s.0 < ColourSet::COUNT)
        } else {
            c.colours.is_none()
        });
    }
}

fn rich_prk_bytes() -> Vec<u8> {
    let mut b = Builder {
        climate: 7,
        vegetation: 2,
        name: b"Ranger Ada".to_vec(),
        budget: [9_200, 4_000, 310, 800, 150, 200, 350],
        money: 13_610,
        rng_state: 0x00C0_FFEE,
        step: 112,
        flags: 0x02,
        temperature: 58,
        ranger_class: 3,
        difficulty: 2,
        graph: [u32::from(ELM_MATURE), u32::from(DEER), 0, u32::from(BLUE_JAY), 0],
        ..Builder::default()
    };
    let mut terrain = vec![1u8; 128 * 128];
    for (x, y, val) in [(2, 2, 0x09), (5, 5, 0xFA), (6, 5, 0xFC), (20, 20, 0x31), (25, 25, 0x21)] {
        put_bytes(&mut terrain, y * 128 + x, &[val]);
    }
    b.terrain = terrain;
    let dead_flags = PrkInd::FLAG_NOT_PATH | PrkInd::FLAG_DEAD;
    b.individuals = vec![
        PrkInd { age: 12, health: 35, ..PrkInd::new(ELM_SAP, 10, 10) },
        PrkInd { age: 4, health: 18, ..PrkInd::new(BEARBERRY, 11, 10) },
        PrkInd { age: 7, health: 22, state: 0x20, progress: 12, ..PrkInd::new(DEER, 12, 10) },
        PrkInd { age: 3, health: 9, state: 0x05, progress: 30, ..PrkInd::new(BLUE_JAY, 13, 10) },
        PrkInd { state: 0xA0, flags: 0, health: 10, ..PrkInd::new(PATH, 25, 25) },
        PrkInd { state: 2, colour_set: 0, health: 10, ..PrkInd::new(GAZEBO, 20, 20) },
        PrkInd { state: 2, colour_set: 42, health: 10, ..PrkInd::new(SWINGSET, 30, 30) },
        PrkInd { health: 10, ..PrkInd::new(FIRE_GROUND, 40, 40) },
        PrkInd { age: 2, health: 11, ..PrkInd::new(GARBAGE, 42, 40) },
        PrkInd { age: 5, health: 10, ..PrkInd::new(DUMP, 50, 50) },
        PrkInd { age: 6, health: 15, ..PrkInd::new(KUDZU_GROUND, 60, 60) },
        PrkInd { health: 10, ..PrkInd::new(ALIEN_TILE, 62, 60) },
        PrkInd { flags: dead_flags, age: 9, ..PrkInd::new(BLUEBELL, 14, 10) },
    ];
    b.visitors = vec![
        PrkInd { state: 0x10, progress: 12, colour_set: 0, health: 85, ..PrkInd::new(0, 25, 25) },
        PrkInd { state: 0x40, colour_set: 107, age: 14, health: 85, ..PrkInd::new(0, 26, 25) },
    ];

    let mut chunks = b.chunks();
    let graf = chunks.pop();

    let deer_samples: Vec<u16> = (0..50)
        .map(|i| match i {
            20 => 77,
            19 => 66,
            _ => 100 + i,
        })
        .collect();
    let mut nspc = Builder::species_body(u32::from(DEER), 120, &deer_samples);
    put_bytes(&mut nspc, species::HISTORY_OFFSET + 2 * 50 + 2 * 24, &55u16.to_le_bytes());
    for (i, v) in [1.5f32, 2.5, 3.5, 4.5, 5.5].into_iter().enumerate() {
        put_bytes(&mut nspc, 4 + 4 * i, &v.to_bits().to_le_bytes());
    }
    for (i, v) in [1u16, 2, 3, 4, 5, 15].into_iter().enumerate() {
        put_bytes(&mut nspc, 0x1c + 2 * i, &v.to_le_bytes());
    }
    put_bytes(&mut nspc, 0x28, &[0x8D]);
    chunks.push((ChunkId::NSPC, nspc));

    let mut nspc_elm = Builder::species_body(u32::from(ELM_MATURE), 121, &[0, 4, 8]);
    put_bytes(&mut nspc_elm, 0x28, &[0x60]);
    chunks.push((ChunkId::NSPC, nspc_elm));

    let mut eml_old = Builder::email_body(16_002, b"May. '00");
    put_bytes(&mut eml_old, 4, &1u32.to_le_bytes());
    put_bytes(&mut eml_old, 12, &1u32.to_le_bytes());
    let mut eml_del = Builder::email_body(16_093, b"Jun. '00");
    put_bytes(&mut eml_del, 8, &1u32.to_le_bytes());
    let eml_new = Builder::email_body(16_039, b"Dec. '02");
    chunks.extend([(ChunkId::EML, eml_old), (ChunkId::EML, eml_del), (ChunkId::EML, eml_new)]);
    chunks.extend(graf);
    build_chunks(&chunks)
}

#[test]
fn imports_every_chunk_and_preserves_session_semantics() {
    let prk_bytes = rich_prk_bytes();
    let mut sim = Sim::new(synthetic_tables(), 7);
    open_default_park(&mut sim);
    for cmd in [
        Command::Elapsed { ms: 90_000 },
        Command::Identify(ObjectType(BEARBERRY)),
        Command::Cheat("MERRYMERRY".into()),
        Command::SetPaused(true),
        Command::SetNoDisasters(true),
        Command::SetScreen(Screen::Pda),
        Command::SetViewRect(ViewRect { origin: (10, 10), width: 640, height: 480 }),
    ] {
        sim.apply(cmd);
    }
    sim.view_mut().free_units.insert(ObjectType(ELM_MATURE), 9);

    sim.open_any(&prk_bytes).unwrap();
    assert_view_invariants(&sim);

    let v = sim.view();
    let at = |x, y| Tile::new(x, y).unwrap();
    let obj = |x, y| v.object(v.object_at(at(x, y)).unwrap()).unwrap();
    let ot = ObjectType;
    assert_eq!(v.name, "Ranger Ada");
    assert_eq!((v.climate, v.vegetation), (Climate::Mountain, Vegetation::Autumn));
    assert_eq!((v.difficulty, v.ranger_class), (Difficulty::Hard, RangerClass::Wolf));
    assert_eq!((v.calendar.step, v.temperature, v.cold_level), (112, 58, 2));
    assert_eq!(v.money, Money(13_610));
    let bg = v.budget;
    let lines = [
        bg.balance_last_year,
        bg.tax_revenue,
        bg.park_revenue,
        bg.eco_awards,
        bg.plants,
        bg.animals,
        bg.people_stuff,
    ];
    assert_eq!(lines.map(|m| m.0), [9_200, 4_000, 310, 800, 150, 200, 350]);
    assert!(!v.paused && sim.tick_in_week() == 0 && sim.no_disasters() && v.layers == Layers::ALL);

    let ter = |level, edges, moist| park_sim::Terrain { level, edges, moist };
    assert_eq!(v.terrain(at(2, 2)), ter(Level::Land, 0, true));
    assert_eq!(v.terrain(at(5, 5)), ter(Level::Shallow, 0xF, true));
    assert_eq!(v.terrain(at(6, 5)), ter(Level::Deep, 0xF, true));
    for (gx, gy) in [(20, 20), (21, 20), (20, 19), (21, 19)] {
        assert!(sim.is_occupied(at(gx, gy)) && sim.is_developed(at(gx, gy)));
    }
    assert!(sim.is_developed(at(25, 25)) && !sim.is_occupied(at(25, 25)));
    assert_eq!(obj(25, 25).joins, 0xA);
    let gazebo = obj(20, 20).in_use.unwrap();
    let swing = obj(30, 30).in_use.unwrap();
    assert_eq!((gazebo.phase, gazebo.colours), (UsePhase::Using, ColourSet(0)));
    assert_eq!((swing.phase, swing.colours), (UsePhase::Using, ColourSet(42)));
    for kind in DisasterKind::ALL {
        assert!(sim.disaster_in_progress(kind), "{kind:?}");
    }
    let dump_id = v.object_at(at(50, 50)).unwrap();
    assert_eq!((obj(50, 50).footprint, sim.individual(dump_id).unwrap().age), (5, 5));
    let (elm_id, dead_id) = (v.object_at(at(10, 10)).unwrap(), v.object_at(at(14, 10)).unwrap());
    assert!(!obj(10, 10).dead && obj(14, 10).dead);
    assert_eq!(sim.individual(elm_id), Some(park_sim::Individual { health: 35, age: 12 }));
    assert_eq!(sim.individual(dead_id), Some(park_sim::Individual { health: 0, age: 9 }));
    let (deer_id, jay_id) = (v.creatures_on(at(12, 10))[0], v.creatures_on(at(13, 10))[0]);
    let (deer, jay) = (v.creature(deer_id).unwrap(), v.creature(jay_id).unwrap());
    let turn5 = Motion::Turning { state: TurnState::new(5).unwrap(), tick: 0 };
    assert_eq!(
        (deer.motion, deer.progress, jay.motion, jay.progress),
        (Motion::Walking(Dir::Se), 12, turn5, 30)
    );
    assert_eq!(sim.individual(deer_id), Some(park_sim::Individual { health: 22, age: 7 }));
    let vis: Vec<_> = v.of_type(ObjectType::VISITOR).collect();
    assert_eq!(
        (vis.len(), v.creature(vis[0]).unwrap().colours, v.creature(vis[1]).unwrap().colours),
        (2, Some(ColourSet(0)), Some(ColourSet(107)))
    );

    assert_eq!(sim.histories().samples, 121);
    let dh = sim.history(ot(DEER));
    assert_eq!((dh.latest(), dh.ring(0)[1], dh.ring(0)[49], dh.ring(1)[0]), (77, 66, 121, 55));
    let tally = sim.tally(ot(DEER));
    for (cause, run, wk) in [
        (Cause::Climate, 1.5, 1),
        (Cause::Disturbance, 2.5, 2),
        (Cause::Water, 3.5, 3),
        (Cause::Starvation, 4.5, 4),
        (Cause::Predation, 5.5, 5),
    ] {
        assert_eq!((tally.running(cause), tally.weekly(cause)), (run, wk), "{cause:?}");
    }
    assert_eq!(tally.total.to_bits(), 0);
    assert!(sim.is_identified(ot(DEER)) && !sim.is_identified(ot(ELM_MATURE)));

    let msgs = sim.mailbox().messages();
    assert_eq!(msgs.len(), 2);
    let m =
        |i: usize| (msgs[i].entry, msgs[i].read, msgs[i].answered, events::mail_date(msgs[i].date));
    assert_eq!(m(0), (39, false, false, "Dec. '02".into()));
    assert_eq!(m(1), (2, true, true, "May. '00".into()));
    let slots = [Some(ot(ELM_MATURE)), Some(ot(DEER)), None, Some(ot(BLUE_JAY)), None];
    assert_eq!(sim.graph_slots(), slots);

    let s = sim.session();
    assert_eq!((s.ms, s.park_age_ms(), s.idle_ms(), s.screen), (90_000, 0, 0, Screen::Pda));
    assert_eq!((sim.identification_count(), v.free_units.get(&ot(ELM_MATURE))), (2, Some(&9)));
    assert!(!sim.merry_cheat() && sim.disaster_note().is_none());

    let tables = synthetic_tables();
    let spk = sim.save();
    let mut reloaded = Sim::load(tables.clone(), &spk).unwrap();
    let mut opened = Sim::new(tables, 1);
    opened.open_any(&spk).unwrap();
    assert_eq!((reloaded.save(), opened.save()), (spk.clone(), spk));
    for _ in 0..TICKS_PER_WEEK * 100 {
        reloaded.tick();
        opened.tick();
    }
    assert_view_invariants(&reloaded);
    assert_eq!(reloaded.save(), opened.save());
}

#[test]
fn ranger_classes_reapply_unlocks_and_climates_round_trip() {
    let tables = synthetic_tables();
    for (raw, class, rizzo, ranger, merry) in [
        (0u8, RangerClass::Skink, false, false, false),
        (1, RangerClass::Duck, true, false, false),
        (2, RangerClass::Owl, true, true, false),
        (3, RangerClass::Wolf, true, true, true),
        (4, RangerClass::Elk, true, true, true),
    ] {
        let mut sim = Sim::new(tables.clone(), 1);
        open_default_park(&mut sim);
        sim.apply(Command::Cheat("MERRYMERRY".into()));
        let bytes = Builder { ranger_class: raw, money: -250, ..Builder::default() }.build();
        sim.open_prk(&bytes).unwrap();
        assert_eq!((sim.view().ranger_class, sim.view().money), (class, Money(-250)));
        assert!(!sim.merry_cheat());
        let avail = (
            sim.is_available(RIZZO_AWARD),
            sim.is_available(RANGER_AWARD),
            sim.is_available(MERRY_GO_ROUND),
        );
        assert_eq!(avail, (rizzo, ranger, merry));
    }
    let mut sim = Sim::new(tables, 1);
    for (idx, climate) in Climate::ALL.into_iter().enumerate() {
        let bytes = Builder { climate: u8::try_from(idx).unwrap(), ..Builder::default() }.build();
        sim.open_prk(&bytes).unwrap();
        assert_eq!(sim.view().climate, climate);
    }
}

#[test]
fn mailbox_trims_to_nineteen_newest_and_visitor_ages_sync() {
    let emails: Vec<(u32, Vec<u8>)> =
        (0..25u32).map(|i| (16_000 + i, format!("May. '{i:02}").into_bytes())).collect();
    let mut b = Builder {
        emails,
        visitors: vec![PrkInd { colour_set: 12, age: 19, health: 85, ..PrkInd::new(0, 20, 20) }],
        ..Builder::default()
    };
    let mut sim = Sim::new(synthetic_tables(), 1);
    sim.open_prk(&b.build()).unwrap();
    assert_eq!(sim.mailbox().len(), MAILBOX_LEN);
    assert_eq!((sim.mailbox().messages()[0].entry, sim.mailbox().messages()[18].entry), (24, 6));
    b.visitors[0].age = 0;
    let mut sim0 = Sim::new(synthetic_tables(), 1);
    sim0.open_prk(&b.build()).unwrap();
    assert_ne!(sim.save(), sim0.save(), "visitor age synced into visitors subsystem");
}

#[test]
fn rejects_bad_prk_inputs_without_mutating_sim() {
    let mut sim = Sim::new(synthetic_tables(), 1);
    open_default_park(&mut sim);
    let before = sim.state_hash();
    assert_eq!(sim.open_prk(b"NOPE").unwrap_err(), LoadError::BadMagic);
    assert_eq!(sim.open_any(b"NOPE").unwrap_err(), LoadError::BadMagic);
    let edits: [fn(&mut Builder); 12] = [
        |b| (b.width, b.height) = (64, 64),
        |b| b.vegetation = 0,
        |b| b.vegetation = 4,
        |b| b.ranger_class = 5,
        |b| b.individuals = vec![PrkInd::new(999, 10, 10)],
        |b| b.individuals = vec![PrkInd::new(GAZEBO, 20, 20), PrkInd::new(ELM_SAP, 21, 19)],
        |b| b.individuals = vec![PrkInd::new(GAZEBO, 127, 0)],
        |b| {
            b.individuals =
                vec![PrkInd { state: 2, colour_set: 108, ..PrkInd::new(SWINGSET, 20, 20) }];
        },
        |b| b.visitors = vec![PrkInd::new(1, 10, 10)],
        |b| b.visitors = vec![PrkInd { colour_set: 108, ..PrkInd::new(0, 10, 10) }],
        |b| b.emails = vec![(16_999, b"May. '00".to_vec())],
        |b| b.graph = [999, 0, 0, 0, 0],
    ];
    for edit in edits {
        let mut b = Builder::default();
        edit(&mut b);
        assert!(matches!(sim.open_prk(&b.build()), Err(LoadError::Corrupt(_))));
    }
    let mut chunks = Builder::default().chunks();
    let graf = chunks.pop().unwrap();
    let mut bad_nspc = Builder::species_body(u32::from(DEER), 1, &[1]);
    bad_nspc[4..8].copy_from_slice(&f32::NAN.to_bits().to_le_bytes());
    chunks.extend([(ChunkId::NSPC, bad_nspc), graf]);
    assert!(matches!(sim.open_prk(&build_chunks(&chunks)), Err(LoadError::Corrupt(_))));
    assert_eq!(sim.state_hash(), before);
}

#[expect(clippy::unwrap_used, reason = "test helper: failing is the point")]
fn tick_and_round_trip(sim: &mut Sim, tables: &Tables, ticks: u32) {
    assert_view_invariants(sim);
    for _ in 0..ticks {
        sim.tick();
    }
    assert_view_invariants(sim);
    let spk = sim.save();
    let mut round = Sim::new(tables.clone(), 2);
    round.open_any(&spk).unwrap();
    assert_eq!(round.save(), spk);
}

#[test]
fn imports_real_saves_when_simpark_prk_dir_is_set() {
    let (Some(dir), Some(t)) = (std::env::var_os("SIMPARK_PRK_DIR"), load_game_tables()) else {
        return;
    };
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("prk")))
        .collect();
    files.sort();
    for path in &files {
        let mut sim = Sim::new(t.clone(), 1);
        sim.import_prk(&Park::open(path).unwrap()).unwrap();
        tick_and_round_trip(&mut sim, &t, 80);
    }
}

#[test]
fn synthetic_prk_ticks_with_real_game_data() {
    let Some(t) = load_game_tables() else { return };
    let b = Builder {
        climate: 3,
        vegetation: 1,
        name: b"Ranger Real".to_vec(),
        individuals: vec![
            PrkInd { age: 5, health: 40, ..PrkInd::new(ELM_SAP, 40, 40) },
            PrkInd { age: 2, health: 15, ..PrkInd::new(DEER, 42, 40) },
            PrkInd { state: 0x20, flags: 0, health: 10, ..PrkInd::new(PATH, 45, 45) },
            PrkInd { state: 2, colour_set: 17, health: 10, ..PrkInd::new(SWINGSET, 46, 44) },
        ],
        visitors: vec![PrkInd { colour_set: 33, age: 4, health: 85, ..PrkInd::new(0, 45, 45) }],
        species: vec![(u32::from(ELM_SAP), 5, vec![0, 1, 1, 1, 1, 1])],
        emails: vec![(16_093, b"May. '00".to_vec())],
        graph: [u32::from(ELM_MATURE), u32::from(DEER), 0, 0, 0],
        ..Builder::default()
    };
    let mut sim = Sim::new(t.clone(), 1);
    sim.open_any(&b.build()).unwrap();
    tick_and_round_trip(&mut sim, &t, TICKS_PER_WEEK * 52);
}
