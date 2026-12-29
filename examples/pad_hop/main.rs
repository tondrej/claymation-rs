//! "A frog crosses an endless pond by hopping onto drifting lily pads." A game, after the one that comes with the original
//! claymation.
//!
//!     cargo run --release --example pad_hop -- --play
//!     cargo web pad_hop --serve
//!
//! Up, W or Space hops forward, the other arrows or A, S and D step. With a finger or a mouse a tap hops forward and a swipe
//! hops that way. P pauses, M switches the sound off and on. Filmed (`--mp4`), the frog plays by itself.
//!
//! It shows a game in stop motion (the rules run on every frame of the film, 12 a second), a world without end whose
//! rows are made ahead of the camera and removed behind it, fog that hides where it is still being built, a camera and a
//! lamp that travel, signs that hang in front of the lens, and sound.

mod day;
mod rules;

use claymation::prelude::*;
use claymation::scenes::lily_pond;
use rules::{EDGE, End, Game, Hop, ROW, State, autopilot, is_bank};
use std::collections::HashMap;

const FILM: Film = Film { name: "pad-hop", about: "A game: hop across the pond on the lily pads", meta, build };
/// Frames a second. 24 is smoother, 8 rougher and more handmade.
const FPS: f64 = 12.0;
/// Seconds from one morning to the next.
const DAY: f64 = 120.0;
const SKY: u32 = 0xbfe3d6;
/// Half the width of the water; it ends under the side banks.
const WIDE: f64 = EDGE + 0.6;
/// The size the pads are sculpted at.
const PAD: f64 = 0.56;
const BEST: &str = "pad-hop-best";
const MUTED: &str = "pad-hop-muted";

fn meta() -> Meta {
    Meta {
        fps: FPS,
        seconds: 12.0,
        light: "morning",
        set: Set { backdrop: SKY, size: 7.0, sweep: false, shadow_size: Some(6.5), ..Set::default() },
        lens: Some(Lens { focus: 0.4, band: 0.22, blur: 2.2, vignette: 0.3, ..Lens::default() }),
        ..Meta::default()
    }
}

/// Chance, settled by a row and a number.
fn hash(i: i64, k: i64) -> f64 {
    let x = (i as f64 * 127.1 + k as f64 * 311.7).sin() * 43758.5453;
    x - x.floor()
}

/// What the rows are made from: sculpted once, on a hidden shelf, and copied.
struct Kit {
    water: Mesh,
    swirls: [Id; 3],
    pads: [Id; 3],
    bud: Id,
    tuft: Id,
    pebbles: [Id; 2],
    daisy: Id,
    reeds: [Id; 3],
    mud: Arc<Material>,
    bank: Arc<Material>,
    lawn: Arc<Material>,
    /// The bank the frog sets out from, deep enough to fill the picture behind it, and the grass on it.
    shore: [Mesh; 2],
}
/// A row in the scene, and its pads.
struct Shown {
    group: Id,
    pads: Vec<Id>,
    water: Option<Id>,
}

