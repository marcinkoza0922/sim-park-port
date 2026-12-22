use super::build::{self, Builder};
use super::*;

fn park(b: &Builder) -> Park {
    Park::parse(&b.build()).unwrap()
}

#[test]
fn chunk_ids_are_stored_reversed() {
    assert_eq!(ChunkId::MAP.to_disk(), *b" PAM");
    assert_eq!(ChunkId::from_disk(*b"FFIM"), ChunkId::MIFF);
    assert_eq!(ChunkId::EML.to_string(), "EML ");
    assert_eq!(ChunkId([0, b'A', 1, b' ']).to_string(), "\\x00A\\x01 ");
}

#[test]
fn parses_a_minimal_park() {
    let b = Builder::default();
    let data = b.build();
    assert_eq!(&data[..4], b"FFIM");
    assert_eq!(&data[8..12], b"KRAP");
    let p = Park::parse(&data).unwrap();
    // Form size = sum of the four bodies.
    assert_eq!(p.form_size, 116 + 68 + 128 * 128 + 52 + 20);
    assert_eq!(p.info.version, 1);
    assert_eq!((p.map.width, p.map.height), (128, 128));
    assert_eq!(p.map.climate(), Some(Climate::ContinentalWarm));
    assert_eq!(p.map.vegetation, 1);
    assert_eq!(p.map.name(), "Ranger Test");
    assert_eq!(p.stat.money, 10_000);
    assert_eq!(p.stat.budget.park_revenue, 10_000);
    assert_eq!(p.stat.step, 17);
    assert_eq!(p.stat.date(), (0, 4, 1));
    assert_eq!(p.stat.difficulty(), Some(Difficulty::Medium));
    assert!(p.individuals.is_empty() && p.visitors.is_empty() && p.species.is_empty());
    assert_eq!(p.graph, Graph::default());
    assert_eq!(p.to_bytes(), data);
}

#[test]
fn stat_holds_the_ranger_class_after_the_temperature() {
    let b = Builder { temperature: 143, ranger_class: 3, difficulty: 2, ..Builder::default() };
    let stat = b.stat();
    assert_eq!(stat[0x2a..0x2d], [143, 3, 2]);
    let p = park(&b);
    assert_eq!((p.stat.temperature, p.stat.ranger_class), (143, 3));
    assert_eq!(p.stat.ranger_class_name(), Some("Wolf"));
    assert_eq!(p.stat.difficulty(), Some(Difficulty::Hard));
    let odd = park(&Builder { ranger_class: 9, ..Builder::default() });
    assert_eq!(odd.stat.ranger_class_name(), None, "read, not checked");
    assert_eq!(park(&Builder::default()).stat.ranger_class_name(), Some("Skink"));
}

#[test]
fn reads_every_repeated_chunk() {
    let b = Builder {
        individuals: vec![
            Individual { age: 3, health: 40, ..Individual::new(1, 22, 66) },
            Individual { state: 0xa0, flags: 0, health: 10, ..Individual::new(173, 25, 69) },
            Individual { state: 0x30, progress: 24, health: 15, ..Individual::new(101, 42, 106) },
        ],
        visitors: vec![Individual {
            state: 0x40,
            progress: 18,
            colour_set: 51,
            age: 8,
            health: 85,
            ..Individual::new(0, 35, 66)
        }],
        species: vec![(1, 3, vec![0, 5, 6, 7]), (101, 3, vec![0, 0, 1, 1])],
        emails: vec![(16093, b"May. '00".to_vec())],
        graph: [1, 101, 0, 0, 0],
        money: -5,
        ..Builder::default()
    };
    let p = park(&b);
    assert_eq!(p.individuals.len(), 3);
    let path = p.individuals[1];
    assert_eq!((path.kind, path.x, path.y, path.path_joins()), (173, 25, 69, 0xa));
    let animal = p.individuals[2];
    assert_eq!((animal.motion(), animal.progress, animal.health), ((3, 0), 24, 15));
    assert_eq!(p.visitors[0].colour_set, 51);
    assert_eq!(p.species[0].kind, 1);
    assert_eq!(p.species[0].weeks, 3);
    assert_eq!(p.species[0].histories[0].position, 3);
    assert_eq!(p.species[0].weekly(), vec![5, 6, 7]);
    assert_eq!(p.emails[0].entry(), Some(93));
    assert_eq!(p.emails[0].date, "May. '00");
    assert_eq!(p.graph.slots, [1, 101, 0, 0, 0]);
    assert_eq!(p.stat.money, -5);
    assert_eq!(Individual::parse(&path.to_bytes()).unwrap(), path);
}

