//! The compass: the eye and scrolling by sectors (`interface.md`, Compass; `park-rendering.md`
//! §11).

/// Distance from the centre below which a press is the eye.
pub const EYE_RADIUS: i32 = 12;
/// Distance from the centre at or beyond which a held scroll pauses (2 × 42).
pub const RING_LIMIT: i32 = 84;
/// One step every this many milliseconds while held, one per 125 ms frame (8 a second, as
/// observed by O2 and O3a; the specs' 100 ms is their open question); the first comes on the
/// press.
pub const STEP_MS: u64 = 125;
/// The lit centre eye.
pub const EYE_SPRITE: u32 = 9;

/// A scroll direction, named by where the camera moves on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir8 {
    Right,
    UpRight,
    Up,
    UpLeft,
    Left,
    DownLeft,
    Down,
    DownRight,
}

impl Dir8 {
    /// The view origin's change for one step.
    pub fn step(self) -> (i32, i32) {
        match self {
            Self::Right => (1, -1),
            Self::UpRight => (0, -1),
            Self::Up => (-1, -1),
            Self::UpLeft => (-1, 0),
            Self::Left => (-1, 1),
            Self::DownLeft => (0, 1),
            Self::Down => (1, 1),
            Self::DownRight => (1, 0),
        }
    }

    /// The lit arrow drawn over the compass.
    pub fn arrow(self) -> u32 {
        match self {
            Self::Right => 16,
            Self::UpRight => 17,
            Self::Up => 10,
            Self::UpLeft => 11,
            Self::Left => 12,
            Self::DownLeft => 13,
            Self::Down => 14,
            Self::DownRight => 15,
        }
    }
}

/// What a pointer offset (`dx`, `dy`) from the compass centre (screen coordinates, y down)
/// means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    Eye,
    Ring(Dir8),
    /// 84 px or more away: a held scroll pauses.
    Out,
}

pub fn zone(dx: i32, dy: i32) -> Zone {
    let d2 = i64::from(dx) * i64::from(dx) + i64::from(dy) * i64::from(dy);
    if d2 < i64::from(EYE_RADIUS * EYE_RADIUS) {
        Zone::Eye
    } else if d2 >= i64::from(RING_LIMIT * RING_LIMIT) {
        Zone::Out
    } else {
        Zone::Ring(sector(dx, dy))
    }
}

/// The sector of a pointer offset: boundaries on the lines |dy| = 0.4·|dx| and
/// |dy| = 2.5·|dx|. A point exactly on a boundary belongs to the diagonal sector.
pub fn sector(dx: i32, dy: i32) -> Dir8 {
    let (ax, ay) = (i64::from(dx).abs(), i64::from(dy).abs());
    let up = dy < 0;
    if 5 * ay < 2 * ax {
        if dx > 0 { Dir8::Right } else { Dir8::Left }
    } else if 2 * ay > 5 * ax {
        if up { Dir8::Up } else { Dir8::Down }
    } else {
        match (dx > 0, up) {
            (true, true) => Dir8::UpRight,
            (false, true) => Dir8::UpLeft,
            (false, false) => Dir8::DownLeft,
            (true, false) => Dir8::DownRight,
        }
    }
}

/// The origin after one step in `dir`, or `None` if it would leave
/// −12 ≤ x ≤ W − 9, −2 ≤ y ≤ H + 1 (then the whole step is dropped, even on a diagonal).
pub fn try_step(origin: (i32, i32), dir: Dir8, map: (i32, i32)) -> Option<(i32, i32)> {
    let (sx, sy) = dir.step();
    let (x, y) = (origin.0 + sx, origin.1 + sy);
    ((-12..=map.0 - 9).contains(&x) && (-2..=map.1 + 1).contains(&y)).then_some((x, y))
}

/// A held scroll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scroll {
    /// When the next step is due.
    pub next_at: u64,
    /// The current direction; `None` while the pointer is out of range.
    pub dir: Option<Dir8>,
}

impl Scroll {
    /// Starts a scroll at time `now` with the pointer at (`dx`, `dy`) from the centre.
    pub fn start(now: u64, dx: i32, dy: i32) -> Self {
        let mut s = Self { next_at: now, dir: None };
        s.steer(dx, dy);
        s
    }

    /// The pointer moved.
    pub fn steer(&mut self, dx: i32, dy: i32) {
        self.dir = match zone(dx, dy) {
            Zone::Ring(d) => Some(d),
            Zone::Eye | Zone::Out => None,
        };
    }

