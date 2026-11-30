//! Frame selection (`animals.md` §5–§6, `visitors.md` §5–§6) on hand-written definitions.

use park_formats::anim_def::AnimDef;
use park_sim::{
    ColourSet, Creature, Dir, InUse, Motion, ObjectType, PROGRESS_CENTRE, Tile, TurnState, UsePhase,
};

use super::{Anim, CreatureFrame};

/// A definition with `BaseID 0`, so sprite IDs are the frame numbers.
fn anim(body: &str) -> Anim {
    Anim::new(&AnimDef::parse_str(&format!("Animal\nBaseID 0\n{body}")).unwrap())
}

fn at(progress: u8, motion: Motion) -> Creature {
    Creature {
        object_type: ObjectType(101),
        tile: Tile::new(5, 5).unwrap(),
        progress,
        motion,
        colours: None,
    }
}

fn sprite(a: &Anim, progress: u8, motion: Motion) -> u32 {
    match a.creature_frame(&at(progress, motion)) {
        CreatureFrame::Sprite(id) => id,
        CreatureFrame::Still => panic!("still at {progress} {motion:?}"),
    }
}

/// The progress values a walker shows over one tile in `dir`, from leaving a centre to the
/// next centre (`animals.md` §3: SE and SW change tile at once; NE and NW at the end).
fn walk(dir: Dir, speed: u8) -> Vec<u8> {
    let steps = 24 / speed;
    let mut v: Vec<u8> = match dir {
        Dir::Se => (1..=steps).map(|k| k * speed).collect(),
        Dir::Sw => (1..=steps).map(|k| 48 - k * speed).collect(),
        Dir::Ne => (1..steps).map(|k| 24 + k * speed).collect(),
        Dir::Nw => (1..steps).map(|k| 24 - k * speed).collect(),
    };
    if matches!(dir, Dir::Ne | Dir::Nw) {
        v.push(PROGRESS_CENTRE);
    }
    v
}

fn walking_frames(a: &Anim, dir: Dir, speed: u8) -> Vec<u32> {
    walk(dir, speed).into_iter().map(|v| sprite(a, v, Motion::Walking(dir))).collect()
}

fn turning(n: u8, tick: u8) -> Motion {
    Motion::Turning { state: TurnState::new(n).unwrap(), tick }
}

#[test]
fn walking_frames_come_from_progress() {
    // Bighorn Sheep: 8 frames, Speed 4 (R6's worked example). Toward 1..8, Away 11..18.
    let a = anim("Speed 4\nToward 1..8\nAway 11..18\n");
    let toward = [2, 3, 4, 5, 6, 7];
    assert_eq!(walking_frames(&a, Dir::Se, 4), toward, "T[1]…T[6]");
    assert_eq!(walking_frames(&a, Dir::Sw, 4), toward);
    // A[7], A[0], A[1], A[2], A[3], then A[6] at the centre.
    let away = [18, 11, 12, 13, 14, 17];
    assert_eq!(walking_frames(&a, Dir::Ne, 4), away);
    assert_eq!(walking_frames(&a, Dir::Nw, 4), away);
    // Hummingbird: 6 frames at Speed 8 shows only T[1], T[2], T[3].
    let a = anim("Speed 8\nToward 1..6\n");
    assert_eq!(walking_frames(&a, Dir::Se, 8), [2, 3, 4]);
    // The visitor: Speed 3, 8 + 8 frames, the index rising by one per tick.
    let a = anim("Speed 3\nToward 1..8\nAway 9..16\n");
    assert_eq!(walking_frames(&a, Dir::Se, 3), [2, 3, 4, 5, 6, 7, 8, 1]);
    assert_eq!(walking_frames(&a, Dir::Ne, 3), [10, 11, 12, 13, 14, 15, 16, 9]);
    // No Speed: 1.
    assert_eq!(anim("Toward 1..30\n").speed, 1);
}

#[test]
fn walking_mirrors_sw_and_ne() {
    let mirrored: Vec<bool> = Dir::ALL.iter().map(|&d| Motion::Walking(d).mirrored()).collect();
    // NE, SE, SW, NW.
    assert_eq!(mirrored, [true, false, true, false]);
}

#[test]
fn a_missing_walking_list_shows_the_still() {
    // The jumping fish: `Away` only, so walking SE or SW shows the still (which the fish
    // doesn't have: nothing is drawn).
    let a = anim("Speed 2\nAway 1..12\n");
    for dir in [Dir::Se, Dir::Sw] {
        assert_eq!(a.creature_frame(&at(30, Motion::Walking(dir))), CreatureFrame::Still);
    }
    assert_eq!(walking_frames(&a, Dir::Ne, 2)[0], 2, "the fish jump as they move");
    let fish: Vec<u32> = walking_frames(&a, Dir::Nw, 2);
    assert_eq!(fish.len(), 12);
    assert!(fish.windows(2).all(|w| w[0] != w[1]), "a new frame every tick: {fish:?}");
}