#[test]
fn weekly_history_unwraps_the_ring() {
    let mut samples: Vec<u16> = (0..50).collect();
    samples[0] = 100;
    let body = Builder::species_body(5, 120, &samples);
    let s = Species::parse(&body).unwrap();
    // 120 weeks: position 20, so the newest sample is slot 20 and the oldest slot 21.
    assert_eq!(s.histories[0].position, 20);
    assert_eq!(s.histories[1].position, 24);
    assert_eq!(s.histories[4].position, 1);
    let weekly = s.weekly();
    assert_eq!(weekly.len(), 50);
    assert_eq!(weekly.first(), Some(&21));
    assert_eq!(weekly.last(), Some(&20));
}

#[test]
fn terrain_bytes_decode() {
    let t = Terrain(0xfa);
    assert_eq!((t.level(), t.moist(), t.edge_mask()), (Some(Level::Shallow), true, Some(0xf)));
    let land = Terrain(0x31);
    assert_eq!(
        (land.level(), land.moist(), land.land_flags()),
        (Some(Level::Land), false, Some(0x30))
    );
    assert_eq!(land.edge_mask(), None);
    assert_eq!(Terrain(0x0c).level(), Some(Level::Deep));
    assert_eq!(Terrain(3).level(), None);
}

#[test]
fn expected_edge_masks_follow_the_row_wrap() {
    let mut b = Builder { width: 4, height: 3, ..Builder::default() };
    // Row 0: land everywhere; row 1: deep at x = 0 (its NW neighbour wraps to (3, 0));
    // row 2: shallow at x = 3.
    b.terrain = vec![1, 1, 1, 1, 0x0c, 1, 1, 1, 1, 1, 1, 0x0a];
    let p = park(&b);
    assert_eq!(p.map.expected_edge_mask(4), Some(0xf));
    assert_eq!(p.map.expected_edge_mask(11), Some(1 | 8));
    assert_eq!(p.map.expected_edge_mask(0), None);
    assert_eq!(p.map.tile(3, 2), Some(Terrain(0x0a)));
    assert_eq!(p.map.tile(4, 0), None);
}

#[test]
fn rejects_malformed_files() {
    let good = Builder::default().build();
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("empty", Vec::new()),
        ("bad magic", [b"MIFF".as_slice(), &good[4..]].concat()),
        ("bad form type", [&good[..8], b"PARK".as_slice(), &good[12..]].concat()),
        ("truncated", good[..good.len() - 1].to_vec()),
    ];
    for (what, data) in cases {
        assert!(Park::parse(&data).is_err(), "{what}");
    }
    let chunks = Builder::default().chunks();
    let rebuild = |chunks: &[(ChunkId, Vec<u8>)]| {
        let refs: Vec<(ChunkId, &[u8])> = chunks.iter().map(|(i, b)| (*i, b.as_slice())).collect();
        container::write(build::form_size(&refs), &refs)
    };
    // Missing, repeated, reordered and unknown chunks.
    let mut missing = chunks.clone();
    missing.remove(2);
    let mut twice = chunks.clone();
    twice.insert(1, twice[0].clone());
    let mut swapped = chunks.clone();
    swapped.swap(1, 2);
    let mut unknown = chunks.clone();
    unknown.insert(3, (ChunkId(*b"XTRA"), vec![1, 2]));
    let mut late_cret = chunks;
    late_cret.push((ChunkId::CRET, vec![0; 20]));
    for (what, c) in [
        ("missing", missing),
        ("twice", twice),
        ("swapped", swapped),
        ("unknown", unknown),
        ("late", late_cret),
    ] {
        assert!(Park::parse(&rebuild(&c)).is_err(), "{what}");
    }
}

