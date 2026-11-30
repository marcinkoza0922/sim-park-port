//! The date and money panel (`interface.md`, Date and money; `clock-and-money.md`, Calendar).

use park_platform::Framebuffer;
use park_sim::{Calendar, Money, Season};

use super::layout::ParkLayout;
use crate::common::Common;
use crate::text::FontId;
use crate::ui::{HAlign, Label, Rect, VAlign, colour};

pub const PANEL: u32 = 64;
const MONTHS: [&str; 12] =
    ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// "May '00": the short month and the year with at least two digits.
pub fn date_text(calendar: Calendar) -> String {
    let month = MONTHS.get(usize::try_from(calendar.month()).unwrap_or(0)).unwrap_or(&"Jan");
    format!("{month} '{:02}", calendar.year())
}

/// "$-1,250": a dollar sign, a minus if negative, then the amount with thousands commas.
pub fn money_text(money: Money) -> String {
    let digits = money.0.unsigned_abs().to_string();
    let mut out = String::from(if money.0 < 0 { "$-" } else { "$" });
    let len = digits.len();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (len - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The season icon, sprites 60–63.
pub fn season_sprite(season: Season) -> u32 {
    match season {
        Season::Spring => 60,
        Season::Summer => 61,
        Season::Autumn => 62,
        Season::Winter => 63,
    }
}

/// Draws the panel, the season icon and the two lines.
pub fn draw(fb: &mut Framebuffer, c: &Common, layout: &ParkLayout) {
    let view = c.sim.view();
    let panel = layout.panel();
    c.sprite(fb, PANEL, panel.x, panel.y);
    let (sx, sy) = layout.season();
    c.sprite(fb, season_sprite(view.calendar.season()), sx, sy);
    let [date, money] = boxes(panel, sx);
    for (rect, text) in [(date, date_text(view.calendar)), (money, money_text(view.money))] {
        Label::centred(rect, &text, FontId::A, colour::PANEL_TEXT)
            .plain()
            .align(HAlign::Right, VAlign::Centre)
            .draw(fb, &c.fonts);
    }
}

/// The date and money label boxes (`interface.md`, Date and money, R12): from the season
/// icon's right edge to the panel's right edge − 2, split at the panel's middle row, the date
/// from the panel's top + 2 and the money to its bottom − 2. On 640 × 480: (39, 10)–(105, 25)
/// and (39, 25)–(105, 41). Each line is right-aligned (its advance ending 2 px inside, at
/// x 103) and centred vertically.
pub fn boxes(panel: Rect, season_x: i32) -> [Rect; 2] {
    let (left, right) = (season_x + 28, panel.right() - 2);
    let middle = (panel.y + panel.bottom()).div_euclid(2);
    let top = panel.y + 2;
    let bottom = panel.bottom() - 2;
    [
        Rect::new(left, top, right - left, middle - top),
        Rect::new(left, middle, right - left, bottom - middle),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(date_text(Calendar { step: 17 }), "May '00");
        assert_eq!(date_text(Calendar { step: 48 }), "Jan '01");
        assert_eq!(date_text(Calendar { step: 47 }), "Dec '00");
        assert_eq!(date_text(Calendar { step: 48 * 100 + 4 }), "Feb '100");
    }

    #[test]
    fn money() {
        assert_eq!(money_text(Money(10_000)), "$10,000");
        assert_eq!(money_text(Money(-1_250)), "$-1,250");
        assert_eq!(money_text(Money(0)), "$0");
        assert_eq!(money_text(Money(999)), "$999");
        assert_eq!(money_text(Money(1_000_000)), "$1,000,000");
        assert_eq!(money_text(Money(i32::MIN)), "$-2,147,483,648");
    }

    #[test]
    fn label_boxes_follow_r12() {
        let layout = ParkLayout::new(Rect::new(0, 0, 640, 480));
        let [date, money] = boxes(layout.panel(), layout.season().0);
        assert_eq!((date.x, date.y, date.right(), date.bottom()), (39, 10, 105, 25));
        assert_eq!((money.x, money.y, money.right(), money.bottom()), (39, 25, 105, 41));
        let fonts = crate::text::Fonts::new();
        let label =
            Label::centred(date, "May '00", FontId::A, 110).align(HAlign::Right, VAlign::Centre);
        let (x, _, _) = label.lines(&fonts)[0];
        assert_eq!(x + fonts.width(FontId::A, "May '00"), 103, "the advance ends at x 103");
    }

    #[test]
    fn season_icons_by_step() {
        let icon = |step| season_sprite(Calendar { step }.season());
        assert_eq!(icon(17), 60, "May is spring");
        assert_eq!(icon(9), 63, "early March is winter");
        assert_eq!(icon(10), 60);
        assert_eq!(icon(22), 61);
        assert_eq!(icon(34), 62);
        assert_eq!(icon(46), 63);
    }
}
