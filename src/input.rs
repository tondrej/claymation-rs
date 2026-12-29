//! What the player of a game is doing: keys, mouse and fingers, the same in a window and in a browser.

use crate::text::Text;
use crate::scene::{Camera, Id, Mesh, Scene};
use glam::{DVec2, DVec3};
use std::collections::HashSet;
/// Keys go by their place on the keyboard, so `KeyW` is above `KeyS` on every layout.
pub use winit::keyboard::KeyCode;

/// The state of the controls, in [`Scene::input`]. Read it from [`Live::play`](crate::stage::Live::play).
#[derive(Clone, Debug, Default)]
pub struct Input {
    held: HashSet<KeyCode>,
    pressed: HashSet<KeyCode>,
    released: HashSet<KeyCode>,
    /// The mouse, or the first finger: -1 to 1 from left to right and from bottom to top.
    pub pointer: DVec2,
    /// The pointer has moved since the last call.
    pub moved: bool,
    /// The left button or a finger is down.
    pub down: bool,
    /// It went down since the last call.
    pub clicked: bool,
    /// Lines the wheel has turned since the last call, away from you being positive.
    pub wheel: f64,
    /// Every finger on the screen, with a number that stays its own while it is down.
    pub fingers: Vec<(u64, DVec2)>,
    /// Seconds the game has been open.
    pub time: f64,
    /// The player looked away since the last call: another window, another tab. A good moment to pause.
    pub away: bool,
    /// Somebody can play: the game is in a window or on a page. Not so while it is being filmed.
    pub live: bool,
}
impl Input {
    pub fn held(&self, k: KeyCode) -> bool {
        self.held.contains(&k)
    }
    /// The key went down since the last call. A tap too short to be seen held still counts.
    pub fn pressed(&self, k: KeyCode) -> bool {
        self.pressed.contains(&k)
    }
    pub fn released(&self, k: KeyCode) -> bool {
        self.released.contains(&k)
    }
    /// The arrow keys or WASD as a direction no longer than 1: x to the right, y up.
    pub fn arrows(&self) -> DVec2 {
        use KeyCode::*;
        let on = |a, b| (self.held(a) || self.held(b)) as i32 as f64;
        DVec2::new(on(ArrowRight, KeyD) - on(ArrowLeft, KeyA), on(ArrowUp, KeyW) - on(ArrowDown, KeyS)).clamp_length_max(1.0)
    }
    /// Space, Enter, a click or a tap: "go".
    pub fn go(&self) -> bool {
        self.clicked || self.pressed(KeyCode::Space) || self.pressed(KeyCode::Enter)
    }

    // What the window tells us. Tests can play a game with these too.
    pub fn key(&mut self, k: KeyCode, down: bool) {
        if down {
            if self.held.insert(k) {
                self.pressed.insert(k);
            }
        } else if self.held.remove(&k) {
            self.released.insert(k);
        }
    }
    pub fn point(&mut self, at: DVec2) {
        self.moved |= at != self.pointer;
        self.pointer = at;
    }
    pub fn button(&mut self, down: bool) {
        self.clicked |= down && !self.down;
        self.down = down;
    }
    /// A finger at a place, or `None` once it has left.
    pub fn finger(&mut self, id: u64, at: Option<DVec2>) {
        let known = self.fingers.iter().position(|f| f.0 == id);
        match (known, at) {
            (Some(i), Some(p)) => self.fingers[i].1 = p,
            (None, Some(p)) => {
                self.fingers.push((id, p));
                self.clicked = true; // a second finger taps as well as the first
            }
            (Some(i), None) => drop(self.fingers.remove(i)),
            (None, None) => {}
        }
        if let Some(&(_, p)) = self.fingers.first() {
            self.point(p);
        }
        self.down = !self.fingers.is_empty();
    }
    /// The window lost the keyboard: nothing is held any more.
    pub fn let_go(&mut self) {
        self.released.extend(self.held.drain());
        self.fingers.clear();
        self.down = false;
        self.away = true;
    }
    /// The game has seen what is new.
    pub(crate) fn seen(&mut self) {
        self.pressed.clear();
        self.released.clear();
        (self.clicked, self.moved, self.away, self.wheel) = (false, false, false, 0.0);
    }
}

impl Camera {
    /// Where a point of the screen looks from, and which way.
    pub fn ray(&self, at: DVec2) -> (DVec3, DVec3) {
        let out = self.view().inverse();
        let up = (self.fov.to_radians() / 2.0).tan();
        (self.pos, out.transform_vector3(DVec3::new(at.x * up * self.aspect, at.y * up, -1.0)).normalize())
    }
}
impl Scene {
    /// Where the pointer touches the level plane at height `y`, if it does.
    pub fn pointer_on(&self, y: f64) -> Option<DVec3> {
        let (from, dir) = self.camera.ray(self.input.pointer);
        let far = (y - from.y) / dir.y;
        (far.is_finite() && far > 0.0).then(|| from + dir * far)
    }
    /// Where the pointer touches the upright plane at depth `z`, for games seen from the side.
    pub fn pointer_at(&self, z: f64) -> Option<DVec3> {
        let (from, dir) = self.camera.ray(self.input.pointer);
        let far = (z - from.z) / dir.z;
        (far.is_finite() && far > 0.0).then(|| from + dir * far)
    }
    /// The nearest of these things under the pointer, going by the boxes round them.
    pub fn pick(&self, of: &[Id]) -> Option<Id> {
        let (from, dir) = self.camera.ray(self.input.pointer);
        let hit = |id: &Id| {
            let (lo, hi) = self.bounds(*id);
            let (a, b) = ((lo - from) / dir, (hi - from) / dir);
            let (near, far) = (a.min(b).max_element(), a.max(b).min_element());
            (near <= far && far > 0.0).then_some((near, *id))
        };
        of.iter().filter(|id| self.walk(**id)[0].2).filter_map(hit).min_by(|a, b| a.0.total_cmp(&b.0)).map(|h| h.1)
    }
    /// A number in clay that can change while a game runs: each figure is sculpted once. It stands centred on `group`.
    pub fn digits(&mut self, parent: Id, places: usize, color: u32, o: &Text) -> Digits {
        let group = self.group(parent);
        let all = self.text(group, "0123456789", &[color], o);
        self[all.group].visible = false;
        let step = all.home.windows(2).map(|w| w[1][0] - w[0][0]).fold(0.0, f64::max);
        let figures = all.letters.iter().map(|id| self[*id].mesh.clone().expect("a letter is a piece")).collect();
        let slots = (0..places.max(1)).map(|_| self.group(group)).collect();
        let d = Digits { group, slots, figures, step };
        d.show(self, 0);
        d
    }
}

/// A number made with [`Scene::digits`].
pub struct Digits {
    pub group: Id,
    slots: Vec<Id>,
    /// The ten figures, 0 to 9.
    pub figures: Vec<Mesh>,
    step: f64,
}
impl Digits {
    /// Show a number. One with too many figures shows as all nines.
    pub fn show(&self, s: &mut Scene, n: u32) {
        let most = 10u32.checked_pow(self.slots.len() as u32).map_or(u32::MAX, |p| p - 1);
        let text = n.min(most).to_string();
        for (i, &slot) in self.slots.iter().enumerate() {
            let figure = text.as_bytes().get(i).map(|c| (c - b'0') as usize);
            s[slot].visible = figure.is_some();
            if let Some(f) = figure {
                s[slot].mesh = Some(self.figures[f].clone());
                s[slot].pos.x = (i as f64 - (text.len() - 1) as f64 / 2.0) * self.step;
            }
        }
    }
}
