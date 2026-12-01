//! The card strip (`interface.md`, Card strip): a category's buyable cards, 10 to a page,
//! with page arrows, frames by rating and a selected card remembered per category.

use std::collections::BTreeMap;

use park_formats::object_table::Category;
use park_sim::{Card, ObjectType, Rating};

/// Sprite of the inactive arrow pair, page up and page down.
pub const ARROWS_INACTIVE: u32 = 24;
pub const ARROW_UP: u32 = 25;
pub const ARROW_DOWN: u32 = 26;
/// Card picture = 8000 + object type.
pub const CARD_PICTURE_BASE: u32 = 8000;

/// The frame drawn over a card: 3100 green (good), 3101 yellow (fair), 3102 red (poor).
pub fn frame_sprite(rating: Rating) -> u32 {
    match rating {
        Rating::Good => 3100,
        Rating::Fair => 3101,
        Rating::Poor => 3102,
    }
}

/// The card tooltip: "name ($price)".
pub fn caption(name: &str, card: &Card) -> String {
    format!("{name} (${})", card.price.0)
}

/// Page and selected card, remembered per category for the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Memory {
    pub page: usize,
    /// Index into the category's card list.
    pub selected: usize,
}

/// The open strip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Strip {
    pub category: Category,
    pub cards: Vec<Card>,
    pub per_page: usize,
    pub page: usize,
    pub selected: usize,
}

impl Strip {
    pub fn new(category: Category, cards: Vec<Card>, per_page: usize, memory: Memory) -> Self {
        let mut s = Self { category, cards, per_page: per_page.max(1), page: 0, selected: 0 };
        s.page = memory.page.min(s.pages() - 1);
        s.selected = memory.selected.min(s.cards.len().saturating_sub(1));
        s
    }

    pub fn memory(&self) -> Memory {
        Memory { page: self.page, selected: self.selected }
    }

    /// Updates the page size after the park view is resized, keeping the page index valid.
    pub fn set_per_page(&mut self, per_page: usize) {
        self.per_page = per_page.max(1);
        self.page = self.page.min(self.pages() - 1);
    }

    /// Number of pages, at least 1.
    pub fn pages(&self) -> usize {
        self.cards.len().div_ceil(self.per_page).max(1)
    }

    /// The cards on the current page.
    pub fn page_cards(&self) -> &[Card] {
        let start = self.page * self.per_page;
        let end = (start + self.per_page).min(self.cards.len());
        self.cards.get(start..end).unwrap_or(&[])
    }

    pub fn can_page_up(&self) -> bool {
        self.page > 0
    }

    pub fn can_page_down(&self) -> bool {
        self.page + 1 < self.pages()
    }

    /// Moves one page; false if there was none that way.
    pub fn turn(&mut self, down: bool) -> bool {
        if down && self.can_page_down() {
            self.page += 1;
            true
        } else if !down && self.can_page_up() {
            self.page -= 1;
            true
        } else {
            false
        }
    }

    /// Selects slot `slot` of the current page; false if the slot is empty.
    pub fn select_slot(&mut self, slot: usize) -> bool {
        let i = self.page * self.per_page + slot;
        if slot < self.per_page && i < self.cards.len() {
            self.selected = i;
            true
        } else {
            false
        }
    }

    /// The selected card's slot on the current page, if it's on it.
    pub fn selected_slot(&self) -> Option<usize> {
        let start = self.page * self.per_page;
        (start..start + self.per_page).contains(&self.selected).then(|| self.selected - start)
    }

    pub fn selected_card(&self) -> Option<&Card> {
        self.cards.get(self.selected)
    }

    /// The types on the current page, for `Command::CardsShown`.
    pub fn shown_types(&self) -> Vec<ObjectType> {
        self.page_cards().iter().map(|c| c.object_type).collect()
    }
}

/// Per-category memory for the session.
pub type Memories = BTreeMap<Category, Memory>;

#[cfg(test)]
mod tests {
    use park_sim::Money;

    use super::*;

    fn cards(n: u16) -> Vec<Card> {
        (1..=n)
            .map(|t| Card {
                object_type: ObjectType(t),
                category: Category::Tree,
                price: Money(50),
                rating: Rating::Good,
            })
            .collect()
    }

    #[test]
    fn paging() {
        let mut s = Strip::new(Category::Tree, cards(23), 10, Memory::default());
        assert_eq!(s.pages(), 3);
        assert_eq!(s.page_cards().len(), 10);
        assert!(!s.can_page_up() && s.can_page_down());
        assert!(s.turn(true) && s.turn(true));
        assert!(!s.turn(true));
        assert_eq!(s.page_cards().len(), 3);
        assert_eq!(s.shown_types(), [ObjectType(21), ObjectType(22), ObjectType(23)]);
        assert!(s.can_page_up() && !s.can_page_down());
        assert!(!s.select_slot(3), "empty slot");
        assert!(s.select_slot(2));
        assert_eq!(s.selected_card().map(|c| c.object_type), Some(ObjectType(23)));
        assert_eq!(s.selected_slot(), Some(2));
        s.turn(false);
        assert_eq!(s.selected_slot(), None);
        let again = Strip::new(Category::Tree, cards(23), 10, s.memory());
        assert_eq!((again.page, again.selected), (1, 22));
    }

    #[test]
    fn empty_and_shrunken_lists() {
        let s = Strip::new(Category::Tree, Vec::new(), 10, Memory { page: 4, selected: 9 });
        assert_eq!((s.pages(), s.page, s.selected), (1, 0, 0));
        assert!(s.page_cards().is_empty() && s.selected_card().is_none());
        let s = Strip::new(Category::Tree, cards(5), 10, Memory { page: 2, selected: 8 });
        assert_eq!((s.page, s.selected), (0, 4));
    }

    #[test]
    fn frames_and_captions() {
        assert_eq!(frame_sprite(Rating::Good), 3100);
        assert_eq!(frame_sprite(Rating::Fair), 3101);
        assert_eq!(frame_sprite(Rating::Poor), 3102);
        let card = Card {
            object_type: ObjectType(2),
            category: Category::Tree,
            price: Money(0),
            rating: Rating::Fair,
        };
        assert_eq!(caption("American Elm", &card), "American Elm ($0)");
    }
}