    /// Steps due by `now`, applied to `origin` with the limits of a `map`-sized park.
    pub fn advance(&mut self, now: u64, origin: &mut (i32, i32), map: (i32, i32)) {
        while now >= self.next_at {
            if let Some(d) = self.dir
                && let Some(o) = try_step(*origin, d, map)
            {
                *origin = o;
            }
            self.next_at += STEP_MS;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zones_and_sectors() {
        assert_eq!(zone(0, 0), Zone::Eye);
        assert_eq!(zone(11, 0), Zone::Eye);
        assert_eq!(zone(12, 0), Zone::Ring(Dir8::Right));
        assert_eq!(zone(83, 0), Zone::Ring(Dir8::Right));
        assert_eq!(zone(84, 0), Zone::Out);
        assert_eq!(zone(42, 42), Zone::Ring(Dir8::DownRight), "the image corner still steers");
        // ref-driver's click points: north (589, 22), east (617, 50), south (589, 78),
        // west (561, 50) around the centre (589, 50).
        assert_eq!(sector(0, -28), Dir8::Up);
        assert_eq!(sector(28, 0), Dir8::Right);
        assert_eq!(sector(0, 28), Dir8::Down);
        assert_eq!(sector(-28, 0), Dir8::Left);
        assert_eq!(sector(20, -20), Dir8::UpRight);
        assert_eq!(sector(-20, -20), Dir8::UpLeft);
        assert_eq!(sector(-20, 20), Dir8::DownLeft);
        // Around the 0.4 slope (21.8°).
        assert_eq!(sector(50, -19), Dir8::Right);
        assert_eq!(sector(50, -20), Dir8::UpRight);
        // Around the 2.5 slope (68.2°).
        assert_eq!(sector(10, -26), Dir8::Up);
        assert_eq!(sector(10, -25), Dir8::UpRight);
    }

    #[test]
    fn steps_and_arrows_follow_the_table() {
        assert_eq!((Dir8::Up.step(), Dir8::Up.arrow()), ((-1, -1), 10));
        assert_eq!((Dir8::UpLeft.step(), Dir8::UpLeft.arrow()), ((-1, 0), 11));
        assert_eq!((Dir8::Left.step(), Dir8::Left.arrow()), ((-1, 1), 12));
        assert_eq!((Dir8::DownLeft.step(), Dir8::DownLeft.arrow()), ((0, 1), 13));
        assert_eq!((Dir8::Down.step(), Dir8::Down.arrow()), ((1, 1), 14));
        assert_eq!((Dir8::DownRight.step(), Dir8::DownRight.arrow()), ((1, 0), 15));
        assert_eq!((Dir8::Right.step(), Dir8::Right.arrow()), ((1, -1), 16));
        assert_eq!((Dir8::UpRight.step(), Dir8::UpRight.arrow()), ((0, -1), 17));
    }

    #[test]
    fn limits_drop_the_whole_step() {
        let map = (128, 128);
        assert_eq!(try_step((-12, 50), Dir8::UpLeft, map), None);
        assert_eq!(try_step((-11, 50), Dir8::UpLeft, map), Some((-12, 50)));
        assert_eq!(try_step((119, 50), Dir8::DownRight, map), None);
        assert_eq!(try_step((50, -2), Dir8::UpRight, map), None);
        assert_eq!(try_step((50, 129), Dir8::DownLeft, map), None);
        // Up = (−1, −1): blocked when y is at its limit even though x could move.
        assert_eq!(try_step((50, -2), Dir8::Up, map), None);
    }

    #[test]
    fn held_scroll_steps_once_per_frame_from_the_press() {
        let map = (128, 128);
        let mut origin = (60, 60);
        let mut s = Scroll::start(1000, 0, -30);
        s.advance(1000, &mut origin, map);
        assert_eq!(origin, (59, 59), "first step on the press");
        s.advance(1124, &mut origin, map);
        assert_eq!(origin, (59, 59));
        s.advance(1375, &mut origin, map);
        assert_eq!(origin, (56, 56));
        s.steer(0, 5);
        s.advance(1625, &mut origin, map);
        assert_eq!(origin, (56, 56), "paused in the eye");
        s.steer(30, 0);
        s.advance(1750, &mut origin, map);
        assert_eq!(origin, (57, 55));
    }

    #[test]
    fn a_held_second_is_eight_steps() {
        // O2 and O3a: 8 steps in a 1000 ms hold, 4 in 500 ms, 16 in 2000 ms.
        for (hold, steps) in [(500, 4), (1000, 8), (2000, 16)] {
            let mut origin = (60, 60);
            let mut s = Scroll::start(0, 0, 30);
            // The shell advances every frame while held; the release comes at `hold`.
            let mut now = 0;
            while now < hold {
                s.advance(now, &mut origin, (128, 128));
                now += 40;
            }
            assert_eq!(origin, (60 + steps, 60 + steps), "{hold} ms");
        }
    }
}
