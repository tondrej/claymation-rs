//! Pad Hop, the rules. Nothing here draws, so a test can play the game; `main.rs` only shows what this says.
//! Time is in seconds of game clock, positions are world units.
//!
//! The pond is a run of rows going away from the camera: row 0 at z = 0, row n at z = -n * ROW. Row 0 and every REST-th
//! row are banks, safe to stand on anywhere. The rows between are water, with lily pads that drift sideways at the row's
//! speed and wrap round a loop wider than the screen. The frog hops one row up or down, or one step sideways. Landing in
//! water, or riding a pad past the reeds at the edge, ends the run. The score is the furthest row reached.

use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

/// Distance between rows.
pub const ROW: f64 = 1.15;
/// A sideways hop.
pub const STEP: f64 = 1.0;
/// A frog carried further out than this is swept into the reeds.
pub const EDGE: f64 = 4.6;
/// Pads wrap round this width.
pub const LOOP: f64 = 12.0;
/// Every so many rows there is a bank to rest on.
pub const REST: i64 = 9;
/// Seconds in the air.
pub const HOP_TIME: f64 = 0.36;
/// Landing forgiveness: a pad catches a frog within this many times its radius.
pub const GRACE: f64 = 1.12;

/// A small seeded random generator, so a seed always builds the same pond.
struct Random(u32);
impl Random {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b79f5);
        let mut t = self.0;
        t = (t ^ t >> 15).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ t >> 7).wrapping_mul(t | 61));
        (t ^ t >> 14) as f64 / 4294967296.0
    }
}