impl Kit {
    fn new(s: &mut Scene) -> Self {
        let shelf = s.group(ROOT);
        s[shelf].visible = false;
        // Paler and greener in the shallows by the banks and deeper blue down the middle, so that the pond has a bottom you
        // can feel and is no flat sheet of colour.
        let water = Geometry::sheet(WIDE * 2.0, ROW + 0.02, 32, 1).color_by(|x, _, _| {
            let shallow = (x.abs() / WIDE).min(1.0).powi(3);
            [0.74 + 0.5 * shallow, 0.84 + 0.24 * shallow, 0.94 + 0.02 * shallow]
        });
        let water = mesh(water, m().scale(2.5).detail(1.4).prints(0.2).shine(0.75).vertex_colors(true).color(0x5fb3c9), false, true);
        let pale = Arc::new(m().shine(0.8).detail(0.6).vertex_colors(true).color(0x8fd0dc));
        let swirls = [0, 1, 2].map(|n| {
            let turn = |i: i32| {
                let (a, r) = ((i as f64 * 0.42 + n as f64), (0.1 + n as f64 * 0.04) * (1.0 + i as f64 * 0.09));
                [a.cos() * r, 0.0, a.sin() * r]
            };
            let line: Vec<[f64; 3]> = (0..=10).map(turn).collect();
            s.piece(shelf, sd::coil(&line, 0.022, 0.012), [-0.4, -0.05, -0.4, 0.4, 0.05, 0.4], &pale, seed(40 + n).lumps(0.3).dents(0).detail(70.0).aloft())
        });
        let round = [-PAD - 0.1, -0.08, -PAD - 0.1, PAD + 0.1, 0.08, PAD + 0.1];
        let pads = [(50, 0x7dbd5a), (51, 0x5f9f47), (52, 0x9cc75e)].map(|(n, c)| s.piece(shelf, lily_pond::pad(PAD), round, c, seed(n).lumps(0.8).dents(3).detail(35.0).aloft()));
        let bud = op::blend(0.03, [sd::ellipsoid(0.0, 0.09, 0.0, 0.07, 0.11, 0.07), sd::drop(0.0, 0.17, 0.0, 0.05, 0.005, 0.09)]);
        let bud = s.piece(shelf, bud, [-0.1, -0.02, -0.1, 0.1, 0.3, 0.1], 0xee9ab4, seed(60).dents(0).detail(100.0).aloft());

        let blades = (0..5).map(|k| sd::drop(k as f64 * 0.06 - 0.12, 0.0, (k as f64 * 2.0).sin() * 0.04, 0.035, 0.004, 0.16 + (k % 2) as f64 * 0.08));
        let tuft = s.piece(shelf, op::union(blades), [-0.2, -0.02, -0.1, 0.2, 0.28, 0.1], 0x75b257, seed(71).lumps(0.3).dents(0).detail(40.0));
        let pebbles = [(1, 0xa59886), (2, 0xcdbfa8)].map(|(k, c)| {
            s.piece(shelf, sd::ellipsoid(0.0, 0.05, 0.0, 0.1 + k as f64 * 0.02, 0.06, 0.08), [-0.16, -0.02, -0.12, 0.16, 0.13, 0.12], c, seed(91 + k).dents(0).detail(90.0))
        });
        let daisy = s.group(shelf);
        let stem = sd::coil(&[[0.0; 3], [0.02, 0.12, 0.0], [0.0, 0.24, 0.01]], 0.022, 0.016);
        s.piece(daisy, stem, [-0.06, -0.02, -0.05, 0.06, 0.28, 0.06], 0x5a9a42, seed(96).lumps(0.2).dents(0).detail(90.0));
        let ring = op::union((0..8).map(|j| op::rotate_y(sd::ellipsoid(0.06, 0.0, 0.0, 0.048, 0.014, 0.022), j as f64 / 8.0 * TAU)));
        let petals = s.piece(daisy, ring, [-0.13, -0.03, -0.13, 0.13, 0.03, 0.13], 0xf8f3ea, seed(97).lumps(0.2).dents(0).detail(110.0).aloft());
        s[petals].at(0.0, 0.25, 0.0).turn(0.25, 0.0, 0.0);
        let heart = s.piece(daisy, sd::ellipsoid(0.0, 0.0, 0.0, 0.035, 0.022, 0.035), [-0.05, -0.03, -0.05, 0.05, 0.03, 0.05], 0xf2c13a, seed(98).dents(0).detail(120.0).aloft());
        s[heart].at(0.0, 0.268, 0.0).turn(0.25, 0.0, 0.0);
        let reeds = [0, 1, 2].map(|k| {
            let (h, lean, g) = (1.1 + k as f64 * 0.25, (k - 1) as f64 * 0.12, s.group(shelf));
            let stem = sd::coil(&[[0.0; 3], [lean * 0.3, h * 0.5, 0.0], [lean, h, 0.02]], 0.035, 0.022);
            s.piece(g, stem, [-0.3, -0.05, -0.2, 0.3, h + 0.1, 0.2], 0x5f9a45, seed(80 + k).lumps(0.5).dents(0).detail(56.0));
            if k != 1 {
                let head = s.piece(g, sd::capsule([0.0; 3], [0.0, 0.3, 0.0], 0.065, 0.06), [-0.1, -0.1, -0.1, 0.1, 0.4, 0.1], 0x7a4b2e, seed(84 + k).dents(1).detail(60.0).aloft());
                s[head].at(lean * 0.95, h - 0.4, 0.0).turn(0.0, 0.0, -lean * 0.5);
            }
            g
        });
        let mud = |c| Arc::new(m().scale(3.0).detail(1.3).vertex_colors(true).color(c));
        let (mud, bank) = (mud(0x8a6a4f), mud(0x9a7a58));
        let lawn = Arc::new(m().scale(2.4).detail(1.5).prints(0.3).shine(0.15).vertex_colors(true).color(0x8cbd5c));
        let shore = across(0, ROW * 7.0, &bank, &lawn);
        Kit { water, swirls, pads, bud, tuft, pebbles, daisy, reeds, mud, bank, lawn, shore }
    }

