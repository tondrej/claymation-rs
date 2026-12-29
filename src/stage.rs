//! A film: what it is shot on, and the one place a scene is put together and posed, whoever is looking.

use crate::gpu::{Gpu, Lens, Shot};
use crate::kit::{Clock, Set, clay_set};
use crate::scene::{Id, Scene};

/// How a scene is to be shot.
#[derive(Clone, Debug)]
pub struct Meta {
    pub size: (u32, u32),
    /// 12 is "on twos", the classic look.
    pub fps: f64,
    pub seconds: f64,
    /// A loop's last frame leads back into its first. Without it every frame is posed in order, as a simulation needs.
    pub looped: bool,
    /// One of [`crate::kit::LIGHT_NAMES`].
    pub light: &'static str,
    pub set: Set,
    pub lens: Option<Lens>,
    /// The second that makes the best still.
    pub still: f64,
}
impl Default for Meta {
    fn default() -> Self {
        Meta { size: (1280, 720), fps: 12.0, seconds: 4.0, looped: true, light: "studio", set: Set::default(), lens: Some(Lens::default()), still: 0.0 }
    }
}

type Update = Box<dyn FnMut(&mut Scene, f64, i64)>;
type Play = Box<dyn FnMut(&mut Scene, f64)>;
type Resize = Box<dyn FnMut(&mut Scene, f64)>;

/// What a scene does once it is built.
#[derive(Default)]
pub struct Live {
    update: Option<Update>,
    play: Option<Play>,
    resize: Option<Resize>,
    /// Things that run off the edge of the picture (a sea, a river bank) and belong to the backdrop: left out with it.
    pub bleeds: Vec<Id>,
}
impl Live {
    /// Pose the scene at a time in seconds, given the number of the frame.
    pub fn update(mut self, f: impl FnMut(&mut Scene, f64, i64) + 'static) -> Self {
        self.update = Some(Box::new(f));
        self
    }
    /// Make a game of it: called for every picture the screen shows, with the seconds since the last one (never more
    /// than a tenth). Read the controls from [`Scene::input`] here. The clay still trembles at the film's own pace.
    /// A game never loops, and gets the keys that would pause or step a film.
    pub fn play(mut self, f: impl FnMut(&mut Scene, f64) + 'static) -> Self {
        self.play = Some(Box::new(f));
        self
    }
    /// Reframe for a shape of screen (width over height). Called once before the first frame, too.
    pub fn resize(mut self, f: impl FnMut(&mut Scene, f64) + 'static) -> Self {
        self.resize = Some(Box::new(f));
        self
    }
    pub fn bleeds(mut self, ids: impl IntoIterator<Item = Id>) -> Self {
        self.bleeds.extend(ids);
        self
    }
}

/// A scene that can be shot: its name, a line about it, how it is shot, and the function that builds it.
#[derive(Clone, Copy)]
pub struct Film {
    pub name: &'static str,
    pub about: &'static str,
    pub meta: fn() -> Meta,
    pub build: fn(&mut Scene) -> Live,
}