#[test]
fn turning_frames_follow_the_state_groups() {
    // 8 entries: m = 2 ticks per turn; groups 0, 1, 2, 3, 3, 0, 1, 2 for states 1–8.
    let a = anim("Toward 1\nAway 2\nTurn 11..18\n");
    let shown: Vec<[u32; 2]> =
        (1..=8).map(|s| [sprite(&a, 24, turning(s, 0)), sprite(&a, 24, turning(s, 1))]).collect();
    assert_eq!(
        shown,
        [[11, 12], [13, 14], [15, 16], [17, 18], [17, 18], [11, 12], [13, 14], [15, 16]]
    );
    // 12 entries: m = 3.
    let a = anim("Toward 1\nAway 2\nTurn 21..32\n");
    for (s, group) in (1..=8).zip([0, 1, 2, 3, 3, 0, 1, 2]) {
        for tick in 0..3 {
            let want = 21 + group * 3 + u32::from(tick);
            assert_eq!(sprite(&a, 24, turning(s, tick)), want, "state {s} tick {tick}");
        }
    }
    // A tick past the turn stays in its group.
    assert_eq!(sprite(&a, 24, turning(1, 7)), 23);
    // States 5–8 are drawn mirrored.
    let mirrored: Vec<bool> = (1..=8).map(|s| turning(s, 0).mirrored()).collect();
    assert_eq!(mirrored, [false, false, false, false, true, true, true, true]);
}

#[test]
fn turning_without_a_turn_list_shows_the_end_direction() {
    // `Toward` for states 1, 2, 6, 7 (ending SE or SW), `Away` for 3, 4, 5, 8.
    let a = anim("Toward 1..8\nAway 9..16\n");
    let shown: Vec<u32> = (1..=8).map(|s| sprite(&a, 24, turning(s, 0))).collect();
    assert_eq!(shown, [1, 1, 9, 9, 9, 1, 1, 9]);
    // An empty end list: the still.
    let a = anim("Away 9..16\n");
    let shown: Vec<CreatureFrame> =
        (1..=8).map(|s| a.creature_frame(&at(24, turning(s, 0)))).collect();
    let (s, f) = (CreatureFrame::Still, CreatureFrame::Sprite(9));
    assert_eq!(shown, [s, s, f, f, f, s, s, f]);
    // A turn entry naming no frame (frame 0 with `BaseID 0`) falls back the same way.
    let a = anim("Toward 1\nAway 2\nTurn 0,0,5,5,6,6,7,7\n");
    assert_eq!(sprite(&a, 24, turning(1, 0)), 1);
    assert_eq!(sprite(&a, 24, turning(6, 1)), 1, "group 0, entry 1");
    assert_eq!(sprite(&a, 24, turning(5, 0)), 7, "group 3 is fine");
    assert_eq!(sprite(&a, 24, turning(2, 1)), 5);
}

#[test]
fn in_use_frames_follow_the_phase() {
    let def = "Building\nBaseID 38850\nAltBase 38850\nToward 1..4\nAway 5..8,8..10,13,14\n\
               Loop 5..8,8..11,11..12\nEntryTile 0,1\n";
    let a = Anim::new(&AnimDef::parse_str(def).unwrap());
    let colours = ColourSet(3);
    let frame = |phase, frame| a.use_frame(InUse { colours, phase, frame });
    assert_eq!(frame(UsePhase::Arriving, 0), Some(38851));
    assert_eq!(frame(UsePhase::Arriving, 3), Some(38854));
    assert_eq!(frame(UsePhase::Arriving, 4), None, "past the end: nothing over the still");
    assert_eq!(frame(UsePhase::Using, 0), Some(38855));
    assert_eq!(frame(UsePhase::Using, 9), Some(38862));
    assert_eq!(frame(UsePhase::Leaving, 8), Some(38864));
    // `Loop 0` (the tent) names sprite 39300, which doesn't exist.
    let tent = Anim::new(
        &AnimDef::parse_str("Building\nBaseID 39300\nToward 1..7\nAway 8..14\nLoop 0\n").unwrap(),
    );
    let using = InUse { colours, phase: UsePhase::Using, frame: 0 };
    assert_eq!(tent.use_frame(using), Some(39300));
    // Without a Loop list there is nothing to show in use.
    let stand = anim("Toward 1..3\nAway 4,5\n");
    assert_eq!(stand.use_frame(using), None);
}

#[test]
fn alt_base_is_an_absolute_sprite_id() {
    // R12: the under-layer is sprite `AltBase` itself, not `BaseID` + `AltBase` nor the
    // first `Toward` frame. (In the data the two values are equal.)
    let def = "Building\nBaseID 38850\nAltBase 777\nToward 1..4\nAway 5..8\nLoop 2..3\n";
    assert_eq!(Anim::new(&AnimDef::parse_str(def).unwrap()).alt_still, Some(777));
    let plain = "Building\nBaseID 38850\nToward 1..4\nAway 5..8\nLoop 2..3\n";
    assert_eq!(Anim::new(&AnimDef::parse_str(plain).unwrap()).alt_still, None);
}
