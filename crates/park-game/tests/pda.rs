//! A headless run through every PDA page with the player's files: the pages open from their
//! tabs and sub-page buttons, the main controls do what `pda.md` says, with its sounds.
//! Skipped when no game directory is found (`$SIMPARK_DIR`, or `SIMPARK/` at the workspace
//! root).

use std::path::Path;
use std::sync::Arc;

use park_assets::GameData;
use park_formats::game_dir::GameDir;
use park_game::common::{Common, Options};
use park_game::headless::Headless;
use park_game::park::{Overlay, ParkScreen};
use park_game::pda::{PageId, Pda};
use park_game::screen::Screen;
use park_game::shell::Shell;
use park_platform::Size;
use park_sim::{Climate, Command, ObjectType, Tile};

#[expect(clippy::expect_used, reason = "test helper: failing is the point")]
fn data() -> Option<Arc<GameData>> {
    let workspace_copy = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../SIMPARK");
    let dir = GameDir::locate(None).or_else(|_| GameDir::new(workspace_copy)).ok()?;
    Some(Arc::new(GameData::load(dir).expect("game data loads")))
}

#[expect(clippy::panic, reason = "test helper: failing is the point")]
fn park(h: &Headless) -> &ParkScreen {
    match &h.shell.screen {
        Screen::Park(p) => p,
        other => panic!("expected the park view, got {}", other.name()),
    }
}

#[expect(clippy::expect_used, reason = "test helper: failing is the point")]
fn pda(h: &Headless) -> &Pda {
    park(h).pda.as_ref().expect("the PDA is open")
}

fn page(h: &Headless) -> PageId {
    pda(h).page()
}

/// Sounds started since `from`.
fn sounds_since(h: &Headless, from: usize) -> Vec<u32> {
    h.shell.common.sounds.log().get(from..).unwrap_or_default().to_vec()
}

/// Into the park view (Easy, Semi-Arid), then a few Alders and Armadillos planted by
/// command and a week run, so Identa-Species and the census have something.
fn start(data: Arc<GameData>) -> Headless {
    let options = Options { seed: Some(1), ..Options::default() };
    let mut h = Headless::new(Shell::new(Common::new(data, None, options)), Size::DEFAULT);
    h.sleep(4_000);
    h.click(212, 185, 40);
    h.type_text("Tess");
    h.click(512, 388, 40);
    h.click(512, 388, 40);
    h.click(515, 385, 40);
    assert_eq!(h.shell.screen.name(), "park");
    let c = &mut h.shell.common;
    c.apply(Command::Cheat("WARBUCKS".into()));
    for (t, x) in [(51u16, 60), (101, 64)] {
        for tile in (60..70).filter_map(|y| Tile::new(x, y)) {
            c.apply(Command::Place { object_type: ObjectType(t), tile });
        }
    }
    // A week passes: the PDA reads the weekly population sample.
    h.sleep(6_000);
    h
}

