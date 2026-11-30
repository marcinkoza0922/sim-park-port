//! Bit meanings of the mask fields, and the resource numbering keyed by type number.

/// Bits of [`Common::terrain_mask`](super::Common::terrain_mask): terrain levels.
pub mod terrain {
    pub const LAND: u8 = 0x01;
    pub const SHALLOW: u8 = 0x02;
    pub const DEEP: u8 = 0x04;
}

/// Bits of [`Natural::rainfall_classes`](super::Natural::rainfall_classes).
pub mod rainfall {
    pub const DRY: u8 = 0x01;
    pub const MODERATE: u8 = 0x02;
    pub const WET: u8 = 0x04;
}

/// Food-group bits of [`Natural::food_groups`](super::Natural::food_groups) and
/// [`Animal::diet`](super::Animal::diet). The data doesn't name them; the labels are
/// descriptive, from the members of each group.
pub mod food_group {
    pub const BERRIES: u32 = 1 << 0;
    pub const BIRDS: u32 = 1 << 1;
    pub const BROWSING_DEER: u32 = 1 << 2;
    pub const FRUIT: u32 = 1 << 3;
    pub const FOLIAGE: u32 = 1 << 4;
    pub const LARGE_MAMMALS: u32 = 1 << 5;
    pub const TREE: u32 = 1 << 6;
    pub const MEDIUM_MAMMALS: u32 = 1 << 7;
    pub const NUTS: u32 = 1 << 8;
    pub const REPTILES: u32 = 1 << 9;
    pub const SEEDS: u32 = 1 << 10;
    pub const SMALL_MAMMALS: u32 = 1 << 11;
    pub const WATER_PLANTS: u32 = 1 << 12;
    pub const LEAVES: u32 = 1 << 13;
    pub const GARBAGE: u32 = 1 << 14;
    /// Diet only: a park-wide pool, no object type is in this group.
    pub const INSECTS: u32 = 1 << 15;
    /// Diet only: a park-wide pool, no object type is in this group.
    pub const FISH: u32 = 1 << 16;
}

/// Resource IDs found from a type number *N* (flat IDs: group ID + entry index).
pub mod resource {
    use super::super::ObjectId;

    /// `SIMPARK.SPD` sprite: dead plant image.
    pub fn dead_sprite(n: ObjectId) -> u32 {
        4000 + u32::from(n)
    }

    /// `SIMPARK.SPD` sprite: the normal still image.
    pub fn sprite(n: ObjectId) -> u32 {
        5000 + u32::from(n)
    }

    /// `SIMPARK.SPD` sprite: autumn image.
    pub fn autumn_sprite(n: ObjectId) -> u32 {
        6000 + u32::from(n)
    }

    /// `SIMPARK.SPD` sprite: winter image.
    pub fn winter_sprite(n: ObjectId) -> u32 {
        7000 + u32::from(n)
    }

    /// `SIMPARK.SPD` sprite: the card picture; its presence makes the type buyable.
    pub fn card_sprite(n: ObjectId) -> u32 {
        8000 + u32::from(n)
    }

    /// `SIMPARK.SPD` type 1 group: the animation definition.
    pub fn animation(n: ObjectId) -> u32 {
        30000 + 50 * u32::from(n)
    }

    /// `SOUNDZ.SPD` sound: the species call.
    pub fn species_sound(n: ObjectId) -> u32 {
        21000 + u32::from(n)
    }

    /// `COMPUTER.SPD` type 6 entry: the field-guide page.
    pub fn encyclopedia_page(n: ObjectId) -> u32 {
        13000 + u32::from(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_resources_from_the_type() {
        assert_eq!((resource::sprite(3), resource::card_sprite(3)), (5003, 8003));
        assert_eq!((resource::dead_sprite(19), resource::autumn_sprite(1)), (4019, 6001));
        assert_eq!(resource::winter_sprite(170), 7170);
        assert_eq!((resource::animation(101), resource::animation(207)), (35050, 40350));
        assert_eq!((resource::species_sound(102), resource::encyclopedia_page(3)), (21102, 13003));
        assert_eq!(food_group::FISH, 0x1_0000);
        assert_eq!(terrain::LAND | terrain::SHALLOW | terrain::DEEP, 7);
        assert_eq!(rainfall::WET, 4);
    }
}
