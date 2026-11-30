//! Line usage records (`rizzo.md` §4): per line, how often it was used and its period
//! counter. Park state: saved with the park, cleared by a new park and by opening one.

use std::collections::BTreeMap;

use crate::LoadError;
use crate::save::{Reader, Writer};

/// One line's record, created the first time a pick list reaches the line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Record {
    /// Times the line was chosen.
    pub uses: u8,
    /// *q*: the line is eligible on every *q*-th reach only.
    pub period: u8,
    /// Advanced modulo *q* on every reach while uses remain.
    pub counter: u8,
    /// *u*<sub>max</sub>.
    pub max_uses: u8,
}

/// Every line's record, by clip ID.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Usage {
    records: BTreeMap<u32, Record>,
}

impl Usage {
    /// A pick list reaches `clip`, whose condition (already evaluated, with any draws in it)
    /// is `condition`. Creates the record with these limits if it is new (a record keeps the
    /// limits it was created with). Returns whether the line is chosen: uses remain, the
    /// period counter wrapped to 0, and the condition holds.
    pub fn reach(&mut self, clip: u32, max_uses: u8, period: u8, condition: bool) -> bool {
        let r =
            self.records.entry(clip).or_insert(Record { uses: 0, period, counter: 0, max_uses });
        if r.uses >= r.max_uses {
            return false;
        }
        r.counter = (r.counter + 1) % r.period.max(1);
        if r.counter != 0 || !condition {
            return false;
        }
        r.uses += 1;
        true
    }

    /// [`Self::reach`] for a line used at most once, eligible every time ("once").
    pub fn once(&mut self, clip: u32, condition: bool) -> bool {
        self.reach(clip, 1, 1, condition)
    }

    /// Whether `clip` has been chosen in this park.
    pub fn used(&self, clip: u32) -> bool {
        self.records.get(&clip).is_some_and(|r| r.uses > 0)
    }

    /// Whether `clip` has used up its uses.
    pub fn exhausted(&self, clip: u32) -> bool {
        self.records.get(&clip).is_some_and(|r| r.uses >= r.max_uses)
    }

    #[cfg(test)]
    pub fn get(&self, clip: u32) -> Option<Record> {
        self.records.get(&clip).copied()
    }

    /// The section: count, then per record (by clip) clip u32, uses, period, counter, max
    /// uses (u8 each).
    pub fn save(&self, out: &mut Writer) {
        out.len(self.records.len());
        for (&clip, r) in &self.records {
            out.u32(clip);
            for v in [r.uses, r.period, r.counter, r.max_uses] {
                out.u8(v);
            }
        }
    }

    pub fn load(input: &mut Reader<'_>) -> Result<Self, LoadError> {
        let n = input.len(8)?;
        let mut records = BTreeMap::new();
        for _ in 0..n {
            let clip = input.u32()?;
            let r = Record {
                uses: input.u8()?,
                period: input.u8()?,
                counter: input.u8()?,
                max_uses: input.u8()?,
            };
            if r.period == 0 || r.counter >= r.period {
                return Err(LoadError::Corrupt(format!("rizzo: record of line {clip}")));
            }
            records.insert(clip, r);
        }
        Ok(Self { records })
    }
}
