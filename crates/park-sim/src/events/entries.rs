//! What each email entry is (`events.md` §4.4, `clock-and-money.md` Email money and Gifts):
//! hard-coded per entry, independent of the `*`/`?` marker in the text.

use crate::clock::Calendar;
use crate::money::Money;
use crate::object::ObjectType;

/// Email entries 0 … 102 (`COMPUTER.SPD` type 7 group 16000).
pub const ENTRIES: u16 = 103;
/// The Gazebo (178): rentals and gazebo requests.
pub const GAZEBO: ObjectType = crate::visitors::GAZEBO;
/// The Deer (111) the Deer Hunter's club brings instead of visitors.
pub const DEER: ObjectType = ObjectType(111);
/// Free units a gift sets (the marsh gift, never sent, sets 0).
pub const GIFT_UNITS: u16 = 40;

/// A gazebo rental's terms (entries 0–8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RentalTerms {
    /// [`ObjectType::VISITOR`], or Deer for entry 4.
    pub individual: ObjectType,
    pub count: u32,
    /// Paid into Eco Awards once everyone is placed.
    pub fee: Money,
    /// Queued for the next Gazebo drawn in use (`events.md` §4.5).
    pub sound: u32,
}

/// What Yes does (`events.md` §4.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Accept {
    Rental(RentalTerms),
    /// Sets the type's free units (doesn't add).
    Gift {
        species: ObjectType,
        units: u16,
    },
    /// Entry 72: a fee into Park Revenue.
    Camping(Money),
    /// Entry 42 "Volunteers".
    Nothing,
}

/// Whether a message with this entry asks Yes/No: the rentals 0–8, the gifts 36, 38, 39, 41,
/// 44 and 63, the volunteers 42 and the camping permit 72.
pub fn asks(entry: u16) -> bool {
    accept_of(entry).is_some()
}

/// The terms of rental entry `entry` (0–8).
pub fn rental_terms(entry: u16) -> Option<RentalTerms> {
    let (count, fee, sound) = match entry {
        0 => (8, 200, 20_081),
        1 => (16, 500, 20_079),
        2 => (13, 300, 20_082),
        3 => (4, 300, 20_078),
        4 => (40, 400, 21_111),
        5 => (40, 800, 20_077),
        6 => (32, 500, 20_080),
        7 => (100, 2_000, 20_080),
        8 => (8, 200, 20_083),
        _ => return None,
    };
    let individual = if entry == 4 { DEER } else { ObjectType::VISITOR };
    Some(RentalTerms { individual, count, fee: Money(fee), sound })
}

/// What Yes does on `entry`; `None` for entries without Yes/No.
pub fn accept_of(entry: u16) -> Option<Accept> {
    let gift = |species: u16, units| Some(Accept::Gift { species: ObjectType(species), units });
    match entry {
        0..=8 => rental_terms(entry).map(Accept::Rental),
        36 => gift(48, GIFT_UNITS),
        38 => gift(115, GIFT_UNITS),
        39 => gift(6, GIFT_UNITS),
        41 => gift(39, GIFT_UNITS),
        44 => gift(96, GIFT_UNITS),
        63 => gift(95, 0),
        42 => Some(Accept::Nothing),
        72 => Some(Accept::Camping(Money(80))),
        _ => None,
    }
}

/// The money an entry pays into Eco Awards the first time it is read and closed: the
/// promotions (24–33, of which 24, 25 and 28 are never sent) and 85–87.
pub fn read_pay(entry: u16) -> Option<Money> {
    let amount = match entry {
        24 | 25 | 87 => 1_000,
        26 | 27 | 85 => 2_500,
        28 | 29 => 5_000,
        30 | 31 => 10_000,
        32 | 33 => 25_000,
        86 => 500,
        _ => return None,
    };
    Some(Money(amount))
}

const MONTHS: [&str; 12] =
    ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// A message's date text (`events.md` §4.1, `clock-and-money.md`): the short month name, a
/// dot, a space, an apostrophe and the year as `%02d`, e.g. `May. '00`, `Jan. '100`.
pub fn mail_date(date: Calendar) -> String {
    let month = usize::try_from(date.month()).ok().and_then(|m| MONTHS.get(m)).unwrap_or(&"Jan");
    format!("{month}. '{:02}", date.year())
}