#[test]
fn rejects_bad_fields() {
    let bad = [
        Builder { width: 0, ..Builder::default() },
        Builder { height: 129, ..Builder::default() },
        Builder { climate: 9, ..Builder::default() },
        Builder { difficulty: 3, ..Builder::default() },
        Builder { terrain: vec![1, 3], ..Builder::default() },
    ];
    for b in bad {
        assert!(Park::parse(&b.build()).is_err(), "{b:?}");
    }
    Individual::parse(&[0; 19]).unwrap_err();
    assert!(Species::parse(&[0; 516]).is_err(), "zero ring capacities");
    let mut body = Builder::species_body(1, 0, &[]);
    body[0x1a6] = 50; // ring A position = capacity
    Species::parse(&body).unwrap_err();
    assert!(Email::parse(&[b'x'; 48]).is_err(), "no NUL in the date");
    Graph::parse(&[0; 21]).unwrap_err();
}

#[test]
fn email_status_words() {
    let mut body = Builder::email_body(16002, b"Jan. '01");
    let e = Email::parse(&body).unwrap();
    assert!(!e.read() && !e.accepted());
    body[4] = 1;
    body[12] = 1;
    let e = Email::parse(&body).unwrap();
    assert!(e.read() && e.accepted());
    assert_eq!((e.entry(), e.date.as_str()), (Some(2), "Jan. '01"));
}

#[test]
fn parses_retail_padding_rizz_and_legacy_mail_chunks() {
    let b = Builder {
        map_padding: 0x1d3a,
        rizzo_records: vec![(2002, [0, 1, 0, 1]), (2105, [1, 1, 0, 1])],
        emails: vec![(16093, b"May. '00".to_vec())],
        legacy_emails: vec![16046, 16075],
        ..Builder::default()
    };
    let data = b.build();
    let p = Park::parse(&data).unwrap();
    assert_eq!(p.to_bytes(), data);
    assert_eq!(p.rizzo_records.len(), 2);
    assert_eq!(p.rizzo_records[0].line_id, 2002);
    assert_eq!(p.rizzo_records[0].flags, [0, 1, 0, 1]);
    assert_eq!(p.rizzo_records[1].line_id, 2105);
    assert_eq!(p.emails.len(), 3);
    assert_eq!((p.emails[0].entry(), p.emails[0].date.as_str()), (Some(93), "May. '00"));
    assert_eq!((p.emails[1].entry(), p.emails[1].date.as_str()), (Some(46), ""));
    assert_eq!((p.emails[2].entry(), p.emails[2].date.as_str()), (Some(75), ""));

    // Wrong sizes and out-of-order RIZZ / MAIL are still rejected.
    RizzoRecord::parse(&[0; 7]).unwrap_err();
    Email::parse_legacy(&[0; 15]).unwrap_err();
    let mut late_rizz =
        Builder { species: vec![(1, 3, vec![0, 1, 2])], ..Builder::default() }.chunks();
    let graf = late_rizz.pop().unwrap();
    late_rizz.push((ChunkId::RIZZ, Builder::rizz_body(2002, [0, 1, 0, 1])));
    late_rizz.push(graf);
    let refs: Vec<(ChunkId, &[u8])> = late_rizz.iter().map(|(i, d)| (*i, d.as_slice())).collect();
    Park::parse(&container::write(build::form_size(&refs), &refs)).unwrap_err();

    let mut early_mail =
        Builder { species: vec![(1, 3, vec![0, 1, 2])], ..Builder::default() }.chunks();
    early_mail.insert(3, (ChunkId::MAIL, Builder::legacy_email_body(16046)));
    let refs: Vec<(ChunkId, &[u8])> = early_mail.iter().map(|(i, d)| (*i, d.as_slice())).collect();
    Park::parse(&container::write(build::form_size(&refs), &refs)).unwrap_err();
}