pub struct Stage {
    pub meta: Meta,
    pub scene: Scene,
    pub clock: Clock,
    live: Live,
    clear: bool,
}
impl Stage {
    pub fn new(film: &Film, meta: Meta, aspect: f64) -> Result<Self, String> {
        let mut scene = Scene::empty();
        scene.camera.aspect = aspect;
        clay_set(&mut scene, &meta.set, meta.light)?;
        let live = (film.build)(&mut scene);
        let mut s = Stage { clock: Clock::new(meta.fps), meta, scene, live, clear: false };
        s.meta.looped &= !s.is_game();
        s.resize(aspect);
        Ok(s)
    }
    /// Whether someone plays it, rather than watches.
    pub fn is_game(&self) -> bool {
        self.live.play.is_some()
    }
    fn play(&mut self, dt: f64) {
        if let Some(f) = &mut self.live.play {
            self.scene.input.time += dt;
            self.scene.unchanged = false;
            f(&mut self.scene, dt);
            self.scene.input.seen();
        }
    }
    /// The next frame of a film, or of a game nobody is playing.
    fn advance(&mut self) {
        self.play(if self.clock.frame == 0 { 0.0 } else { 1.0 / self.clock.fps });
        self.update();
    }
    /// Leave out the set and whatever runs off the edge with it, for a see-through picture.
    pub fn clear(&mut self) {
        self.clear = true;
        for id in self.live.bleeds.iter().copied().chain([self.scene.set]) {
            self.scene[id].visible = false;
        }
    }
    pub fn resize(&mut self, aspect: f64) {
        self.scene.camera.aspect = aspect;
        if let Some(f) = &mut self.live.resize {
            f(&mut self.scene, aspect);
        }
    }
    /// A time wrapped into the loop.
    pub fn wrap(&self, seconds: f64) -> f64 {
        let len = self.meta.seconds;
        // A time already inside is left alone: arithmetic on it could land a hair below its frame.
        if !self.meta.looped || len <= 0.0 || (0.0..len).contains(&seconds) {
            return seconds;
        }
        let w = seconds - (seconds / len).floor() * len;
        if w >= len { 0.0 } else { w }
    }
    fn update(&mut self) {
        if let Some(f) = &mut self.live.update {
            f(&mut self.scene, self.clock.t, self.clock.frame);
        }
        if self.clear {
            self.clear();
        }
    }
    /// Pose the scene at a time.
    pub fn pose(&mut self, seconds: f64) {
        let target = self.wrap(seconds);
        if !self.meta.looped {
            for f in (self.clock.frame + 1).max(0)..(target * self.clock.fps).round() as i64 {
                self.clock.set(f as f64 / self.clock.fps);
                self.advance();
            }
        }
        self.clock.set(target);
        self.advance();
    }
    /// Let real time pass. True when there is something new to draw.
    pub fn step(&mut self, dt: f64) -> bool {
        let game = self.is_game();
        self.play(dt.min(0.1));
        if !self.clock.tick(dt) {
            return game && !self.scene.unchanged;
        }
        let n = (self.meta.seconds * self.clock.fps).round() as i64;
        if self.meta.looped && n > 0 && self.clock.frame >= n {
            let laps = (self.clock.frame / n) as f64;
            self.clock.set((self.clock.real - self.meta.seconds * laps).max(0.0));
        }
        self.update();
        !(game && self.scene.unchanged)
    }
    pub fn shot(&self, width: u32, height: u32) -> Shot {
        Shot { width, height, frame: self.clock.frame, lens: self.meta.lens, clear: self.clear }
    }
    /// Pose the scene at a time and take its picture, drawn `ss` times larger and averaged down.
    pub fn shoot(&mut self, gpu: &mut Gpu, seconds: f64, width: u32, height: u32, ss: u32) -> Result<Vec<u8>, String> {
        self.pose(seconds);
        let big = gpu.shoot(&self.scene, &self.shot(width * ss, height * ss))?;
        Ok(if ss == 1 { big } else { shrink(&big, width as usize, height as usize, ss as usize) })
    }
}

/// Average blocks of ss by ss pixels, see-through ones counting for less.
fn shrink(big: &[u8], w: usize, h: usize, ss: usize) -> Vec<u8> {
    use rayon::prelude::*;
    let mut out = vec![0u8; w * h * 4];
    out.par_chunks_mut(w * 4).enumerate().for_each(|(y, row)| {
        for (x, px) in row.chunks_mut(4).enumerate() {
            let (mut rgb, mut a) = ([0u32; 3], 0u32);
            for j in 0..ss {
                for i in 0..ss {
                    let k = ((y * ss + j) * w * ss + x * ss + i) * 4;
                    let pa = big[k + 3] as u32;
                    a += pa;
                    (0..3).for_each(|c| rgb[c] += big[k + c] as u32 * pa);
                }
            }
            if a > 0 {
                (0..3).for_each(|c| px[c] = ((rgb[c] + a / 2) / a) as u8);
            }
            px[3] = (a / (ss * ss) as u32) as u8;
        }
    });
    out
}
