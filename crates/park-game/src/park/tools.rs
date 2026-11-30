//! Tools, cursor modes and the click rules of the two button columns (`interface.md`, Tool
//! buttons, Category column, Cursor modes; `objects.md`, Tools and cursor).

use park_formats::object_table::Category;

/// The category column's rows, top to bottom.
pub const COLUMN: [Category; 7] = [
    Category::Tree,
    Category::Shrub,
    Category::GrassOrFlower,
    Category::Mammal,
    Category::Bird,
    Category::ReptileOrAmphibian,
    Category::PeopleStuff,
];

/// Category tooltips, in column order.
pub const CATEGORY_NAMES: [&str; 7] = [
    "Trees",
    "Shrubs",
    "Grasses and Flowers",
    "Mammals",
    "Birds",
    "Reptiles and Amphibians",
    "People Stuff",
];

/// The column row of `category`.
pub fn row(category: Category) -> usize {
    COLUMN.iter().position(|&c| c == category).unwrap_or(0)
}

/// The right column, top to bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolButton {
    Net,
    Bulldozer,
    Microphone,
    ParkMap,
    Computer,
}

impl ToolButton {
    pub const ALL: [Self; 5] =
        [Self::Net, Self::Bulldozer, Self::Microphone, Self::ParkMap, Self::Computer];

    /// Sprite 30–34 (also the cursor number of the first three).
    pub fn sprite(self) -> u32 {
        30 + u32::try_from(Self::ALL.iter().position(|&b| b == self).unwrap_or(0)).unwrap_or(0)
    }

    pub fn caption(self) -> &'static str {
        match self {
            Self::Net => "Net",
            Self::Bulldozer => "Bulldozer",
            Self::Microphone => "Microphone",
            Self::ParkMap => "Park Map",
            Self::Computer => "Computer",
        }
    }
}

/// The active tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Net,
    Bulldozer,
    Microphone,
    Category(Category),
}

/// How a held button repeats a tool's action while the pointer moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Repeat {
    /// On every pointer move (Net, Bulldozer).
    EveryMove,
    /// Each time the pointer enters a new tile (plants, People Stuff).
    NewTile,
    /// Once per click (animals, Microphone).
    Never,
}

impl Tool {
    /// The cursor the original sets: the tool's button number (30–32, 50–56).
    pub fn cursor(self) -> u32 {
        match self {
            Self::Net => 30,
            Self::Bulldozer => 31,
            Self::Microphone => 32,
            Self::Category(c) => 50 + u32::try_from(row(c)).unwrap_or(0),
        }
    }

    pub fn repeat(self) -> Repeat {
        match self {
            Self::Net | Self::Bulldozer => Repeat::EveryMove,
            Self::Microphone => Repeat::Never,
            Self::Category(c) if c.is_animal() => Repeat::Never,
            Self::Category(_) => Repeat::NewTile,
        }
    }

    pub fn category(self) -> Option<Category> {
        match self {
            Self::Category(c) => Some(c),
            _ => None,
        }
    }
}

/// Whether a pointer move from tile `last` to `now` (or within the same tile) repeats the
/// action while the button is held.
pub fn repeats(tool: Tool, last: Option<(i32, i32)>, now: (i32, i32)) -> bool {
    match tool.repeat() {
        Repeat::EveryMove => true,
        Repeat::NewTile => last != Some(now),
        Repeat::Never => false,
    }
}

/// What a click on a tool button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolClick {
    /// The tool afterwards.
    pub tool: Option<Tool>,
    pub open_map: bool,
    pub open_pda: bool,
}

/// A tool button click. Clicking the active Net, Bulldozer or Microphone again keeps it; the
/// map and the computer open their windows and drop the tool (observed: the arrow cursor
/// after closing them). Every click closes the card strip (the caller does that).
pub fn click_tool(current: Option<Tool>, button: ToolButton) -> ToolClick {
    let keep = ToolClick { tool: current, open_map: false, open_pda: false };
    match button {
        ToolButton::Net => ToolClick { tool: Some(Tool::Net), ..keep },
        ToolButton::Bulldozer => ToolClick { tool: Some(Tool::Bulldozer), ..keep },
        ToolButton::Microphone => ToolClick { tool: Some(Tool::Microphone), ..keep },
        ToolButton::ParkMap => ToolClick { tool: None, open_map: true, open_pda: false },
        ToolButton::Computer => ToolClick { tool: None, open_map: false, open_pda: true },
    }
}

/// A category button click: re-clicking the active category drops the tool (and the strip
/// closes); otherwise the category becomes the tool (the caller makes it visible and opens
/// its strip).
pub fn click_category(current: Option<Tool>, category: Category) -> Option<Tool> {
    if current == Some(Tool::Category(category)) { None } else { Some(Tool::Category(category)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursors_are_button_numbers() {
        assert_eq!(Tool::Net.cursor(), 30);
        assert_eq!(Tool::Microphone.cursor(), 32);
        assert_eq!(Tool::Category(Category::Tree).cursor(), 50);
        assert_eq!(Tool::Category(Category::Mammal).cursor(), 53);
        assert_eq!(Tool::Category(Category::PeopleStuff).cursor(), 56);
        assert_eq!(ToolButton::Computer.sprite(), 34);
    }

    #[test]
    fn drag_repeat_rules() {
        let tree = Tool::Category(Category::Tree);
        let path = Tool::Category(Category::PeopleStuff);
        let bird = Tool::Category(Category::Bird);
        assert!(repeats(tree, Some((3, 4)), (3, 5)));
        assert!(!repeats(tree, Some((3, 4)), (3, 4)));
        assert!(repeats(path, Some((3, 4)), (4, 4)));
        assert!(repeats(Tool::Bulldozer, Some((3, 4)), (3, 4)), "every move");
        assert!(repeats(Tool::Net, Some((3, 4)), (3, 4)));
        assert!(!repeats(bird, Some((3, 4)), (9, 9)));
        assert!(!repeats(Tool::Microphone, Some((3, 4)), (9, 9)));
    }

    #[test]
    fn re_click_rules() {
        let trees = Some(Tool::Category(Category::Tree));
        assert_eq!(click_category(trees, Category::Tree), None, "re-click drops the tool");
        assert_eq!(click_category(trees, Category::Bird), Some(Tool::Category(Category::Bird)));
        assert_eq!(click_category(None, Category::Tree), trees);
        let net = Some(Tool::Net);
        assert_eq!(click_tool(net, ToolButton::Net).tool, net, "re-click keeps the tool");
        assert_eq!(click_tool(trees, ToolButton::Bulldozer).tool, Some(Tool::Bulldozer));
        let map = click_tool(net, ToolButton::ParkMap);
        assert!(map.open_map && !map.open_pda);
        assert_eq!(map.tool, None, "observed: the arrow cursor after closing the map");
        assert!(click_tool(None, ToolButton::Computer).open_pda);
    }
}