    /// Make row `i`.
    fn row(&self, s: &mut Scene, game: &mut Game, i: i64) -> Shown {
        let row = game.row(i).clone();
        let group = s.group(ROOT);
        s[group].at(0.0, 0.0, -i as f64 * ROW);
        let mut pads = vec![];
        let mut water = None;
        if i < 0 {
            return Shown { group, pads, water: None }; // the shore covers it
        }
        if row.bank {
            for part in if i == 0 { self.shore.clone() } else { across(i, ROW + 0.12, &self.bank, &self.lawn) } {
                s.mesh(group, part);
            }
            let (n, deep) = if i == 0 { (26, ROW * 6.0) } else { (7, 0.0) };
            for k in 0..n {
                let what = if k % 4 == 3 { self.daisy } else if k % 3 > 0 { self.pebbles[k as usize % 3 - 1] } else { self.tuft };
                let p = s.copy(what, group);
                s[p].at((hash(i, k) - 0.5) * WIDE * 1.9, 0.29, (hash(i, k + 9) - 0.5) * ROW * 0.6 + hash(i, k + 29) * deep).turn(0.0, hash(i, k + 3) * TAU, 0.0);
            }
        } else {
            let w = s.mesh(group, self.water.clone());
            s[w].at(0.0, 0.1, 0.0);
            water = Some(w);
            if hash(i, 1) < 0.7 {
                let q = s.copy(self.swirls[i as usize % 3], group);
                s[q].at((hash(i, 2) - 0.5) * WIDE * 1.6, 0.105, (hash(i, 4) - 0.5) * ROW * 0.6);
            }
            for (k, pad) in row.pads.iter().enumerate() {
                let p = s.group(group);
                s[p].at(0.0, 0.13, 0.0);
                let leaf = s.copy(self.pads[pad.kind], p);
                s[leaf].size(pad.radius / PAD).turn(0.0, pad.spin, 0.0);
                if k == 0 && (i % 4 == 1 || hash(i, 61) < 0.25) {
                    let b = s.copy(self.bud, p);
                    s[b].at(-pad.radius * 0.4, 0.03, -pad.radius * 0.3);
                }
                pads.push(p);
            }
        }
        for side in [-1, 1] {
            self.side(s, group, i, side);
        }
        Shown { group, pads, water }
    }

    /// The bank along one side, which hides where the pads wrap round: mud with a fat rolled lip standing a little proud, as
    /// if a snake of clay had been pressed along the water's edge, and a layer of grass on its flat top.
    fn side(&self, s: &mut Scene, group: Id, i: i64, side: i64) {
        let mut mud = vec![[0.0, -0.02]];
        mud.extend((0..=12).map(|k| {
            let a = PI - k as f64 / 12.0 * PI;
            [0.2 + a.cos() * 0.2, 0.17 + a.sin() * 0.2]
        }));
        mud.extend([[0.5, 0.3], [0.75, 0.305]]); // the rest would lie under the grass
        let lawn = [[0.52, 0.28], [0.62, 0.345], [1.4, 0.365], [3.4, 0.385], [9.0, 0.4]]; // far out, for the widest of windows
        // A strip's lumps go by its place along z, so rows cut from one long run join with no seam. The grass takes the same
        // lumps as the mud, and so sits right on it.
        let run = Strip { start: -i as f64 * ROW - ROW / 2.0, seed: if side > 0 { 70 } else { 71 }, lumps: 0.05, size: 0.45, spacing: 0.11, ..Strip::default() };
        let x = side as f64;
        let place = |s: &mut Scene, geo: Geometry, mat: &Arc<Material>, casts: bool| {
            let id = s.mesh(group, mesh(geo, mat.clone(), casts, true));
            s[id].at(x * (EDGE + 0.25), 0.0, i as f64 * ROW).stretch(x, 1.0, 1.0);
        };
        place(s, strip(&mud, ROW, run), &self.mud, true);
        place(s, strip(&lawn, ROW, Strip { shade: 0.15, spacing: 0.1, ..run }), &self.lawn, false);

        // What grows on it.
        let mut grow = |what: Id, out: f64, z: f64, turn: f64, size: f64| {
            let p = s.copy(what, group);
            s[p].at(x * (EDGE + out), 0.36, z).turn(0.0, turn * 6.0, 0.0).size(size);
        };
        let h = |k: i64| hash(i, side + k);
        for k in 0..2 {
            if h(5 + k * 31) < 0.7 {
                grow(self.reeds[(h(7 + k) * 3.0) as usize], 0.75 + h(11 + k) * 1.6, (h(13 + k) - 0.5) * ROW * 0.8, h(k), 0.85 + hash(i, k + 40) * 0.3);
            }
            if h(17 + k) < 0.7 {
                grow(self.tuft, 0.6 + h(19 + k) * 2.2, (h(23 + k) - 0.5) * ROW, hash(i, k + 2), 1.2);
            }
        }
        if h(37) < 0.55 {
            grow(self.daisy, 0.95 + h(41) * 1.8, (h(43) - 0.5) * ROW, h(47), 1.3);
        }
    }
}

