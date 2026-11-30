//! Click plans for the computer screen's menus: Park > Save… with a file name, and the
//! Disasters and Options items. Coordinates are the ones in `screen-tour.md` §6.3 and §8.
//!
//! A plan is a list of [`Step`]s; `ref-driver save` and `ref-driver menu` run it. Each plan
//! starts on the park view (the Computer button opens the computer, whose menu bar shows on
//! opening) unless `in_computer` says the computer is already open, and closes the computer
//! again at the end unless `stay` is set.

use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Result, ensure};

use crate::paths::Layout;

/// One input action of a plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Click(u16, u16),
    Move(u16, u16),
    Type(String),
    Key(&'static str),
    Wait(Duration),
}

/// Where a plan starts and ends.
#[derive(Debug, Clone, Copy, Default)]
pub struct Computer {
    /// The computer is already open (don't press the Computer button).
    pub in_computer: bool,
    /// Leave the computer open afterwards.
    pub stay: bool,
}

/// The Computer button on the park view's right column.
pub const COMPUTER_BUTTON: (u16, u16) = (608, 331);
/// A point outside the computer's frame: a click there closes it.
pub const CLOSE_POINT: (u16, u16) = (10, 400);

/// A menu title of the computer screen and its centre x (all titles at y = 8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Title {
    Park,
    Disasters,
    Options,
}

impl Title {
    const fn x(self) -> u16 {
        match self {
            Self::Park => 18,
            Self::Disasters => 66,
            Self::Options => 129,
        }
    }
}

/// The menu items `ref-driver menu` knows, by their command-line names.
pub const ITEMS: &[(&str, Title, u16)] = &[
    ("fire", Title::Disasters, 31),
    ("kudzu", Title::Disasters, 49),
    ("dump", Title::Disasters, 67),
    ("aliens", Title::Disasters, 85),
    ("no-disasters", Title::Disasters, 112),
    ("pause", Title::Options, 31),
    ("sound-off", Title::Options, 58),
    ("background-off", Title::Options, 76),
    ("rizzo-off", Title::Options, 103),
];

/// y of Park > Save….
const SAVE_ITEM_Y: u16 = 95;

const fn ms(n: u64) -> Step {
    Step::Wait(Duration::from_millis(n))
}

/// Opens the computer (if needed), then pulls down `title` and clicks the item at `item_y`.
fn pick(title: Title, item_y: u16, at: Computer) -> Vec<Step> {
    let mut steps = Vec::new();
    if !at.in_computer {
        steps.extend([Step::Click(COMPUTER_BUTTON.0, COMPUTER_BUTTON.1), ms(1500)]);
    }
    // The menu bar hides until the pointer reaches the top edge, except right after opening.
    steps.extend([
        Step::Move(title.x(), 2),
        ms(300),
        Step::Click(title.x(), 8),
        ms(400),
        Step::Click(title.x() + 10, item_y),
    ]);
    steps
}

fn close(steps: &mut Vec<Step>, at: Computer) {
    if !at.stay {
        steps.extend([Step::Click(CLOSE_POINT.0, CLOSE_POINT.1), ms(1000)]);
    }
}

/// The plan for menu item `name` (one of [`ITEMS`]).
pub fn menu_plan(name: &str, at: Computer) -> Result<Vec<Step>> {
    let Some(&(_, title, y)) = ITEMS.iter().find(|(n, ..)| *n == name) else {
        let names: Vec<&str> = ITEMS.iter().map(|(n, ..)| *n).collect();
        anyhow::bail!("unknown menu item '{name}'; one of: {}", names.join(", "));
    };
    let mut steps = pick(title, y, at);
    steps.push(ms(600));
    close(&mut steps, at);
    Ok(steps)
}

/// Checks a save name: 1–32 ASCII letters, digits, `_` or `-` (so the dialog takes it as typed
/// and the file is `NAME.prk` in the game directory).
pub fn check_name(name: &str) -> Result<()> {
    ensure!(
        !name.is_empty()
            && name.len() <= 32
            && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'),
        "save name '{name}': use 1-32 letters, digits, '_' or '-'"
    );
    Ok(())
}

/// The plan for Park > Save… as `name`.
pub fn save_plan(name: &str, at: Computer) -> Result<Vec<Step>> {
    check_name(name)?;
    let mut steps = pick(Title::Park, SAVE_ITEM_Y, at);
    // The dialog opens with its File name field focused.
    steps.extend([ms(1200), Step::Type(name.to_owned()), Step::Key("Return"), ms(1500)]);
    close(&mut steps, at);
    Ok(steps)
}

/// Where the game writes save `name` (`C:\SIMPARK\NAME.prk`).
pub fn save_path(layout: &Layout, name: &str) -> PathBuf {
    layout.game().join(format!("{name}.prk"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_opens_types_and_closes() {
        let steps = save_plan("O3C-F1_a", Computer::default()).unwrap();
        assert_eq!(steps.first(), Some(&Step::Click(608, 331)));
        assert!(steps.contains(&Step::Click(18, 8)));
        assert!(steps.contains(&Step::Click(28, 95)));
        let typed = steps.iter().position(|s| *s == Step::Type("O3C-F1_a".to_owned())).unwrap();
        assert_eq!(steps[typed + 1], Step::Key("Return"));
        assert_eq!(steps[steps.len() - 2], Step::Click(10, 400));
    }

    #[test]
    fn in_computer_and_stay() {
        let at = Computer { in_computer: true, stay: true };
        let steps = save_plan("x", at).unwrap();
        assert_eq!(steps.first(), Some(&Step::Move(18, 2)));
        assert!(!steps.contains(&Step::Click(608, 331)));
        assert!(!steps.contains(&Step::Click(10, 400)));
    }

    #[test]
    fn names_are_checked() {
        for bad in ["", "a b", "a.prk", "ä", &"x".repeat(33)] {
            save_plan(bad, Computer::default()).unwrap_err();
        }
        check_name(&"x".repeat(32)).unwrap();
    }

    #[test]
    fn menu_items() {
        let steps = menu_plan("fire", Computer::default()).unwrap();
        assert!(steps.contains(&Step::Click(66, 8)));
        assert!(steps.contains(&Step::Click(76, 31)));
        let steps = menu_plan("rizzo-off", Computer::default()).unwrap();
        assert!(steps.contains(&Step::Click(139, 103)));
        let steps = menu_plan("no-disasters", Computer::default()).unwrap();
        assert!(steps.contains(&Step::Click(76, 112)));
        let err = menu_plan("flood", Computer::default()).unwrap_err().to_string();
        assert!(err.contains("aliens"), "{err}");
    }

    #[test]
    fn save_path_is_in_the_game_dir() {
        let layout = Layout { root: PathBuf::from("/r") };
        assert_eq!(save_path(&layout, "P1"), PathBuf::from("/r/prefix/drive_c/SIMPARK/P1.prk"));
    }
}