pub fn wrap(x: f64) -> f64 {
    (x + LOOP / 2.0).rem_euclid(LOOP) - LOOP / 2.0
}
pub fn is_bank(i: i64) -> bool {
    i <= 0 || i % REST == 0
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pad {
    pub x0: f64,
    pub radius: f64,
    pub spin: f64,
    pub kind: usize,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub bank: bool,
    /// Which way it drifts, and how fast.
    pub dir: f64,
    pub speed: f64,
    pub pads: Vec<Pad>,
}
impl Row {
    /// Row `i` of a pond. Harder further out: faster water, fewer and smaller pads.
    pub fn new(i: i64, seed: i64) -> Self {
        if is_bank(i) {
            return Row { bank: true, dir: 0.0, speed: 0.0, pads: vec![] };
        }
        let mut random = Random((seed * 7919 + i * 104729) as u32);
        let mut r = || random.next();
        let level = (i as f64 / 60.0).min(1.0);
        let count = if level < 0.25 { 5 } else if level < 0.6 { 4 } else { 3 };
        let speed = 0.55 + level * 0.95 + r() * 0.3;
        // Neighbouring rows always drift opposite ways, so the pads ahead keep sliding past a frog riding a pad: rows
        // going the same way at the same speed could leave it with no pad to reach, which isn't fair.
        let dir = if (i + seed) % 2 != 0 { 1.0 } else { -1.0 };
        let (gap, start) = (LOOP / count as f64, r() * LOOP);
        let pads = (0..count)
            .map(|k| {
                let radius = 0.46 + r() * 0.2 - level * 0.08;
                Pad { radius, x0: wrap(start + k as f64 * gap + (r() - 0.5) * gap * 0.35), spin: r() * TAU, kind: (r() * 3.0) as usize }
            })
            .collect();
        Row { bank: false, dir, speed, pads }
    }
    pub fn pad_x(&self, pad: &Pad, t: f64) -> f64 {
        wrap(pad.x0 + self.dir * self.speed * t)
    }
    /// The pad under x at time t.
    pub fn pad_at(&self, x: f64, t: f64, grace: f64) -> Option<Pad> {
        let far = |p: &Pad| wrap(x - self.pad_x(p, t)).abs();
        self.pads.iter().filter(|p| far(p) <= p.radius * grace).min_by(|a, b| far(a).total_cmp(&far(b))).copied()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hop {
    Up,
    Down,
    Left,
    Right,
}
impl Hop {
    /// Which way the frog faces.
    fn yaw(self) -> f64 {
        match self {
            Hop::Up => PI,
            Hop::Down => 0.0,
            Hop::Left => -PI / 2.0,
            Hop::Right => PI / 2.0,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Splash,
    Reeds,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Ready,
    Playing,
    /// How it ended, and when.
    Over(End, f64),
}
/// Where the frog stands: at x, or on a pad that far off its middle.
#[derive(Clone, Copy, Debug)]
pub struct At {
    pub row: i64,
    pub x: f64,
    pub pad: Option<Pad>,
    off: f64,
}
#[derive(Clone, Copy, Debug)]
struct Flight {
    from: (i64, f64),
    to: (i64, f64),
    t0: f64,
    hop: Hop,
}

/// How to draw the frog.
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// Squash and stretch, 1 at rest.
    pub squash: f64,
    pub yaw: f64,
    /// How far through a hop, 0 to 1, or `None` on the ground.
    pub air: Option<f64>,
    /// How far under after a splash, 0 to 1.
    pub sink: f64,
    /// Seconds since it landed.
    pub landed: f64,
}

pub struct Game {
    pub seed: i64,
    pub state: State,
    pub at: At,
    pub score: u32,
    rows: HashMap<i64, Row>,
    flight: Option<Flight>,
    queued: Option<Hop>,
    facing: f64,
    landed_at: Option<f64>,
}
impl Game {
    pub fn new(seed: i64) -> Self {
        let at = At { row: 0, x: 0.0, pad: None, off: 0.0 };
        Game { seed, state: State::Ready, at, score: 0, rows: HashMap::new(), flight: None, queued: None, facing: PI, landed_at: None }
    }
    pub fn row(&mut self, i: i64) -> &Row {
        self.rows.entry(i).or_insert_with(|| Row::new(i, self.seed))
    }
    pub fn is_over(&self) -> bool {
        matches!(self.state, State::Over(..))
    }
    /// Where the frog stands when it is not hopping.
    pub fn stand_x(&mut self, t: f64) -> f64 {
        let At { row, x, pad, off } = self.at;
        pad.map_or(x, |p| self.row(row).pad_x(&p, t) + off)
    }
    /// Ask for a hop. One asked for during a hop is kept and used on landing, so that quick tapping feels responsive.
    /// True when it was taken.
    pub fn input(&mut self, hop: Hop, t: f64) -> bool {
        if self.is_over() {
            return false;
        }
        if self.flight.is_some() {
            self.queued = Some(hop);
            return true;
        }
        self.hop(hop, t)
    }
    fn hop(&mut self, hop: Hop, t: f64) -> bool {
        let (x, row) = (self.stand_x(t), self.at.row);
        let mut to = match hop {
            Hop::Up => (row + 1, x),
            Hop::Down if row == 0 => return false,
            Hop::Down => (row - 1, x),
            Hop::Left => (row, x - STEP),
            Hop::Right => (row, x + STEP),
        };
        if is_bank(to.0) {
            to.1 = to.1.clamp(-EDGE + 0.4, EDGE - 0.4);
        }
        if self.state == State::Ready {
            self.state = State::Playing;
        }
        self.flight = Some(Flight { from: (row, x), to, t0: t, hop });
        true
    }
    /// Bring the rules up to time t. Call it with times that only grow.
    pub fn step(&mut self, t: f64) {
        if self.is_over() {
            return;
        }
        if let Some(f) = self.flight.filter(|f| t - f.t0 >= HOP_TIME) {
            self.land(f);
        }
        if self.is_over() || self.flight.is_some() {
            return;
        }
        if self.at.pad.is_some() && self.stand_x(t).abs() > EDGE {
            self.state = State::Over(End::Reeds, t);
        } else if let Some(q) = self.queued.take() {
            self.hop(q, t);
        }
    }
    fn land(&mut self, Flight { to: (row, x), t0, hop, .. }: Flight) {
        let t = t0 + HOP_TIME;
        self.flight = None;
        (self.facing, self.landed_at) = (hop.yaw(), Some(t));
        self.at = At { row, x, pad: None, off: 0.0 };
        if !is_bank(row) {
            let water = self.row(row);
            let Some(pad) = water.pad_at(x, t, GRACE) else {
                self.state = State::Over(End::Splash, t);
                return;
            };
            // Snap part of the way to the pad's middle: it reads as the frog aiming, and keeps it off the rim.
            let off = wrap(x - water.pad_x(&pad, t)) * 0.6;
            self.at = At { row, x, pad: Some(pad), off };
        }
        self.score = self.score.max(row as u32);
    }
    pub fn pose(&mut self, t: f64) -> Pose {
        let landed = self.landed_at.map_or(9.0, |at| t - at);
        if let Some(Flight { from, to, t0, hop }) = self.flight {
            let p = ((t - t0) / HOP_TIME).min(1.0);
            let e = p * p * (3.0 - 2.0 * p);
            let row = from.0 as f64 + (to.0 - from.0) as f64 * e;
            let up = (p * PI).sin();
            let squash = 1.0 + 0.22 * up * if p < 0.5 { 1.0 } else { 0.5 };
            return Pose { x: from.1 + (to.1 - from.1) * e, y: up * 0.55, z: -row * ROW, squash, yaw: hop.yaw(), air: Some(p), sink: 0.0, landed };
        }
        let sink = if let State::Over(End::Splash, at) = self.state { ((t - at) / 0.8).min(1.0) } else { 0.0 };
        let squash = if landed < 0.2 { 1.0 - 0.25 * (landed / 0.2 * PI).sin() } else { 1.0 };
        Pose { x: self.stand_x(t), y: 0.0, z: -self.at.row as f64 * ROW, squash, yaw: self.facing, air: None, sink, landed }
    }
}

/// A simple player, for a film of the game: hop forward when the landing is safe, step back or sideways to somewhere safe
/// when the pad is about to reach the reeds, otherwise wait.
pub fn autopilot(g: &mut Game, t: f64) -> Option<Hop> {
    if g.is_over() || g.flight.is_some() {
        return None;
    }
    let (x, r, land) = (g.stand_x(t), g.at.row, t + HOP_TIME);
    let drift = if g.at.pad.is_some() { g.row(r).dir * g.row(r).speed } else { 0.0 };
    let ahead = x + drift * 1.2; // where the pad will be in a moment
    let mut holds = |row: i64, x: f64, grace: f64| is_bank(row) || g.row(row).pad_at(x, land, grace).is_some();
    if x.abs() < EDGE - 0.6 && holds(r + 1, x, 0.7) {
        return Some(Hop::Up);
    }
    if ahead.abs() > EDGE - 0.4 {
        let (side, nx) = if x > 0.0 { (Hop::Left, x - STEP) } else { (Hop::Right, x + STEP) };
        if holds(r + 1, x, 1.0) {
            return Some(Hop::Up);
        } else if r > 0 && holds(r - 1, x, 1.0) {
            return Some(Hop::Down);
        } else if holds(r, nx, 0.7) {
            return Some(side);
        }
    }
    None
}