/// A bank right across the pond, and the grass on it.
fn across(i: i64, depth: f64, mud: &Arc<Material>, lawn: &Arc<Material>) -> [Mesh; 2] {
    // The shore has no side banks to end under.
    let (run, start, inset) = (2.0 * (EDGE + if i == 0 { 9.0 } else { 3.6 }), i as f64 * 17.0, 0.22);
    let turned = DMat4::from_translation(dvec3(-run / 2.0, 0.0, depth - (ROW + 0.12) / 2.0)) * DMat4::from_rotation_y(PI / 2.0) * DMat4::from_translation(dvec3(0.0, 0.0, -start));
    let look = Strip { start, seed: 90, lumps: 0.05, size: 0.45, spacing: if i == 0 { 0.12 } else { 0.08 }, ..Strip::default() };
    let top: Vec<_> = rounded_profile(depth - 2.0 * inset, 0.05, 0.04, 4).iter().map(|[x, y]| [x + inset, y + 0.255]).collect();
    [
        mesh(strip(&rounded_profile(depth, 0.27, 0.15, 8), run, look).transform(turned), mud.clone(), true, true),
        mesh(strip(&top, run, Strip { shade: 0.15, spacing: 0.1, ..look }).transform(turned), lawn.clone(), false, true),
    ]
}

