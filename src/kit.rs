//! The clay kit: pieces, materials, eyes, the set and its lights, stop-motion time and moves.

use crate::geometry::{Geometry, Sculpt, sculpt};
use crate::scene::*;
use crate::sdf::{Bounds, Hand, Sdf, handmade, hash3, noise3};
use glam::{DMat4, DVec3, Vec3};
use rayon::prelude::*;
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

pub fn smoothstep(v: f64, lo: f64, hi: f64) -> f64 {
    let t = ((v - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

macro_rules! setters {
    ($($(#[$m:meta])* $name:ident: $t:ty),* $(,)?) => { $($(#[$m])* pub fn $name(mut self, v: $t) -> Self { self.$name = v; self })* };
}

/// How a piece of clay is finished. `m()` gives the usual, then change what you need: `m().shine(0.7).scale(6.0)`.
#[derive(Clone, Copy, Debug)]
pub struct Clay {
    /// Depth of the finger marks: 0 is perfectly smooth, 1 normal, 2 rough and hand-rolled.
    pub detail: f64,
    /// How many fingerprints show, 0..1.
    pub prints: f64,
    /// Marks per world unit.
    pub scale: f64,
    /// How far the surface crawls between frames, in world units.
    pub boil: f64,
    /// 0 is chalky new clay, 1 is clay handled warm and smooth.
    pub shine: f64,
    /// How uneven the colour is, 0..1.
    pub tint: f64,
    /// How much light soaks in.
    pub wax: f64,
    /// How much darker the hollows of the marks are, 0..1.
    pub grip: f64,
    /// Moves the marks, so pieces of one shape don't carry the same prints. Pieces take it from their seed.
    pub offset: Option<f64>,
    /// 1 for close-ups: thumbed cups that meet in soft ridges, and light through the edges. Costs more to draw.
    pub hand: f64,
    /// The geometry remembers its shape before it was bent, and the marks stay on it.
    pub rest: bool,
    pub vertex_colors: bool,
}
pub fn m() -> Clay {
    Clay { detail: 1.0, prints: 0.6, scale: 4.0, boil: 0.004, shine: 0.35, tint: 0.5, wax: 1.0, grip: 0.0, offset: None, hand: 0.0, rest: false, vertex_colors: false }
}
impl Clay {
    setters!(detail: f64, prints: f64, scale: f64, boil: f64, shine: f64, tint: f64, wax: f64, grip: f64, offset: Option<f64>, hand: f64, rest: bool, vertex_colors: bool);
    /// The clay itself, in a colour.
    pub fn color(self, c: u32) -> Material {
        let base = hex(c);
        Material {
            look: Look::Clay,
            sheen: 0.35 + self.shine * 0.4,
            sheen_roughness: 0.55,
            sheen_color: lerp(base, [1.0; 3], 0.55),
            vertex_colors: self.vertex_colors,
            clay: ClayMarks {
                detail: 0.007 * self.detail,
                prints: self.prints,
                scale: self.scale,
                boil: self.boil,
                tint: self.tint,
                wax: self.wax,
                grip: self.grip,
                offset: self.offset.unwrap_or(0.0),
                hand: self.hand,
                rest: self.rest,
            },
            ..Material::plain(c, 0.78 - self.shine * 0.3, self.shine * 0.12, 0.6)
        }
    }
}

/// Glossy beads: eyes, buttons, berries. The one shiny thing on a clay model.
pub fn bead(c: u32) -> Material {
    Material::plain(c, 0.06, 1.0, 0.08)
}
/// Light you can see: a beam, a halo, the haze over a fire.
pub fn glow(c: u32, strength: f64, edge: f64) -> Material {
    Material { look: Look::Glow, transparent: true, double_sided: true, glow: [strength, edge], ..Material::plain(c, 1.0, 0.0, 0.0) }
}

/// Colours a piece in patches: (x, y, z, normal) in the piece's own space to a linear colour.
pub type Paint = Arc<dyn Fn(f64, f64, f64, DVec3) -> Rgb + Send + Sync>;

/// How a piece is sculpted. Start from [`seed`]: `seed(3).lumps(0.5).detail(90.0)`.
#[derive(Clone)]
pub struct Piece {
    pub seed: i32,
    pub lumps: f64,
    pub dents: usize,
    pub flats: usize,
    pub detail: f64,
    pub clay: Clay,
    pub floor: Option<f64>,
    pub ao: f64,
    pub paint: Option<Paint>,
}
pub fn seed(seed: i32) -> Piece {
    Piece { seed, lumps: 1.0, dents: 2, flats: 0, detail: 48.0, clay: m(), floor: Some(0.0), ao: 1.0, paint: None }
}
impl Piece {
    setters!(lumps: f64, dents: usize, flats: usize, detail: f64, clay: Clay, ao: f64);
    /// The piece hangs in the air: no shade from a floor.
    pub fn aloft(mut self) -> Self {
        self.floor = None;
        self
    }
    pub fn floor(mut self, y: f64) -> Self {
        self.floor = Some(y);
        self
    }
    pub fn paint(mut self, f: impl Fn(f64, f64, f64, DVec3) -> Rgb + Send + Sync + 'static) -> Self {
        self.paint = Some(Arc::new(f));
        self
    }
}

/// What a piece is made of: a colour, or a clay several pieces share.
pub enum Stuff {
    Color(u32),
    Shared(Arc<Material>),
}
impl From<u32> for Stuff {
    fn from(c: u32) -> Self {
        Stuff::Color(c)
    }
}
impl From<&Arc<Material>> for Stuff {
    fn from(m: &Arc<Material>) -> Self {
        Stuff::Shared(m.clone())
    }
}

/// A shape to a ready mesh: hand-made lumps, clay, shadows on.
pub fn piece(f: impl Into<Sdf>, b: Bounds, stuff: impl Into<Stuff>, o: Piece) -> Mesh {
    let span = (b[3] - b[0]).min(b[4] - b[1]).min(b[5] - b[2]);
    let mut f = f.into();
    if o.lumps > 0.0 {
        let hand = Hand {
            seed: o.seed,
            size: (span * 0.35).max(0.12),
            amount: 0.006 * o.lumps + span * 0.008 * o.lumps,
            dents: o.dents,
            dent_size: span * 0.22,
            flats: o.flats,
        };
        f = handmade(f, hand, b);
    }
    let own = Clay { offset: o.clay.offset.or(Some(o.seed as f64 * 1.37)), vertex_colors: true, ..o.clay };
    let mat = match stuff.into() {
        _ if o.paint.is_some() => Arc::new(own.color(0xffffff)),
        Stuff::Color(c) => Arc::new(own.color(c)),
        Stuff::Shared(m) => m,
    };
    let ao = if mat.vertex_colors { o.ao } else { 0.0 };
    let mut geo = sculpt(&f, b, Sculpt { detail: o.detail, ao, ao_reach: (span * 0.28).max(0.08), floor: o.floor, ..Default::default() });
    if let Some(p) = &o.paint {
        paint_geometry(&mut geo, p.as_ref());
    }
    solid(geo, mat)
}

/// Any geometry and material as a mesh that casts and takes shadows.
pub fn solid(geo: Geometry, mat: impl Into<Arc<Material>>) -> Mesh {
    Mesh { geo: Arc::new(geo), mat: mat.into(), casts: true, receives: true }
}
/// The same, with the shadows chosen.
pub fn mesh(geo: impl Into<Arc<Geometry>>, mat: impl Into<Arc<Material>>, casts: bool, receives: bool) -> Mesh {
    Mesh { geo: geo.into(), mat: mat.into(), casts, receives }
}

/// Multiply a paint into the colours a geometry already has.
pub fn paint_geometry(g: &mut Geometry, paint: &(dyn Fn(f64, f64, f64, DVec3) -> Rgb + Send + Sync)) {
    let old = g.col.take().unwrap_or_else(|| vec![[1.0; 3]; g.pos.len()]);
    let col = (0..old.len())
        .into_par_iter()
        .map(|i| {
            let p = g.pos[i];
            let c = paint(p[0] as f64, p[1] as f64, p[2] as f64, Vec3::from(g.nrm[i]).as_dvec3());
            [0, 1, 2].map(|k| old[i][k] * c[k] as f32)
        })
        .collect();
    let mut fresh = g.clone(); // a new id: the picture has changed
    fresh.col = Some(col);
    *g = fresh;
}

impl Scene {
    /// Sculpt a piece and put it under `parent`.
    pub fn piece(&mut self, parent: Id, f: impl Into<Sdf>, b: Bounds, stuff: impl Into<Stuff>, o: Piece) -> Id {
        self.mesh(parent, piece(f, b, stuff, o))
    }
    /// A white ball with a dark bead pressed into its front, looking along +z.
    pub fn eye(&mut self, parent: Id, radius: f64) -> Id {
        self.eye_in(parent, radius, 0xf7f2e8, 0x15110e, 0.55)
    }
    pub fn eye_in(&mut self, parent: Id, radius: f64, white: u32, pupil: u32, pupil_size: f64) -> Id {
        let g = self.group(parent);
        let w = m().detail(0.4).prints(0.0).boil(0.001).shine(0.8).color(white);
        self.mesh(g, mesh(Geometry::sphere(radius, 32, 24), w, true, false));
        let p = self.mesh(g, mesh(Geometry::sphere(radius * pupil_size, 24, 16), bead(pupil), true, false));
        self[p].at(0.0, 0.0, radius * (1.0 - pupil_size * 0.55));
        g
    }
}

/// A paint for anything baked: golden on top, deep brown on ridges and the lips of cuts, pale crumb inside, flour.
pub fn baked(cut: Option<Sdf>, flour: f64, seed: i32) -> impl Fn(f64, f64, f64, DVec3) -> Rgb + Send + Sync {
    let [crust, deep, pale, crumb, white] = [0xc8843f, 0x8a4a1f, 0xe7c58c, 0xf7dcae, 0xf7f2e8].map(hex);
    move |x, y, z, n| {
        let (sm, up) = (smoothstep, n.y);
        let mut c = lerp(lerp(pale, crust, sm(up, -0.3, 0.45)), deep, 0.55 * sm(up, 0.55, 0.95) * sm(y, 0.05, 0.25));
        let mut in_cut = 0.0;
        if let Some(cut) = &cut {
            let d = cut.eval(x, y, z);
            in_cut = 1.0 - sm(d, 0.006, 0.02);
            c = lerp(c, deep, 0.8 * (1.0 - sm((d - 0.03).abs(), 0.0, 0.03)));
            c = lerp(c, crumb, in_cut);
        }
        if flour > 0.0 && up > 0.3 && in_cut < 0.5 {
            let h = 0.5 + 0.6 * noise3(x * 14.0, y * 14.0, z * 14.0, seed) + 0.25 * noise3(x * 45.0, y * 45.0, z * 45.0, seed + 3);
            let lo = 0.85 - flour * 0.6;
            c = lerp(c, white, 0.75 * sm(h, lo, lo + 0.12) * sm(up, 0.35, 0.85));
        }
        c
    }
}

/// How a [`strip`] is made.
#[derive(Clone, Copy, Debug)]
pub struct Strip {
    pub start: f64,
    pub lumps: f64,
    pub size: f64,
    pub seed: i32,
    pub shade: f64,
    pub spacing: f64,
}
impl Default for Strip {
    fn default() -> Self {
        Strip { start: 0.0, lumps: 0.025, size: 0.3, seed: 1, shade: 0.3, spacing: 0.04 }
    }
}
/// A long run of clay (a river bank, a road, a wall): a cross section swept along z. Strips laid end to end join
/// with no seam.
pub fn strip(profile: &[[f64; 2]], length: f64, o: Strip) -> Geometry {
    let mut pts = vec![];
    for w in profile.windows(2) {
        let ([ax, ay], [bx, by]) = (w[0], w[1]);
        let n = (((bx - ax).hypot(by - ay) / o.spacing).ceil() as usize).max(1);
        pts.extend((0..n).map(|k| [ax + (bx - ax) * k as f64 / n as f64, ay + (by - ay) * k as f64 / n as f64]));
    }
    pts.push(*profile.last().expect("strip needs a profile"));
    let cols = pts.len();
    let out: Vec<[f64; 2]> = (0..cols)
        .map(|i| {
            let (a, b) = (pts[i.saturating_sub(1)], pts[(i + 1).min(cols - 1)]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let l = dx.hypot(dy).max(1e-12);
            [-dy / l, dx / l]
        })
        .collect();
    let (y0, y1) = pts.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| (a.min(p[1]), b.max(p[1])));
    let rows = ((length / o.spacing).ceil() as usize).max(1);
    // One extra ring past each end gives the end rings the normals their neighbours will have.
    let mut pos = vec![];
    for r in 0..rows + 3 {
        let z = o.start + (r as f64 - 1.0) * length / rows as f64;
        for ([x, y], [nx, ny]) in pts.iter().zip(&out) {
            let (u, v, w) = (x / o.size, y / o.size, z / o.size);
            let d = o.lumps * (noise3(u, v, w, o.seed) * 0.7 + noise3(u * 2.3, v * 2.3, w * 2.3, o.seed + 9) * 0.3);
            pos.push([(x + nx * d) as f32, (y + ny * d) as f32, z as f32]);
        }
    }
    let index = |n: usize| {
        let c32 = cols as u32;
        (0..n as u32).flat_map(move |r| (0..c32 - 1).flat_map(move |c| { let a = r * c32 + c; [a, a + c32, a + 1, a + 1, a + c32, a + c32 + 1] })).collect::<Vec<u32>>()
    };
    let mut all = Geometry::new(pos, vec![], index(rows + 2));
    all.compute_normals();
    let keep = cols..(rows + 2) * cols;
    let g = Geometry::new(all.pos[keep.clone()].to_vec(), all.nrm[keep].to_vec(), index(rows));
    g.color_by(|_, y, _| {
        let a = 1.0 - o.shade * (1.0 - ((y - y0) / (y1 - y0).max(1e-9)).clamp(0.0, 1.0)).powi(2);
        [a, a * 0.985 + 0.01 * (1.0 - a), a * 0.97]
    })
}
/// A slab profile for [`strip`] with its edges rolled over.
pub fn rounded_profile(width: f64, height: f64, roll: f64, steps: usize) -> Vec<[f64; 2]> {
    let mut out = vec![[0.0, -0.02]];
    for (cx, from) in [(roll, PI), (width - roll, PI / 2.0)] {
        out.extend((0..=steps).map(|i| {
            let a = from - i as f64 / steps as f64 * PI / 2.0;
            [cx + a.cos() * roll, height - roll + a.sin() * roll]
        }));
    }
    out.push([width, -0.02]);
    out
}

// ---- The set.

pub const LIGHT_NAMES: [&str; 8] = ["studio", "morning", "golden", "overcast", "rainy", "night", "candle", "snow"];

struct Rig(u32, f64, [f64; 3], u32, u32, f64, u32, f64, f64);
fn rig(name: &str) -> Option<Rig> {
    // key colour, intensity, direction; fill sky, ground, intensity; rim colour, intensity; exposure
    Some(match name {
        "studio" => Rig(0xfff1e2, 2.6, [-2.2, 4.2, 3.0], 0xfff6ec, 0xd9b89c, 1.25, 0xdfeaff, 1.1, 1.0),
        "morning" => Rig(0xffe2bc, 2.8, [-4.0, 2.6, 2.4], 0xe9f0ff, 0xd8b894, 1.1, 0xfff0d4, 0.9, 1.0),
        "golden" => Rig(0xffb46e, 3.0, [4.2, 1.8, 1.6], 0xb9c8ff, 0xc98c60, 0.9, 0xffd29a, 1.4, 1.0),
        "overcast" => Rig(0xf2f2f0, 1.4, [-1.0, 5.0, 1.5], 0xf4f4f2, 0xc9c2b8, 1.8, 0xffffff, 0.4, 1.05),
        "rainy" => Rig(0xc7d3df, 1.7, [-1.6, 5.2, 2.0], 0xa9bcca, 0x7e8a84, 1.5, 0xcfe0ee, 0.7, 0.94),
        "night" => Rig(0xa8c4ff, 1.1, [3.0, 4.0, -1.5], 0x3a4a78, 0x2a2230, 0.7, 0x9fb8ff, 1.6, 1.1),
        "candle" => Rig(0xffbe84, 2.8, [-3.2, 1.4, 1.2], 0x4a4660, 0x40281c, 0.25, 0xffb070, 0.6, 1.0),
        "snow" => Rig(0xfffdfa, 3.0, [-2.6, 3.4, 2.6], 0xdce9ff, 0x9db8e6, 1.2, 0xe8f1ff, 1.1, 1.05),
        _ => return None,
    })
}

#[derive(Clone, Debug)]
pub struct Set {
    pub backdrop: u32,
    /// A round mat of another colour under the subject.
    pub floor: Option<u32>,
    /// Width of the usable floor.
    pub size: f64,
    /// Whether the paper curves up into a wall behind.
    pub sweep: bool,
    pub back: Option<f64>,
    pub shadow_size: Option<f64>,
    /// How wide the key lamp is for its distance. 0 keeps one softness everywhere, 0.1 is a softbox.
    pub lamp_size: f64,
    /// The pool of light on the backdrop.
    pub pool: f64,
}
impl Default for Set {
    fn default() -> Self {
        Set { backdrop: 0xead2bd, floor: None, size: 6.0, sweep: true, back: None, shadow_size: None, lamp_size: 0.0, pool: 1.0 }
    }
}

/// Put a backdrop and a light rig into an empty scene.
pub fn clay_set(s: &mut Scene, o: &Set, light: &str) -> Result<(), String> {
    let root = s.group(ROOT);
    s[root].name = "claySet".into();
    let size = o.size;
    let back = o.back.unwrap_or(size * 0.45);
    let geo = if o.sweep { sweep(size * 2.4, size * 1.4, size * 0.5, size * 1.6, 48, back) } else { Geometry::sheet(size * 2.4, size * 2.8, 1, 1) };
    let pool = o.pool * if matches!(light, "night" | "rainy") { 0.6 } else { 1.0 };
    let geo = geo.color_by(|x, y, z| {
        let d = ((x / (size * 1.05)).powi(2) + ((y - size * 0.22) / (size * 0.85)).powi(2) + ((z + back * 0.6) / (size * 1.25)).powi(2)).sqrt();
        let a = 1.06 - 0.36 * pool * (d - 0.3).clamp(0.0, 1.0).powf(1.4);
        [a, a, a * (1.0 + 0.03 * pool * (1.0 - a))]
    });
    let paper = m().detail(0.5).prints(0.15).scale(1.2).boil(0.0015).shine(0.1).tint(0.35).wax(0.3).vertex_colors(true);
    s.backdrop = s.mesh(root, mesh(geo, paper.color(o.backdrop), false, true));
    s.set = root;
    if let Some(c) = o.floor {
        // A hair above the paper; it must not boil, or the jitter would push it under.
        let mat = Material { offset_depth: true, ..m().detail(0.8).scale(2.2).shine(0.15).boil(0.0).color(c) };
        let f = s.mesh(root, mesh(Geometry::disc(size * 0.62, 96), mat, false, true));
        s[f].at(0.0, 0.004, 0.0);
    }
    let Rig(kc, ki, kd, fs, fg, fi, rc, ri, exposure) =
        rig(light).ok_or_else(|| format!("Unknown --light {light}. Use {}.", LIGHT_NAMES.join(", ")))?;
    let times = |c: u32, k: f64| hex(c).map(|v| v * k);
    let ss = o.shadow_size.unwrap_or(size * 0.7);
    let key_pos = DVec3::from(kd) * size / 4.0;
    let soft = o.lamp_size > 0.0;
    let far = key_pos.length();
    s.lights = Lights {
        key: times(kc, ki),
        key_pos,
        at: DVec3::ZERO,
        sky: times(fs, fi),
        ground: times(fg, fi),
        rim: times(rc, ri),
        rim_pos: DVec3::new(-kd[0] * 0.6, kd[1] * 0.8, -kd[2].abs() - 2.0) * size / 4.0,
        exposure,
        shadow: if soft { [ss, (far - 1.6 * ss).max(0.1), far + 1.6 * ss] } else { [ss, 0.1, size * 6.0] },
        shadow_bias: if soft { -0.0006 } else { -0.0004 },
        shadow_normal_bias: if soft { 0.004 } else { 0.02 },
        lamp: [o.lamp_size * 1.6, o.lamp_size * 1.6 / (2.0 * ss)],
    };
    Ok(())
}

/// A flat floor that runs back past the subject and curves up into a wall, like paper in a photo studio.
fn sweep(width: f64, depth: f64, radius: f64, height: f64, segs: usize, back: f64) -> Geometry {
    let mut prof = vec![[depth, 0.0], [-back, 0.0]];
    prof.extend((1..=segs).map(|i| {
        let a = i as f64 / segs as f64 * PI / 2.0;
        [-back - a.sin() * radius, radius - a.cos() * radius]
    }));
    prof.push([-back - radius, height]);
    let cols = 32u32;
    let pos = prof.iter().flat_map(|[z, y]| (0..=cols).map(move |c| [(-width / 2.0 + c as f64 / cols as f64 * width) as f32, *y as f32, *z as f32])).collect();
    let mut idx = vec![];
    for r in 0..prof.len() as u32 - 1 {
        for c in 0..cols {
            let a = r * (cols + 1) + c;
            let d = a + cols + 1;
            idx.extend([a, a + 1, d, a + 1, d + 1, d]);
        }
    }
    let mut g = Geometry::new(pos, vec![], idx);
    g.compute_normals();
    g
}

// ---- Time and moves.

/// A clock that only advances in whole frames: 12 a second is "on twos", the classic look.
#[derive(Clone, Copy, Debug)]
pub struct Clock {
    pub fps: f64,
    pub t: f64,
    pub frame: i64,
    pub real: f64,
}
impl Clock {
    pub fn new(fps: f64) -> Self {
        Clock { fps, t: 0.0, frame: 0, real: 0.0 }
    }
    /// Advance by real seconds. True when a new frame is due.
    pub fn tick(&mut self, dt: f64) -> bool {
        self.real += dt;
        // A time worked out in floating point can land a hair below its frame, so allow a millionth of one.
        let f = (self.real * self.fps + 1e-6).floor() as i64;
        if f == self.frame {
            return false;
        }
        self.frame = f;
        self.t = f as f64 / self.fps;
        true
    }
    pub fn set(&mut self, seconds: f64) {
        self.real = seconds;
        self.frame = -1;
        self.tick(0.0);
    }
}

pub mod ease {
    pub fn in_out(t: f64) -> f64 {
        if t < 0.5 { 2.0 * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(2) / 2.0 }
    }
    pub fn out(t: f64) -> f64 {
        1.0 - (1.0 - t) * (1.0 - t)
    }
    /// Past the mark and back.
    pub fn back(t: f64) -> f64 {
        let c = 1.6;
        1.0 + (c + 1.0) * (t - 1.0).powi(3) + c * (t - 1.0).powi(2)
    }
}

/// A hop at time t: crouch, stretch in the air, squash on landing, settle. Returns (height, squash).
pub fn hop(t: f64, dur: f64, height: f64) -> (f64, f64) {
    let p = t.rem_euclid(dur) / dur;
    if p < 0.18 {
        (0.0, 1.0 - 0.22 * (p / 0.18 * PI / 2.0).sin())
    } else if p < 0.72 {
        let q = (p - 0.18) / 0.54;
        (height * 4.0 * q * (1.0 - q), 1.0 + 0.16 * (q * PI).sin() * if q < 0.5 { 1.0 } else { 0.6 })
    } else {
        let q = (p - 0.72) / 0.28;
        (0.0, 1.0 - 0.25 * (q * PI).sin() * (1.0 - q * 0.5))
    }
}

/// What the camera should hold, for any shape of screen.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub target: [f64; 3],
    pub dir: [f64; 3],
    pub width: f64,
    pub height: f64,
    pub fov: f64,
    pub tall_fov: f64,
    pub tall_dir: Option<[f64; 3]>,
    pub tall_target: Option<[f64; 3]>,
    pub tall_width: Option<f64>,
    pub tall_height: Option<f64>,
}
impl Default for Frame {
    fn default() -> Self {
        Frame { target: [0.0; 3], dir: [0.0, 0.5, 1.0], width: 4.0, height: 3.0, fov: 30.0, tall_fov: 40.0, tall_dir: None, tall_target: None, tall_width: None, tall_height: None }
    }
}
impl Camera {
    /// Back off along `dir` until a width x height window round the target fits. Returns the distance.
    pub fn frame(&mut self, aspect: f64, f: Frame) -> f64 {
        let tall = aspect < 1.0;
        let pick = |a: Option<f64>, b: f64| if tall { a.unwrap_or(b) } else { b };
        let dir = if tall { f.tall_dir.unwrap_or(f.dir) } else { f.dir };
        let target = DVec3::from(if tall { f.tall_target.unwrap_or(f.target) } else { f.target });
        let (w, h) = (pick(f.tall_width, f.width), pick(f.tall_height, f.height));
        self.fov = if tall { f.tall_fov } else { f.fov };
        self.aspect = aspect;
        let v = (self.fov.to_radians() / 2.0).tan();
        let dist = (h / 2.0 / v).max(w / 2.0 / (v * aspect));
        self.pos = target + DVec3::from(dir).normalize() * dist;
        self.target = target;
        dist
    }
    fn project(&self, p: DVec3) -> DVec3 {
        (self.projection() * self.view()).project_point3(p)
    }
    /// How far ahead the camera sees from `from` along `along`.
    pub fn reach(&self, from: DVec3, along: DVec3, max: f64) -> f64 {
        let (d, mut far, mut s) = (along.normalize(), 0.0, 0.0);
        while s <= max {
            let p = self.project(from + d * s);
            if p.x.abs() > 1.0 || p.y.abs() > 1.0 || p.z > 1.0 {
                break;
            }
            far = s;
            s += 0.05;
        }
        far
    }
}
/// The share of `back`'s place on screen that `front` covers. Over 0.3 the one behind stops reading.
pub fn overlap(s: &Scene, front: Id, back: Id) -> f64 {
    let rect = |id: Id| {
        let (lo, hi) = s.bounds(id);
        (0..8).fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |r, k| {
            let pick = |bit: usize, a: f64, b: f64| if k & bit > 0 { b } else { a };
            let v = s.camera.project(DVec3::new(pick(1, lo.x, hi.x), pick(2, lo.y, hi.y), pick(4, lo.z, hi.z)));
            [r[0].min(v.x), r[1].min(v.y), r[2].max(v.x), r[3].max(v.y)]
        })
    };
    let (a, b) = (rect(front), rect(back));
    let w = (a[2].min(b[2]) - a[0].max(b[0])).max(0.0);
    let h = (a[3].min(b[3]) - a[1].max(b[1])).max(0.0);
    w * h / ((b[2] - b[0]) * (b[3] - b[1])).max(1e-9)
}

// ---- A sea of clay.

#[derive(Clone, Copy, Debug)]
pub struct Swell {
    /// The way the waves travel, in x and z.
    pub dir: [f64; 2],
    pub length: f64,
    pub height: f64,
    pub sharp: f64,
    pub lean: f64,
    /// Crests that pass a point per loop, if not worked out from the length.
    pub turns: Option<f64>,
}
#[derive(Clone, Debug)]
pub struct Sea {
    pub width: f64,
    pub depth: f64,
    pub spacing: f64,
    pub seconds: f64,
    pub cycles: f64,
    pub seed: i32,
    pub swells: Vec<Swell>,
    /// Circles [x, z, radius] where waves break.
    pub shores: Vec<[f64; 3]>,
    pub foam: f64,
    /// Troughs, body, the lit face near the top, and foam.
    pub colors: [u32; 4],
    pub clay: Clay,
}
impl Default for Sea {
    fn default() -> Self {
        Sea {
            width: 12.0,
            depth: 10.0,
            spacing: 0.07,
            seconds: 4.0,
            cycles: 1.0,
            seed: 1,
            swells: vec![
                Swell { dir: [0.0, 1.0], length: 1.8, height: 0.16, sharp: 0.7, lean: 0.5, turns: None },
                Swell { dir: [0.45, 1.0], length: 1.1, height: 0.07, sharp: 0.4, lean: 0.3, turns: None },
            ],
            shores: vec![],
            foam: 0.55,
            colors: [0x1f3c5c, 0x3f6f97, 0x86b3cf, 0xf1f4f2],
            clay: m().shine(0.75).scale(2.5).prints(0.15).wax(0.4),
        }
    }
}
struct Wave {
    dx: f64,
    dz: f64,
    k: f64,
    h: f64,
    sharp: f64,
    lean: f64,
    om: f64,
    ph: f64,
}
impl Wave {
    fn crest(&self, x: f64, z: f64, t: f64) -> f64 {
        (0.5 + 0.5 * (self.k * (x * self.dx + z * self.dz) - self.om * t + self.ph).cos()).powf(1.0 + self.sharp * 3.0)
    }
}
impl Sea {
    fn waves(&self) -> Vec<Wave> {
        let first = self.swells[0].length;
        let wave = |(i, w): (usize, &Swell)| {
            let l = w.dir[0].hypot(w.dir[1]).max(1e-12);
            let turns = w.turns.unwrap_or_else(|| (self.cycles * (first / w.length).sqrt()).round().max(1.0));
            Wave { dx: w.dir[0] / l, dz: w.dir[1] / l, k: TAU / w.length, h: w.height, sharp: w.sharp, lean: w.lean, om: TAU * turns / self.seconds, ph: hash3(i as i64, 7, 3, self.seed) * TAU }
        };
        self.swells.iter().enumerate().map(wave).collect()
    }
    /// Height of the water at (x, z), to float a boat on or time a splash.
    pub fn height_at(&self, x: f64, z: f64, t: f64) -> f64 {
        self.waves().iter().map(|w| w.h * w.crest(x, z, t)).sum()
    }
    /// The surface at time t. Call it from `update` and put it in the sea's mesh.
    pub fn pose(&self, t: f64) -> Geometry {
        let waves = self.waves();
        let top = waves.iter().map(|w| w.h).sum::<f64>().max(1e-9);
        let lift: Vec<f64> = self.shores.iter().map(|s| self.height_at(s[0], s[1] + s[2], t) / top).collect();
        let cells = |l: f64| ((l / self.spacing).round() as usize).max(2);
        let mut g = Geometry::sheet(self.width, self.depth, cells(self.width), cells(self.depth));
        let [deep, mid, crest, white] = self.colors.map(hex);
        let sd = self.seed;
        let made: Vec<([f32; 3], [f32; 3])> = g
            .pos
            .par_iter()
            .map(|p| {
                let (x, z) = (p[0] as f64, p[2] as f64);
                let lump = 0.012 * (noise3(x * 2.2, 0.0, z * 2.2, sd + 3) - 0.5) + 0.006 * (noise3(x * 6.0, 1.0, z * 6.0, sd + 5) - 0.5);
                let grain = noise3(x * 5.5, 2.0, z * 5.5, sd + 11) * 0.65 + noise3(x * 13.0, 3.0, z * 13.0, sd + 13) * 0.35;
                let (mut y, mut ox, mut oz) = (0.0, 0.0, 0.0);
                for w in &waves {
                    let c = w.crest(x, z, t);
                    y += w.h * c;
                    // The crest's top runs ahead of its base, as a wave about to break does.
                    let push = w.lean * w.h * c * c * 0.9;
                    ox += w.dx * push;
                    oz += w.dz * push;
                }
                let h = y / top;
                let c = if h < 0.5 { lerp(deep, mid, h / 0.5) } else { lerp(mid, crest, ((h - 0.5) / 0.4).min(1.0)) };
                let mut foam = (h - (1.0 - self.foam * 0.5)) / 0.06 + (grain - 0.5) * 3.5;
                for (s, l) in self.shores.iter().zip(&lift) {
                    let reach = 0.12 + 0.28 * self.foam * (0.35 + l);
                    foam = foam.max((reach - ((x - s[0]).hypot(z - s[1]) - s[2])) / 0.05 + (grain - 0.5) * 4.0);
                }
                ([(x + ox) as f32, (y + lump) as f32, (z + oz) as f32], lerp(c, white, foam.clamp(0.0, 1.0)).map(|v| v as f32))
            })
            .collect();
        let (pos, col): (Vec<_>, Vec<_>) = made.into_iter().unzip();
        g.pos = pos;
        g.compute_normals();
        g.with_colors(col)
    }
    pub fn mesh(&self) -> Mesh {
        mesh(self.pose(0.0), self.clay.vertex_colors(true).color(0xffffff), false, true)
    }
}

/// Where a point ends up after a turn about y.
pub fn turned_y(p: DVec3, a: f64) -> DVec3 {
    DMat4::from_rotation_y(a).transform_vector3(p)
}
