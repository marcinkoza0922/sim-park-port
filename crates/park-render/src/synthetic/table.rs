//! A synthetic object table and animation definitions laid out like the retail ones (type
//! ranges, special kinds, footprints and entrances from `objects.md`), with made-up values.

/// Object types in the synthetic table, 1–207 as in the retail data.
pub const TYPE_COUNT: u16 = 207;

/// (category byte, special kind, footprint, entrance) of type `n`.
pub fn shape(n: u16) -> (u8, u16, u8, (i8, i8)) {
    let structure = |footprint, entrance| (0x08, 0, footprint, entrance);
    match n {
        1..=57 => (0x01, 0, 1, (0, 0)),
        58..=76 => (0x02, 0, 1, (0, 0)),
        77..=100 | 193 => (0x04, 0, 1, (0, 0)),
        101..=129 => (0x10, 0, 1, (0, 0)),
        130..=156 => (if n.is_multiple_of(5) { 0x20 } else { 0xA0 }, 0, 1, (0, 0)),
        157..=172 => (0x40, 0, 1, (0, 0)),
        173 => (0x08, 1, 1, (0, 0)),
        175 => (0x08, 7, 1, (0, 0)),
        177 => structure(2, (0, 1)),
        178 => structure(2, (0, 0)),
        179 => structure(2, (1, -2)),
        180 | 184 | 202 => structure(1, (-1, 0)),
        181 => structure(4, (-1, -2)),
        182 => structure(2, (1, 1)),
        186 => structure(3, (3, -1)),
        187 => structure(1, (1, 0)),
        188 => (0x08, 8, 1, (0, 0)),
        189 => (0x08, 2, 5, (0, 0)),
        190..=192 => (0x08, 3, 1, (0, 0)),
        194 | 195 => (0x04, 4, 1, (0, 0)),
        196 => (0x08, 5, 1, (0, 0)),
        197..=199 => (0x20, 6, 1, (0, 0)),
        200 => (0x40, 6, 1, (0, 0)),
        203 | 204 => (0x08, 9, 1, (0, 0)),
        205 => (0x04, 10, 1, (0, 0)),
        206 | 207 => (0x40, 11, 1, (0, 0)),
        _ => structure(1, (0, 0)),
    }
}

/// The record bytes of type `n` (`docs/formats/object-table.md`).
pub fn record(n: u16) -> Vec<u8> {
    let (category, kind, footprint, (dx, dy)) = shape(n);
    let name = format!("Type {n}");
    let mut out = n.to_le_bytes().to_vec();
    out.extend_from_slice(&kind.to_le_bytes());
    out.push(u8::try_from(name.len()).unwrap_or(0));
    out.extend_from_slice(name.as_bytes());
    // Common: category, terrain (all levels), price, lifespan, vigor, unused, appetite, health.
    out.extend_from_slice(&[category, 7, 50, 0, 0, 1, 3, 0, 1, 20]);
    let natural = [0u8; 19];
    match category & 0x7F {
        0x01 => {
            out.extend_from_slice(&natural);
            out.extend_from_slice(&[0; 9]);
        }
        0x02 | 0x04 => out.extend_from_slice(&natural),
        0x08 => out.extend_from_slice(&[footprint, 1, dx.to_le_bytes()[0], dy.to_le_bytes()[0], 0]),
        _ => {
            out.extend_from_slice(&natural);
            out.extend_from_slice(&[0; 4]);
        }
    }
    out
}

/// An animation definition and the sprite group its frames live in.
#[derive(Debug, Clone, Copy)]
pub struct Def {
    pub object_type: u16,
    pub text: &'static str,
    /// The sprite group holding frames 1… (or 0… with `AltBase`), and how many.
    pub group: u32,
    pub frames: usize,
}

/// The synthetic definitions: a visitor, strip-drawn and simple animals (with 8- and 12-entry
/// `Turn` lists), the path, four kinds of structure use, fires and a jumping fish.
pub const DEFS: [Def; 13] = [
    Def {
        object_type: 0,
        text: "Animal\nBaseID 30000\nSimple 1\nSpeed 3\nToward 1..8\nAway 9..16\n",
        group: 30001,
        frames: 16,
    },
    Def {
        object_type: 101,
        text: "Animal\nBaseID 35050\nSpeed 3\nToward 1..4\nAway 5..8\nTurn 9,9,10,10,11,11,12,12\n",
        group: 35051,
        frames: 12,
    },
    Def {
        object_type: 110,
        text: "Animal\nBaseID 35500\nSpeed 2\nToward 1..3\nAway 4..6\n\
               Turn 7,7,8,9,9,10,11,11,12,13,13,14\n",
        group: 35501,
        frames: 14,
    },
    Def {
        object_type: 130,
        text: "Animal\nBaseID 36500\nSimple 1\nSpeed 2\nToward 1..6\n",
        group: 36501,
        frames: 6,
    },
    Def {
        object_type: 157,
        text: "Animal\nBaseID 37850\nSpeed 4\nToward 1..4\nAway 5..8\n",
        group: 37851,
        frames: 8,
    },
    Def {
        object_type: 173,
        text: "Building ; the path\nBaseID 0\nToward 3060..3075\nAway 38651..38653\n",
        group: 0,
        frames: 0,
    },
    Def {
        object_type: 177,
        text: "Building\nBaseID 38850\nAltBase 38850\nToward 1..2\nAway 3..4\nLoop 5..8\nEntryTile 0,1\n",
        group: 38850,
        frames: 9,
    },
    Def {
        object_type: 178,
        text: "Building\nBaseID 38900\nLLinger 60\nToward 1..4\nAway 1..4\nLoop 1..4\n",
        group: 38901,
        frames: 4,
    },
    Def {
        object_type: 180,
        text: "Building\nBaseID 39000\nToward 1..3\nAway 4,5\nEntryTile -1,0\n",
        group: 39001,
        frames: 5,
    },
    Def {
        object_type: 186,
        text: "Building\nBaseID 39300\nToward 1..2\nAway 3..4\nLoop 0\nEntryTile 3,-1\n",
        group: 39301,
        frames: 4,
    },
    Def {
        object_type: 190,
        text: "Animal\nBaseID 39500\nSpeed 6\nLoop 1..5\n",
        group: 39501,
        frames: 5,
    },
    Def {
        object_type: 192,
        text: "Animal\nBaseID 39600\nSpeed 6\nLoop 1..5\n",
        group: 39601,
        frames: 5,
    },
    Def {
        object_type: 206,
        text: "Animal\nBaseID 40300\nSpeed 2\nAway 1..12\n",
        group: 40301,
        frames: 12,
    },
];