/// Signs that hang in front of the lens. They throw no shadow, or it would fall across the pond.
struct Signs {
    group: Id,
    score: Digits,
    best: Digits,
    left: Id,
    right: Id,
    title: Id,
    splash: Id,
    reeds: Id,
    record: Id,
    paused: Id,
    arrows: Id,
    up: Id,
}
impl Signs {
    fn new(s: &mut Scene) -> Self {
        // Few words and a coarse grid: these letters are most of what a browser has to sculpt before the game can start.
        let group = s.group(ROOT);
        let ink = 0xfff6ea;
        let word = |s: &mut Scene, to: Id, text: &str, colors: &[u32], size: f64| s.text(to, text, colors, &Text { size, weight: 0.1, dents: 0, detail: Some(3.2 / (0.2 * size)), ..Text::default() }).group;
        let number = |s: &mut Scene, color: u32, label: &str| {
            let g = s.group(group);
            let mut d = s.digits(g, 3, color, &Text { size: 1.0, weight: 0.11, dents: 0, detail: Some(16.0), ..Text::default() });
            d.figures.iter_mut().for_each(|f| (f.casts, f.receives) = (false, false));
            let l = word(s, g, label, &[color], 0.36);
            s[l].at(0.0, 1.35, 0.0);
            (g, d)
        };
        let (left, score) = number(s, ink, "ROWS");
        let (right, best) = number(s, 0xf2c13a, "BEST");
        let title = word(s, group, "PAD HOP", &[0xe8735a, 0xf2b84b, 0x7dbd5a, 0x6fa8dc], 1.0);
        let splash = word(s, group, "SPLASH!", &[0x6fa8dc, ink], 1.0);
        let reeds = word(s, group, "REEDS!", &[0x9cc75e, 0xf2b84b], 1.0);
        let record = word(s, group, "BEST YET!", &[0xf2c13a], 0.42);
        let paused = word(s, group, "PAUSED", &[ink], 1.0);
        // The arrows as they lie on a keyboard. They also say which ways to swipe.
        let arrows = s.group(group);
        let shape = op::blend(0.03, [sd::capsule([0.0, -0.2, 0.0], [0.0, 0.18, 0.0], 0.07, 0.07), sd::capsule([-0.17, 0.02, 0.0], [0.0, 0.2, 0.0], 0.07, 0.07), sd::capsule([0.17, 0.02, 0.0], [0.0, 0.2, 0.0], 0.07, 0.07)]);
        let arrow = piece(shape, [-0.3, -0.33, -0.12, 0.3, 0.33, 0.12], ink, seed(130).lumps(0.5).dents(1).detail(48.0).aloft());
        let [up, ..] = [(0.0, 0.7, 0.0), (0.0, 0.0, PI), (-0.7, 0.0, PI / 2.0), (0.7, 0.0, -PI / 2.0)].map(|(x, y, turn)| {
            let a = s.mesh(arrows, arrow.clone());
            s[a].at(x, y, 0.0).turn(0.0, 0.0, turn);
            a
        });
        for (id, ..) in s.walk(group) {
            if let Some(m) = &mut s[id].mesh {
                (m.casts, m.receives) = (false, false);
            }
        }
        Signs { group, score, best, left, right, title, splash, reeds, record, paused, arrows, up }
    }
    /// Hang them before the camera, wherever it is and whatever the shape of the screen.
    fn hang(&self, s: &mut Scene) {
        const FAR: f64 = 3.0;
        let cam = &s.camera;
        let (at, turn) = (cam.pos, DQuat::from_mat4(&cam.view().inverse()));
        let high = FAR * (cam.fov.to_radians() / 2.0).tan();
        let wide = high * cam.aspect;
        let unit = (high * 0.3).min(wide * 0.27);
        (s[self.group].pos, s[self.group].rot) = (at, turn);
        let small = unit * 0.62;
        // The corners at the bottom: the lens blurs those at the top.
        for (id, side) in [(self.left, -1.0), (self.right, 1.0)] {
            s[id].at(side * (wide - small * 1.5), small * 0.4 - high, -FAR).size(small);
        }
        for id in [self.title, self.splash, self.reeds, self.paused] {
            s[id].at(0.0, high * 0.32, -FAR).size(unit);
        }
        s[self.record].at(0.0, high * 0.32 - unit * 0.75, -FAR).size(unit);
        s[self.arrows].at(0.0, -high * 0.72, -FAR).size(unit * 0.62);
    }
}

