//! Finds how large a picture a device can draw in time. Phones differ by far more than any list of them could tell.


/// The smallest picture that still looks like clay, in pixels, and the largest worth drawing. Phones have screens finer
/// than clay needs.
const LEAST: f64 = 0.2e6;
const MOST: f64 = 1920.0 * 1080.0;

pub struct Pace {
    /// How many pixels to draw at most.
    pub pixels: f64,
    /// A size that turned out too much. Stay clear of it, or the size would swing back and forth.
    too_much: f64,
    took: Vec<f64>,
    /// The first pictures at a new size also pay for making room for it.
    skip: u32,
    /// The usual time of the last few pictures, in milliseconds.
    pub usual: f64,
    /// Milliseconds from one new picture to the next, as the game would have it.
    gap: f64,
    /// The size before it was cut, and how long pictures took then.
    before: Option<(f64, f64)>,
    /// Smaller pictures turned out no quicker: something else takes the time.
    in_vain: bool,
}
impl Pace {
    pub fn new(pixels: f64) -> Self {
        Pace { pixels: pixels.clamp(LEAST, MOST), too_much: f64::INFINITY, took: vec![], skip: 8, usual: 0.0, gap: 16.0, before: None, in_vain: false }
    }
    /// The game has something new to show, this many milliseconds after the last time.
    pub fn wanted(&mut self, after: f64) {
        self.gap += (after.min(100.0) - self.gap) * 0.1;
    }
    /// A picture that takes longer than this makes a game feel slow.
    fn slow(&self) -> f64 {
        (self.gap * 0.6).clamp(30.0, 50.0)
    }
    /// One this quick leaves room for a larger one. A device with time to spare dozes between pictures, and then even
    /// the smallest takes it a while.
    fn quick(&self) -> f64 {
        (self.gap * 0.35).clamp(9.0, 29.0)
    }
    /// A picture of `drawn` pixels took this many milliseconds. True if the next one should have another size.
    pub fn took(&mut self, ms: f64, drawn: f64) -> bool {
        if self.skip > 0 {
            self.skip -= 1;
            return false;
        }
        self.took.push(ms);
        let n = self.took.len();
        if n < 6 {
            return false;
        }
        // The middle one: a single hiccup says nothing.
        let mut last = self.took[n - 6..].to_vec();
        last.sort_by(f64::total_cmp);
        self.usual = (last[2] + last[3]) / 2.0;
        // A small window may need fewer than it is allowed.
        let now = self.pixels.min(drawn);
        let pixels = if let Some((size, ms)) = self.before.take().filter(|b| self.usual > b.1 * 0.9) {
            self.in_vain = true;
            self.usual = ms;
            size
        } else if self.usual > self.slow() && !self.in_vain {
            self.too_much = now;
            if now > LEAST {
                self.before = Some((self.pixels, self.usual));
            }
            now * (0.75 * self.slow() / self.usual).clamp(0.3, 0.8)
        } else if n >= 36 {
            self.took.clear();
            // Grow only when the pictures were quick, and by a step that cannot overshoot by much.
            if self.usual < self.quick() { (self.pixels * 1.35).min(self.too_much * 0.75).max(self.pixels) } else { self.pixels }
        } else {
            self.pixels
        };
        let pixels = pixels.clamp(LEAST, MOST);
        // Not worth the trouble of a new size, unless it is the last step to the largest.
        if pixels == self.pixels || ((pixels / self.pixels - 1.0).abs() < 0.05 && pixels < MOST) {
            return false;
        }
        self.pixels = pixels;
        self.took.clear();
        self.skip = 3;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Play on a device that needs this long for a million pixels, on top of some time whatever the size.
    fn settle(million: f64, fixed: f64, start: f64) -> (Pace, u32, f64) {
        let (mut p, mut changes) = (Pace::new(start), 0);
        let time = |p: &Pace| fixed + million * p.pixels / 1e6;
        for _ in 0..2000 {
            changes += p.took(time(&p), p.pixels) as u32;
        }
        let ms = time(&p);
        (p, changes, ms)
    }
    #[test]
    fn a_quick_device_gets_the_largest_picture() {
        let (p, changes, _) = settle(2.0, 2.0, 0.6e6);
        assert_eq!(p.pixels, MOST);
        assert!(changes <= 5);
    }
    #[test]
    fn a_slow_one_gets_what_it_can_draw_in_time_and_stays_there() {
        for million in [20.0, 40.0, 100.0] {
            let (p, changes, ms) = settle(million, 3.0, MOST);
            assert!(ms <= p.slow(), "{ms} ms at {}", p.pixels);
            assert!(changes <= 5, "{changes} changes");
        }
    }
    #[test]
    fn the_slowest_keeps_the_least_there_is() {
        assert_eq!(settle(2000.0, 50.0, 0.6e6).0.pixels, LEAST);
    }
    #[test]
    fn a_small_window_shrinks_from_the_size_it_has() {
        let mut p = Pace::new(MOST);
        while !p.took(60.0, 0.8e6) {}
        assert!(p.pixels < 0.5e6);
    }
    #[test]
    fn a_size_that_changes_nothing_is_left_alone() {
        let (p, changes, _) = settle(0.5, 60.0, MOST);
        assert_eq!((p.pixels, changes), (MOST, 2));
    }
    #[test]
    fn a_game_in_steps_has_more_time_for_each_picture() {
        let mut p = Pace::new(0.6e6);
        for _ in 0..1000 {
            p.wanted(83.0);
            p.took(20.0 + 3.0 * p.pixels / 1e6, p.pixels);
        }
        assert_eq!(p.pixels, MOST);
    }
    #[test]
    fn a_hiccup_changes_nothing() {
        let mut p = Pace::new(MOST);
        assert!(!(0..500).any(|n| p.took(if n % 9 == 0 { 200.0 } else { 14.0 }, MOST)));
    }
}