#[test]
fn every_page_opens_and_works() {
    let Some(data) = data() else {
        eprintln!("skipped: no SimPark files found");
        return;
    };
    let mut h = start(data);
    // The Computer button opens the welcome page the first time.
    h.click(608, 332, 40);
    assert!(matches!(park(&h).overlay, Overlay::Pda));
    assert_eq!(page(&h), PageId::Welcome);
    let tab = |h: &mut Headless, i: i32| h.click(104 + 71 * i, 44, 40);

    // Identa-Species: a species is picked; a right guess identifies it, then the result's
    // book opens its Field Guide page.
    let mark = h.shell.common.sounds.log().len();
    tab(&mut h, 0);
    assert_eq!(page(&h), PageId::Identa);
    assert_eq!(sounds_since(&h, mark), [20029]);
    let (species, items) = pda(&h).identa().unwrap_or_default();
    let species = species.unwrap_or(ObjectType(0));
    assert!([51, 101].contains(&species.0), "{species:?}");
    if species.0 == 101 {
        h.click(346, 438, 40);
    }
    let (species, items) = match pda(&h).identa() {
        Some((Some(s), i)) => (s, i),
        _ => (species, items),
    };
    let row = items.iter().position(|&t| t == species).unwrap_or(0);
    let wrong = (row + 1) % items.len().max(1);
    let row_y = |r: usize| 81 + 15 * i32::try_from(r).unwrap_or(0) + 7;
    let mark = h.shell.common.sounds.log().len();
    if items.len() > 1 && wrong < 13 {
        h.click(450, row_y(wrong), 40);
        assert_eq!(sounds_since(&h, mark), [20032], "a wrong guess");
        h.click(460, 320, 40);
        assert_eq!(sounds_since(&h, mark), [20032, 20038], "Try Again");
    }
    // Scroll the list until the right row shows, then guess.
    let mut top = 0;
    while row >= top + 13 {
        h.click(556, 270, 40);
        top += 1;
    }
    let mark = h.shell.common.sounds.log().len();
    h.click(450, row_y(row - top), 40);
    assert_eq!(sounds_since(&h, mark), [20031]);
    assert!(h.shell.common.sim.is_identified(species));
    assert_eq!(h.shell.common.sim.identification_count(), 1);
    h.click(460, 320, 40);
    assert_eq!(page(&h), PageId::FieldGuide);

    // Field Guide: next and previous species.
    let mark = h.shell.common.sounds.log().len();
    h.click(545, 390, 40);
    h.click(90, 390, 40);
    assert_eq!(sounds_since(&h, mark), [20041, 20041]);
    tab(&mut h, 2);
    assert_eq!(page(&h), PageId::FieldGuide, "the tab of the page shown does nothing");

    // Species Checklist, Budget.
    tab(&mut h, 1);
    assert_eq!(page(&h), PageId::Checklist);
    tab(&mut h, 4);
    assert_eq!(page(&h), PageId::Budget);

    // Email: the list, built from the sim's mailbox when the page is built. A delivered
    // "Overnight camping" (entry 72, Yes/No) on top: open it, Yes pays $80 into Park Revenue
    // and the buttons go; Back returns to the list.
    let (camping, _) = h.shell.common.sim.deliver_mail(72).unwrap();
    tab(&mut h, 3);
    assert_eq!(page(&h), PageId::Email);
    assert_eq!(h.shell.common.sim.mailbox().messages()[0].id, camping);
    let mark = h.shell.common.sounds.log().len();
    let money = h.shell.common.sim.view().money.0;
    h.click(300, 97, 40);
    assert_eq!(pda(&h).open_message(), Some(camping.0));
    h.click(269, 343, 40);
    assert_eq!(h.shell.common.sim.view().money.0, money + 80);
    assert!(h.shell.common.sim.mailbox().get(camping).is_some_and(|m| m.answered));
    h.click(240, 385, 40);
    assert_eq!(sounds_since(&h, mark), [20042, 20043, 20045]);
    assert_eq!(pda(&h).open_message(), None);
    assert!(h.shell.common.sim.mailbox().get(camping).is_some_and(|m| m.read));

    // Park Information, its sub-pages and their Back buttons.
    tab(&mut h, 5);
    assert_eq!(page(&h), PageId::Info);
    h.click(318, 330, 40);
    assert_eq!(page(&h), PageId::Census);
    h.click(110, 373, 40);
    assert_eq!(page(&h), PageId::Info);
    let mark = h.shell.common.sounds.log().len();
    h.click(170, 330, 40);
    assert_eq!(page(&h), PageId::Graphs);
    assert_eq!(sounds_since(&h, mark), [20047, 20054]);
    // Slot 1: the picker opens; its second row (after "(NONE)") goes in the slot.
    let mark = h.shell.common.sounds.log().len();
    h.click(170, 150, 40);
    h.click(280, 155, 40);
    h.click(348, 378, 40);
    assert_eq!(sounds_since(&h, mark), [20029, 20053, 20054]);
    assert!(h.shell.common.sim.graph_slots()[0].is_some());
    assert_eq!(h.shell.common.pda.years, park_game::pda::Years::Five);
    // The tab rebuilds Park Information from a sub-page.
    tab(&mut h, 5);
    assert_eq!(page(&h), PageId::Info);
    h.click(465, 330, 40);
    assert_eq!(page(&h), PageId::Location);
    let mark = h.shell.common.sounds.log().len();
    h.click(399, 260, 40);
    h.click(524, 373, 40);
    h.click(150, 380, 40);
    h.click(260, 325, 40);
    assert_eq!(sounds_since(&h, mark), [20073, 20065]);
    assert_eq!(page(&h), PageId::Info);
    assert_eq!(h.shell.common.sim.view().climate, Climate::Subtropical);

    // Name That Song: Play deals a round; the right card scores and deals round 2.
    tab(&mut h, 6);
    assert_eq!(page(&h), PageId::Song);
    h.click(318, 358, 40);
    let answer = match pda(&h).song().map(|g| &g.state) {
        Some(park_game::pda::song::State::Round(r)) => r.answer,
        _ => usize::MAX,
    };
    assert!(answer < 3);
    let mark = h.shell.common.sounds.log().len();
    h.click(319, 160, 40);
    let card_x = [191, 320, 448];
    h.click(card_x.get(answer).copied().unwrap_or(0), 270, 40);
    let log = sounds_since(&h, mark);
    assert!(log.first().is_some_and(|&s| s > 21_000) && log.last() == Some(&20031), "{log:?}");
    assert_eq!(pda(&h).song().map(|g| g.scores[0]), Some(6));

    // Outside the body closes the PDA; it reopens on the last page, a fresh set-up.
    h.click(5, 470, 40);
    assert!(park(&h).pda.is_none());
    h.click(608, 332, 40);
    assert_eq!(page(&h), PageId::Song);
    assert_eq!(pda(&h).song().map(|g| &g.state), Some(&park_game::pda::song::State::Setup));

    // The About box from the menu bar: only OK closes it; the sim keeps running.
    h.send(park_game::input::Input::Move(180, 4));
    h.click(180, 9, 40);
    h.click(200, 28, 40);
    assert!(park(&h).about.is_some(), "About SimPark... opened the box");
    let step = h.shell.common.sim.view().calendar.step;
    h.click(400, 200, 40);
    h.sleep(6_000);
    assert!(park(&h).about.is_some(), "a click outside the OK does nothing");
    assert!(h.shell.common.sim.view().calendar.step > step, "the sim kept running");
    h.click(190, 388, 40);
    assert!(park(&h).about.is_none());
    assert!(park(&h).pda.is_some(), "back to the PDA");
}