fn build(s: &mut Scene) -> Live {
    let backdrop = s.backdrop;
    s[backdrop].visible = false; // there is only fog out there
    let kit = Kit::new(s);

    // The frog squashes in a group of its own, inside the one that hops.
    let frog = s.group(ROOT);
    s[frog].size(0.95);
    let body = lily_pond::frog(s, frog);

    // Ripples and drops of water: replacement pieces, swapped each frame as in real stop motion.
    let foam = Arc::new(m().shine(0.9).detail(0.4).boil(0.002).color(0x9fd6e0));
    let hoop = Arc::new(Geometry::torus(1.0, 0.03, 10, 72).scale(1.0, 0.5, 1.0));
    let rings = [0; 2].map(|_| s.mesh(ROOT, mesh(hoop.clone(), foam.clone(), false, false)));
    let drop = piece(sd::sphere(0.0, 0.0, 0.0, 0.06), [-0.08, -0.08, -0.08, 0.08, 0.08, 0.08], 0x9fd6e0, seed(95).dents(0).detail(120.0).aloft().clay(m().shine(0.9)));
    let drops = [0; 6].map(|_| s.mesh(ROOT, drop.clone()));
    let signs = Signs::new(s);

    // Three plops, so that a run of hops does not sound like a machine.
    let plops = [360.0, 385.0, 410.0].map(|f| Sound::tone(f, 140.0, 0.13, 0.18));
    let splash = Sound::hiss(1400.0, 350.0, 0.32, 0.22).and(0.0, Sound::tone(280.0, 80.0, 0.25, 0.12));
    let thud = Sound::rumble(600.0, 200.0, 0.12, 0.14).and(0.0, Sound::tone(150.0, 60.0, 0.15, 0.15));
    let climb = [392.0, 523.25, 659.25, 783.99].into_iter().enumerate().fold(Sound::from_samples(vec![]), |all, (i, f)| all.and(0.36 + i as f64 * 0.09, Sound::tone(f, f, 0.12, 0.1)));

    let mut game = Game::new(1);
    let mut rows: HashMap<i64, Shown> = HashMap::new();
    let mut clock = Clock::new(FPS);
    let mut dawn = 0.0f64; // how much of the day had passed when this run began
    let (mut cam_z, mut first, mut opened) = (-1.4f64, true, false);
    let (mut paused, mut muted, mut hops) = (false, false, 0usize);
    let (mut best, mut record) = (0u32, false);
    let mut press: Option<DVec2> = None;

    Live::default().play(move |s, dt| {
        let demo = !s.input.live;
        let was_paused = paused;
        if !demo && !std::mem::replace(&mut opened, true) {
            best = keep::load(BEST).and_then(|b| b.trim().parse().ok()).unwrap_or(0);
            muted = keep::load(MUTED).is_some_and(|m| m.trim() == "1");
        }

        // Keys; and a tap for forward, or a swipe, told as soon as it is long enough.
        use KeyCode::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Enter, KeyA, KeyD, KeyM, KeyP, KeyS, KeyW, Space};
        let mut wants = vec![];
        for (keys, hop) in [(&[ArrowUp, KeyW, Space, Enter][..], Hop::Up), (&[ArrowDown, KeyS], Hop::Down), (&[ArrowLeft, KeyA], Hop::Left), (&[ArrowRight, KeyD], Hop::Right)] {
            wants.extend(keys.iter().filter(|k| s.input.pressed(**k)).map(|_| hop));
        }
        if s.input.clicked {
            press = Some(s.input.pointer);
        }
        if let Some(from) = press {
            let d = (s.input.pointer - from) * dvec2(s.camera.aspect, 1.0);
            let hop = match () {
                _ if d.length() < 0.07 => (!s.input.down).then_some(Hop::Up),
                _ if d.x.abs() > d.y.abs() => Some(if d.x > 0.0 { Hop::Right } else { Hop::Left }),
                _ => Some(if d.y > 0.0 { Hop::Up } else { Hop::Down }),
            };
            if let Some(h) = hop {
                press = None;
                if paused { paused = false } else { wants.push(h) }
            }
        }
        if s.input.pressed(KeyM) {
            muted = !muted;
            keep::save(MUTED, if muted { "1" } else { "0" });
        }
        if s.input.pressed(KeyP) && !game.is_over() {
            paused = !paused;
        }
        // Looking away in the middle of a run pauses it too, and coming back waits for the player.
        paused |= s.input.away && game.state == State::Playing;

        for hop in wants.into_iter().filter(|_| !paused && !demo) {
            match game.state {
                State::Over(_, at) if clock.t - at > 0.6 => {
                    dawn += clock.t;
                    let seed = (s.input.time * 1000.0) as i64; // no two ponds alike
                    rows.drain().for_each(|(_, r)| s.remove(r.group));
                    (game, clock, cam_z, record) = (Game::new(seed), Clock::new(FPS), -1.4, false);
                    first = true;
                    break;
                }
                State::Over(..) => {}
                _ => {
                    if game.input(hop, clock.t) && !muted {
                        s.play(&plops[hops * 2 % 3]);
                        hops += 1;
                    }
                }
            }
        }

        // From here on it is a film: things only move from one frame to the next.
        let moves = (!paused && clock.tick(dt)) || first;
        s.unchanged = !moves && paused == was_paused;
        if moves {
            first = false;
            if demo && matches!(game.state, State::Over(_, at) if clock.t - at > 1.6) {
                dawn += clock.t;
                rows.drain().for_each(|(_, r)| s.remove(r.group));
                (game, clock, cam_z) = (Game::new(game.seed + 1), Clock::new(FPS), -1.4);
            }
            let t = clock.t;
            if demo && let Some(hop) = autopilot(&mut game, t) {
                game.input(hop, t);
            }
            let was_over = game.is_over();
            game.step(t);
            if let (State::Over(how, _), false) = (game.state, was_over) {
                record = game.score > best && !demo;
                if record {
                    best = game.score;
                    keep::save(BEST, &best.to_string());
                }
                if !muted {
                    s.play(if how == End::Splash { &splash } else { &thud });
                    if record {
                        s.play(&climb);
                    }
                }
            }

            // Rows come and go as the frog moves on.
            let pose = game.pose(t);
            let centre = (-pose.z / ROW).round() as i64;
            let near = centre - 5..=centre + 12;
            rows.retain(|i, r| near.contains(i) || { s.remove(r.group); false });
            for i in near {
                let shown = rows.entry(i).or_insert_with(|| kit.row(s, &mut game, i));
                let row = game.row(i);
                for (id, pad) in shown.pads.iter().zip(&row.pads) {
                    s[*id].turn(0.0, 0.0, 0.02 * (t * 2.3 + i as f64).sin()).pos.x = row.pad_x(pad, t); // with a slow rock on the water
                }
            }

            // The frog stands on the grass of a bank or on the leaf of a pad: over a hop between them one height becomes the other.
            let along = -pose.z / ROW;
            let ground = |r: f64| if is_bank(r as i64) { 0.3 } else { 0.17 };
            let ground = ground(along.floor()) + (ground(along.floor() + 1.0) - ground(along.floor())) * along.fract();
            let (since, over) = if let State::Over(how, at) = game.state { (t - at, Some(how)) } else { (pose.landed, None) };
            let tumble = if over == Some(End::Reeds) { pose.x.signum() * -1.3 * ease::back((since / 0.5).min(1.0)) } else { 0.0 };
            let lean = pose.air.filter(|a| *a > 0.0 && *a < 1.0).map_or(0.0, |a| (0.5 - a) * 0.5);
            s[frog].at(pose.x, ground + pose.y - pose.sink * 0.55, pose.z).turn(lean, pose.yaw, tumble).visible = pose.sink < 1.0;
            let breath = if pose.air.is_none() && over.is_none() { 1.0 + 0.025 * (t * 3.1).sin() } else { 1.0 };
            s[body].squash(pose.squash * breath);

            // One ripple on landing, two after a splash, and drops that fly up from it.
            let wet = over == Some(End::Splash);
            for (k, id) in rings.into_iter().enumerate() {
                let age = since - k as f64 * 0.18;
                let r = 0.3 + age * 1.6;
                let due = wet || over.is_none() && k == 0 && pose.air.is_none();
                s[id].at(pose.x, if wet { 0.12 } else { 0.15 }, pose.z).stretch(r, 1.0, r).visible = due && (0.0..0.6).contains(&age);
            }
            for (k, id) in drops.into_iter().enumerate() {
                let (sn, cs) = (k as f64 / 6.0 * TAU).sin_cos();
                s[id].at(pose.x + cs * since * 0.9, 0.15 + 2.4 * since - 4.8 * since * since, pose.z + sn * since * 0.9).visible = wet && since < 0.5;
            }

            // The camera goes a third of the way to the frog each frame, a little ahead of it: a dolly cranked by hand.
            cam_z += (pose.z - 1.2 - cam_z) * 0.34;
        }

        // It frames the whole width of the pond. The lamp and the fog travel with it.
        let wide = s.camera.aspect >= 1.0;
        let view = Frame { target: [0.0, 0.2, cam_z], dir: [0.0, 5.2, 6.0], tall_dir: Some([0.0, 8.0, 4.0]), width: if wide { 10.4 } else { 9.6 }, height: 6.4, fov: 32.0, tall_fov: 46.0, ..Frame::default() };
        let far = s.camera.frame(s.camera.aspect, view);
        let hour = day::at((dawn + clock.t) / DAY);
        s.fog = Some(Fog { color: hex_of(hour.fog), near: far + 2.5, far: far + 9.0 });
        s.lights.at = dvec3(0.0, 0.0, cam_z);
        hour.light(s);
        let water = Arc::new(Material { color: hour.water, ..(*kit.water.mat).clone() });
        for id in rows.values().filter_map(|r| r.water) {
            s[id].mesh.as_mut().unwrap().mat = water.clone();
        }

        signs.hang(s);
        s[signs.group].visible = !demo;
        signs.score.show(s, game.score);
        signs.best.show(s, best);
        let ended = match game.state {
            State::Over(how, at) if clock.t - at > 0.7 => Some(how),
            _ => None,
        };
        let ready = game.state == State::Ready;
        s[signs.title].visible = ready && !paused;
        s[signs.splash].visible = ended == Some(End::Splash);
        s[signs.reeds].visible = ended == Some(End::Reeds);
        s[signs.record].visible = ended.is_some() && record;
        s[signs.paused].visible = paused;
        s[signs.arrows].visible = (ready || ended.is_some()) && !paused;
        s[signs.up].size(1.0 + 0.12 * (clock.t * 5.0).sin());
    })
}

fn main() -> std::process::ExitCode {
    cli::main(&[FILM])
}
