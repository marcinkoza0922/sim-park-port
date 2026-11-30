//! Budget (`pda.md` §8): the year's lines from `clock-and-money.md`, labels only, taken when
//! the page is built.

use park_platform::Framebuffer;
use park_sim::{Budget as Lines, Money, STEPS_PER_YEAR};

use super::widgets::{ORIGIN, Text};
use crate::common::Common;
use crate::park::status::money_text;
use crate::ui::{HAlign, Rect, VAlign, colour, ltrb};

const BACKGROUND: u32 = 305;

/// One label: rectangle, text, font, colour, alignment.
type Item = (Rect, String, u8, u8, HAlign, VAlign);

#[derive(Debug)]
pub struct Budget {
    items: Vec<Item>,
}

/// The labels for `year`, the budget lines and the money.
pub fn items(year: u32, b: &Lines, money: Money) -> Vec<Item> {
    use HAlign::{Left, Right};
    use VAlign::Centre;
    let black = colour::BLACK;
    let m = money_text;
    let mut out: Vec<Item> = vec![
        (ltrb(84, 75, 571, 103), format!("Budget For Year {year}"), 7, colour::WHITE, Left, Centre),
        (ltrb(69, 117, 431, 141), "Balance from last year".into(), 6, black, Right, Centre),
        (ltrb(69, 117, 541, 141), m(b.balance_last_year), 6, black, Right, Centre),
        (ltrb(84, 155, 320, 173), "What you've spent".into(), 5, black, Left, Centre),
        (ltrb(335, 155, 541, 173), "What you've earned".into(), 5, black, Left, Centre),
    ];
    let spent = [("Plants", b.plants), ("Animals", b.animals), ("People Stuff", b.people_stuff)];
    let earned = [
        ("Tax Revenue", b.tax_revenue),
        ("Park Revenue", b.park_revenue),
        ("Eco Awards", b.eco_awards),
    ];
    for (x0, x1, lines) in [(84, 305, spent), (335, 541, earned)] {
        for (r, (label, value)) in (0..).zip(lines) {
            let rect = ltrb(x0, 194 + 24 * r, x1, 218 + 24 * r);
            out.push((rect, label.into(), 4, black, Left, Centre));
            out.push((rect, m(value), 4, black, Right, Centre));
        }
    }
    for (rect, label, value) in [
        (ltrb(84, 279, 305, 309), "Total Spent", b.total_spent()),
        (ltrb(335, 279, 541, 309), "Total Earned", b.total_earned()),
    ] {
        out.push((rect, label.into(), 5, black, Left, Centre));
        out.push((rect, m(value), 5, black, Right, Centre));
    }
    let current = ltrb(89, 366, 551, 392);
    out.push((current, "Current Money Available".into(), 7, black, Left, Centre));
    out.push((current, m(money), 7, black, Right, Centre));
    out
}

impl Budget {
    pub fn new(c: &Common) -> Self {
        let v = c.sim.view();
        Self { items: items(v.calendar.step / STEPS_PER_YEAR, &v.budget, v.money) }
    }

    pub fn draw(&self, fb: &mut Framebuffer, c: &Common) {
        c.sprite(fb, BACKGROUND, ORIGIN.0, ORIGIN.1);
        for (rect, text, font, colour, h, v) in &self.items {
            Text::new(*rect, text, *font, *colour).align(*h, *v).draw(fb, &c.fonts);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_and_totals() {
        let b = Lines {
            balance_last_year: Money(-1_250),
            plants: Money(300),
            animals: Money(1_000),
            people_stuff: Money(50),
            tax_revenue: Money(8_000),
            park_revenue: Money(120),
            eco_awards: Money(2_500),
        };
        let items = items(2, &b, Money(12_345));
        let text = |s: &str| items.iter().find(|i| i.1 == s).is_some();
        assert!(text("Budget For Year 2"));
        assert!(text("$-1,250"), "negative: $ then -");
        assert!(text("$1,350") && text("$10,620"), "the totals");
        assert!(text("$12,345"));
        let people = items.iter().find(|i| i.1 == "People Stuff").unwrap();
        assert_eq!(people.0, ltrb(84, 242, 305, 266));
    }
}
