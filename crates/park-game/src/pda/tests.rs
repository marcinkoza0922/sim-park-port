use super::*;
use crate::ui::ltrb;

#[test]
fn frame_and_tabs() {
    let screen = Rect::new(0, 0, 640, 480);
    assert_eq!(Pda::body(screen), ltrb(32, 2, 608, 477));
    assert_eq!(Pda::tab_rect(screen, 0), ltrb(69, 30, 140, 57));
    assert_eq!(Pda::tab_rect(screen, 6).x, 69 + 6 * 71);
    assert_eq!(Pda::tab_at(screen, 98, 44), Some(0));
    assert_eq!(Pda::tab_at(screen, 540, 44), Some(6));
    assert_eq!(Pda::page_rect(screen), ltrb(69, 59, 571, 458));
    assert_eq!(Pda::page_rect(screen), widgets::PAGE);
}

#[test]
fn sub_pages_light_the_park_information_tab() {
    assert_eq!(PageId::Welcome.tab(), None);
    assert_eq!(PageId::Identa.tab(), Some(0));
    assert_eq!(PageId::Song.tab(), Some(6));
    for p in [PageId::Info, PageId::Location, PageId::Census, PageId::Graphs] {
        assert_eq!(p.tab(), Some(5), "{p:?}");
    }
}
