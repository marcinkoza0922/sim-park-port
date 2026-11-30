//! Watched screen regions for `sample --region`: each sample counts the pixels of a region that
//! changed since the previous sample, so a long run can log when something appears there
//! (the new-mail flag, a Rizzo peek, a tree changing its sprite) without keeping every
//! screenshot.

use std::str::FromStr;

use anyhow::{Context as _, Error, Result, bail, ensure};

use crate::image::Rgb;

/// A named rectangle in game coordinates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Region {
    pub name: String,
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

impl FromStr for Region {
    type Err = Error;

    /// Parses `name=x,y,w,h`. The name becomes a CSV column, so it may hold letters, digits,
    /// `_` and `-` only.
    fn from_str(spec: &str) -> Result<Self> {
        let (name, rect) = spec.split_once('=').context("expected name=x,y,w,h")?;
        ensure!(
            !name.is_empty()
                && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'),
            "region name {name:?}: use letters, digits, _ and - only"
        );
        let nums = rect
            .split(',')
            .map(|n| n.trim().parse::<usize>().with_context(|| format!("{n:?} in {spec:?}")))
            .collect::<Result<Vec<_>>>()?;
        let [x, y, w, h] = nums[..] else { bail!("{spec:?}: expected four numbers x,y,w,h") };
        ensure!(w > 0 && h > 0, "{spec:?}: width and height must be positive");
        Ok(Self { name: name.to_owned(), x, y, w, h })
    }
}

/// Tracks each region's pixels from one sample to the next.
#[derive(Debug, Default)]
pub struct Watch {
    regions: Vec<Region>,
    previous: Vec<Option<Rgb>>,
}

impl Watch {
    pub fn new(regions: Vec<Region>) -> Self {
        let previous = vec![None; regions.len()];
        Self { regions, previous }
    }

    pub fn regions(&self) -> &[Region] {
        &self.regions
    }

    /// For each region, the number of pixels that differ from the previous call's image
    /// (0 on the first call), in region order.
    pub fn update(&mut self, img: &Rgb) -> Vec<usize> {
        self.regions
            .iter()
            .zip(&mut self.previous)
            .map(|(r, prev)| {
                let crop = img.crop(r.x, r.y, r.w, r.h);
                let changed = prev.as_ref().map_or(0, |p| changed_pixels(p, &crop));
                *prev = Some(crop);
                changed
            })
            .collect()
    }
}

/// Pixels that differ between two crops of the same size (all of them if the sizes differ).
fn changed_pixels(a: &Rgb, b: &Rgb) -> usize {
    if (a.width, a.height) != (b.width, b.height) {
        return b.width * b.height;
    }
    a.data.chunks(3).zip(b.data.chunks(3)).filter(|(p, q)| p != q).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_regions() {
        let r: Region = "mail=10,450,20,16".parse().unwrap();
        assert_eq!(r, Region { name: "mail".into(), x: 10, y: 450, w: 20, h: 16 });
        "mail".parse::<Region>().unwrap_err();
        "m a=1,2,3,4".parse::<Region>().unwrap_err();
        "a=1,2,3".parse::<Region>().unwrap_err();
        "a=1,2,0,4".parse::<Region>().unwrap_err();
        "a=1,2,x,4".parse::<Region>().unwrap_err();
    }

    #[test]
    fn counts_changed_pixels_since_the_previous_sample() {
        let mut watch = Watch::new(vec![
            "a=0,0,2,2".parse().unwrap(),
            "b=2,0,2,2".parse().unwrap(),
        ]);
        let mut img = Rgb::filled(4, 2, [0, 0, 0]);
        assert_eq!(watch.update(&img), [0, 0]);
        img.set(1, 1, [1, 0, 0]);
        img.set(3, 0, [0, 0, 9]);
        img.set(3, 1, [0, 0, 9]);
        assert_eq!(watch.update(&img), [1, 2]);
        assert_eq!(watch.update(&img), [0, 0]);
    }
}
