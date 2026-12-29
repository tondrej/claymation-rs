//! Words and logos in clay.
//!
//! Letters come from a small built-in stroke font: A to Z, 0 to 9, common punctuation and $ € £ ¥; lower case is
//! drawn as upper case. Each stroke is a centreline, so one font gives a rolled coil or a flat slab. Anything else,
//! such as another script or a brand mark, goes through an SVG path and [`logo`].
//!
//! Everything stands upright in the xy plane, facing +z, with its base on y = 0.

use crate::kit::{Clay, Piece, m, piece, seed};
use crate::scene::{Id, Mesh, Scene};
use crate::sdf::{Bounds, Sdf, noise3};
use std::f64::consts::TAU;

type P = [f64; 2];
type Stroke = Vec<P>;

/// The characters the font can draw.
pub const GLYPHS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ♥0123456789.,!?'\"-+:/&#*$€£¥()";

fn arc(cx: f64, cy: f64, rx: f64, ry: f64, a0: f64, a1: f64) -> Stroke {
    let steps = (((a1 - a0).abs() / 12.0).ceil() as usize).max(4);
    (0..=steps)
        .map(|i| {
            let a = (a0 + (a1 - a0) * (i as f64 / steps as f64)).to_radians();
            [cx + a.cos() * rx, cy + a.sin() * ry]
        })
        .collect()
}
/// Points and arcs joined into one stroke.
macro_rules! cat {
    ($($p:expr),* $(,)?) => {{ let mut s: Stroke = vec![]; $(s.extend($p);)* s }};
}
fn p(x: f64, y: f64) -> Stroke {
    vec![[x, y]]
}
fn l<const N: usize>(pts: [P; N]) -> Stroke {
    pts.to_vec()
}

/// Width and strokes of a letter: cap height 1, baseline y = 0.
#[rustfmt::skip]
fn glyph(ch: char) -> Option<(f64, Vec<Stroke>)> {
    let six = || cat!(arc(0.34, 0.5, 0.32, 0.5, 72., 180.), arc(0.32, 0.3, 0.3, 0.3, 180., 540.));
    Some(match ch {
        'A' => (0.7, vec![l([[0., 0.], [0.35, 1.], [0.7, 0.]]), l([[0.14, 0.36], [0.56, 0.36]])]),
        'B' => (0.62, vec![cat!(l([[0., 0.], [0., 1.], [0.3, 1.]]), arc(0.3, 0.75, 0.26, 0.25, 90., -90.), p(0., 0.5)), cat!(p(0.3, 0.5), arc(0.33, 0.25, 0.29, 0.25, 90., -90.), p(0., 0.))]),
        'C' => (0.7, vec![arc(0.4, 0.5, 0.4, 0.5, 42., 318.)]),
        'D' => (0.66, vec![cat!(l([[0., 0.], [0., 1.], [0.24, 1.]]), arc(0.24, 0.5, 0.42, 0.5, 90., -90.), p(0., 0.))]),
        'E' => (0.56, vec![l([[0.56, 1.], [0., 1.], [0., 0.], [0.56, 0.]]), l([[0., 0.52], [0.44, 0.52]])]),
        'F' => (0.54, vec![l([[0.54, 1.], [0., 1.], [0., 0.]]), l([[0., 0.52], [0.42, 0.52]])]),
        'G' => (0.76, vec![cat!(arc(0.4, 0.5, 0.4, 0.5, 42., 360.), p(0.46, 0.5))]),
        'H' => (0.62, vec![l([[0., 0.], [0., 1.]]), l([[0.62, 0.], [0.62, 1.]]), l([[0., 0.52], [0.62, 0.52]])]),
        'I' => (0., vec![l([[0., 0.], [0., 1.]])]),
        'J' => (0.48, vec![cat!(p(0.48, 1.), arc(0.24, 0.3, 0.24, 0.3, 0., -180.))]),
        'K' => (0.6, vec![l([[0., 0.], [0., 1.]]), l([[0.58, 1.], [0.02, 0.42]]), l([[0.2, 0.6], [0.6, 0.]])]),
        'L' => (0.52, vec![l([[0., 1.], [0., 0.], [0.52, 0.]])]),
        'M' => (0.78, vec![l([[0., 0.], [0., 1.], [0.39, 0.34], [0.78, 1.], [0.78, 0.]])]),
        'N' => (0.64, vec![l([[0., 0.], [0., 1.], [0.64, 0.], [0.64, 1.]])]),
        'O' => (0.84, vec![arc(0.42, 0.5, 0.42, 0.5, 90., 450.)]),
        'P' => (0.58, vec![cat!(l([[0., 0.], [0., 1.], [0.3, 1.]]), arc(0.3, 0.72, 0.28, 0.28, 90., -90.), p(0., 0.44))]),
        'Q' => (0.86, vec![arc(0.42, 0.5, 0.42, 0.5, 90., 450.), l([[0.52, 0.24], [0.86, -0.04]])]),
        'R' => (0.62, vec![cat!(l([[0., 0.], [0., 1.], [0.3, 1.]]), arc(0.3, 0.72, 0.28, 0.28, 90., -90.), p(0., 0.44)), l([[0.28, 0.44], [0.62, 0.]])]),
        'S' => (0.6, vec![cat!(arc(0.3, 0.74, 0.28, 0.26, 25., 270.), arc(0.3, 0.25, 0.3, 0.25, 90., -155.))]),
        'T' => (0.66, vec![l([[0., 1.], [0.66, 1.]]), l([[0.33, 1.], [0.33, 0.]])]),
        'U' => (0.62, vec![cat!(p(0., 1.), arc(0.31, 0.33, 0.31, 0.33, 180., 360.), p(0.62, 1.))]),
        'V' => (0.68, vec![l([[0., 1.], [0.34, 0.], [0.68, 1.]])]),
        'W' => (0.94, vec![l([[0., 1.], [0.23, 0.], [0.47, 0.72], [0.71, 0.], [0.94, 1.]])]),
        'X' => (0.64, vec![l([[0., 1.], [0.64, 0.]]), l([[0., 0.], [0.64, 1.]])]),
        'Y' => (0.66, vec![l([[0., 1.], [0.33, 0.48], [0.66, 1.]]), l([[0.33, 0.48], [0.33, 0.]])]),
        'Z' => (0.6, vec![l([[0., 1.], [0.6, 1.], [0., 0.], [0.62, 0.]])]),
        '♥' => (0.8, vec![cat!(l([[0.4, 0.02], [0.08, 0.44]]), arc(0.21, 0.62, 0.2, 0.22, 205., 30.), p(0.4, 0.62), arc(0.59, 0.62, 0.2, 0.22, 150., -25.), l([[0.72, 0.44], [0.4, 0.02]]))]),
        '0' => (0.62, vec![arc(0.31, 0.5, 0.31, 0.5, 90., 450.)]),
        '1' => (0.3, vec![l([[0., 0.76], [0.28, 1.], [0.28, 0.]])]),
        '2' => (0.6, vec![cat!(arc(0.3, 0.7, 0.29, 0.3, 160., -25.), l([[0., 0.], [0.62, 0.]]))]),
        '3' => (0.58, vec![cat!(arc(0.28, 0.75, 0.27, 0.25, 150., -90.), arc(0.29, 0.25, 0.29, 0.25, 90., -150.))]),
        '4' => (0.64, vec![l([[0.48, 0.], [0.48, 1.], [0., 0.32], [0.64, 0.32]])]),
        '5' => (0.6, vec![cat!(l([[0.58, 1.], [0.08, 1.], [0.04, 0.56]]), arc(0.3, 0.33, 0.3, 0.33, 140., -150.))]),
        '6' => (0.64, vec![six()]),
        '7' => (0.6, vec![l([[0., 1.], [0.6, 1.], [0.2, 0.]])]),
        '8' => (0.6, vec![arc(0.3, 0.76, 0.24, 0.24, -90., 270.), arc(0.3, 0.26, 0.3, 0.26, 90., 450.)]),
        '9' => (0.64, vec![six().into_iter().map(|[x, y]| [0.66 - x, 1. - y]).collect()]),
        '.' => (0., vec![p(0., 0.02)]),
        ',' => (0.1, vec![l([[0.1, 0.08], [0.02, -0.2]])]),
        '!' => (0., vec![l([[0., 1.], [0., 0.32]]), p(0., 0.02)]),
        '?' => (0.54, vec![cat!(arc(0.27, 0.72, 0.27, 0.28, 155., -90.), p(0.27, 0.3)), p(0.27, 0.02)]),
        '\'' => (0., vec![l([[0., 1.], [0., 0.74]])]),
        '"' => (0.26, vec![l([[0., 1.], [0., 0.74]]), l([[0.26, 1.], [0.26, 0.74]])]),
        '-' => (0.4, vec![l([[0., 0.46], [0.4, 0.46]])]),
        '+' => (0.54, vec![l([[0., 0.46], [0.54, 0.46]]), l([[0.27, 0.19], [0.27, 0.73]])]),
        ':' => (0., vec![p(0., 0.64), p(0., 0.04)]),
        '/' => (0.46, vec![l([[0., 0.], [0.46, 1.]])]),
        '&' => (0.72, vec![cat!(l([[0.72, 0.], [0.12, 0.66]]), arc(0.28, 0.8, 0.2, 0.2, 220., -40.), p(0.06, 0.32), arc(0.3, 0.24, 0.26, 0.24, 160., 330.), p(0.66, 0.4))]),
        '#' => (0.62, vec![l([[0.18, 0.], [0.26, 1.]]), l([[0.42, 0.], [0.5, 1.]]), l([[0., 0.32], [0.62, 0.32]]), l([[0.02, 0.68], [0.64, 0.68]])]),
        '*' => (0.46, vec![l([[0.23, 0.98], [0.23, 0.5]]), l([[0.02, 0.86], [0.44, 0.62]]), l([[0.02, 0.62], [0.44, 0.86]])]),
        '$' => (0.64, vec![cat!(arc(0.32, 0.68, 0.3, 0.2, 25., 270.), arc(0.32, 0.28, 0.32, 0.2, 90., -155.)), l([[0.32, 1.], [0.32, 0.]])]),
        '€' => (0.8, vec![arc(0.5, 0.5, 0.4, 0.5, 42., 318.), l([[0., 0.63], [0.54, 0.63]]), l([[0., 0.37], [0.54, 0.37]])]),
        '£' => (0.6, vec![cat!(arc(0.36, 0.74, 0.22, 0.26, 20., 180.), l([[0.17, 0.3], [0., 0.], [0.6, 0.]])), l([[0., 0.46], [0.42, 0.46]])]),
        '¥' => (0.66, vec![l([[0., 1.], [0.33, 0.52], [0.66, 1.]]), l([[0.33, 0.52], [0.33, 0.]]), l([[0.04, 0.48], [0.62, 0.48]]), l([[0.04, 0.23], [0.62, 0.23]])]),
        '(' => (0.18, vec![arc(0.5, 0.5, 0.5, 0.62, 145., 215.)]),
        ')' => (0.18, vec![arc(-0.32, 0.5, 0.5, 0.62, 35., -35.)]),
        c => {
            let mut up = c.to_uppercase();
            return match (up.next(), up.next()) {
                (Some(u), None) if u != c => glyph(u),
                _ => None,
            };
        }
    })
}

// ---- Flat shapes are drawn once into a grid of distances and read back with bilinear filtering, so a word costs
// no more to sculpt than a ball.

struct Grid {
    x0: f64,
    y0: f64,
    cell: f64,
    nx: usize,
    ny: usize,
    band: f64,
    d: Vec<f32>,
}
impl Grid {
    fn new([x0, y0, x1, y1]: [f64; 4], cell: f64, band: f64) -> Self {
        let (nx, ny) = (((x1 - x0) / cell).ceil() as usize + 1, ((y1 - y0) / cell).ceil() as usize + 1);
        Grid { x0, y0, cell, nx, ny, band, d: vec![band as f32; nx * ny] }
    }
    /// Distance to a polyline, kept in `out` where it is nearer than what is there.
    fn draw(&self, pts: &[P], out: &mut [f32]) {
        let &Grid { x0, y0, cell, nx, ny, band, .. } = self;
        let low = |v: f64, o: f64| (((v - band - o) / cell).floor()).max(0.0) as usize;
        let high = |v: f64, o: f64, n: usize| (((v + band - o) / cell).ceil()).min(n as f64 - 1.0) as usize;
        let mut seg = |a: P, b: P| {
            let (bx, by) = (b[0] - a[0], b[1] - a[1]);
            let bb = bx * bx + by * by;
            for j in low(a[1].min(b[1]), y0)..=high(a[1].max(b[1]), y0, ny) {
                for i in low(a[0].min(b[0]), x0)..=high(a[0].max(b[0]), x0, nx) {
                    let (px, py) = (x0 + i as f64 * cell - a[0], y0 + j as f64 * cell - a[1]);
                    let h = if bb > 0.0 { ((px * bx + py * by) / bb).clamp(0.0, 1.0) } else { 0.0 };
                    let d = (px - bx * h).hypot(py - by * h) as f32;
                    let o = &mut out[i + nx * j];
                    *o = o.min(d);
                }
            }
        };
        if pts.len() == 1 {
            seg(pts[0], pts[0]);
        }
        for w in pts.windows(2) {
            seg(w[0], w[1]);
        }
    }
    fn at(&self, x: f64, y: f64) -> f64 {
        let (fx, fy) = ((x - self.x0) / self.cell, (y - self.y0) / self.cell);
        let (mx, my) = (self.nx as f64 - 1.0, self.ny as f64 - 1.0);
        if fx < 0.0 || fy < 0.0 || fx > mx || fy > my {
            // Outside: at least the band and growing, so it never reads as near.
            let (ox, oy) = ((-fx).max(fx - mx).max(0.0), (-fy).max(fy - my).max(0.0));
            return self.band + (ox * self.cell).hypot(oy * self.cell);
        }
        let (i, j) = ((fx as usize).min(self.nx - 2), (fy as usize).min(self.ny - 2));
        let (u, v, k) = (fx - i as f64, fy - j as f64, i + self.nx * j);
        let d = |k: usize| self.d[k] as f64;
        (d(k) * (1.0 - u) + d(k + 1) * u) * (1.0 - v) + (d(k + self.nx) * (1.0 - u) + d(k + self.nx + 1) * u) * v
    }
}
/// Joins strokes with a small fillet, as a coil pressed onto another fills the corner.
fn smin(a: f64, b: f64, k: f64) -> f64 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}
/// A flat shape at distance `d`, pulled out to half thickness h with its edges rolled over by r.
fn extrude(d: f64, z: f64, h: f64, r: f64) -> f64 {
    let r = r.min(h * 0.98);
    let (wx, wy) = (d + r, z.abs() - h + r);
    wx.max(wy).min(0.0) + wx.max(0.0).hypot(wy.max(0.0)) - r
}

// ---- Text.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    /// Rolled snakes of clay.
    Coil,
    /// Cut from a pressed sheet, like cookie dough.
    Slab,
    /// A slab rounded right over.
    Puffy,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Align {
    Left,
    Center,
    Right,
}
#[derive(Clone, Copy, Debug)]
pub struct Text {
    /// Cap height in world units.
    pub size: f64,
    pub style: Style,
    /// Stroke radius as a share of the cap height: 0.05 is thin, 0.14 chunky.
    pub weight: f64,
    /// Slab thickness as a share of the cap height.
    pub depth: f64,
    /// Gap between letters as a share of the cap height, on top of the strokes' own width.
    pub spacing: f64,
    /// How hand-placed the letters look; 0 for none.
    pub wobble: f64,
    pub align: Align,
    pub line_height: f64,
    pub seed: i32,
    pub lumps: f64,
    pub dents: usize,
    pub detail: Option<f64>,
    pub clay: Clay,
}
impl Default for Text {
    fn default() -> Self {
        Text { size: 1.0, style: Style::Coil, weight: 0.09, depth: 0.26, spacing: 0.14, wobble: 1.0, align: Align::Center, line_height: 1.5, seed: 1, lumps: 0.8, dents: 1, detail: None, clay: m() }
    }
}
/// One letter in its own frame: origin at the middle of its foot. Its place in the word is (x, y).
pub struct Letter {
    pub ch: char,
    pub f: Sdf,
    pub bounds: Bounds,
    pub x: f64,
    pub y: f64,
}
pub struct Shape {
    pub letters: Vec<Letter>,
    pub width: f64,
    pub height: f64,
}

fn hash(i: f64, seed: f64) -> f64 {
    let s = (i * 127.1 + seed * 311.7).sin() * 43758.5453;
    s - s.floor()
}

/// Whether the built-in font can write all of this.
pub fn can_spell(s: &str) -> bool {
    s.chars().all(|c| c.is_whitespace() || glyph(c).is_some())
}

/// Lay out a word or a few lines and give a distance function for each letter.
pub fn text_shape(s: &str, o: &Text) -> Result<Shape, String> {
    struct Placed {
        ch: char,
        w: f64,
        strokes: Vec<Stroke>,
        x: f64,
        y: f64,
    }
    let (size, r) = (o.size, o.weight * o.size);
    let lift = r * 0.75; // letters rest on the floor, pressed a little flat underneath
    let mut placed: Vec<Placed> = vec![];
    let mut width = 0.0f64;
    let lines: Vec<&str> = s.split('\n').collect();
    for (li, line) in lines.iter().enumerate() {
        let (first, mut x) = (placed.len(), 0.0);
        for ch in line.chars() {
            if ch.is_whitespace() {
                x += (0.34 + o.spacing) * size;
                continue;
            }
            let (w, strokes) = glyph(ch).ok_or_else(|| format!("no clay letter for \"{ch}\". The font has {GLYPHS}. Convert other letters to an SVG path and use logo()."))?;
            placed.push(Placed { ch, w: w * size, strokes, x: x + w * size / 2.0, y: -(li as f64) * o.line_height * size });
            x += w * size + 2.0 * r + o.spacing * size;
        }
        let line_w = (x - o.spacing * size - 2.0 * r).max(0.0);
        width = width.max(line_w);
        let shift = match o.align {
            Align::Left => 0.0,
            Align::Center => -line_w / 2.0,
            Align::Right => -line_w,
        };
        placed[first..].iter_mut().for_each(|l| l.x += shift);
    }
    let h = o.depth * size / 2.0;
    let sd = o.seed;
    let letters = placed.into_iter().enumerate().map(|(n, l)| {
        let i = n as f64;
        // Hand placed: each letter tilts and sits a little off the line.
        let tilt = (hash(i, sd as f64) - 0.5) * 0.14 * o.wobble;
        let rise = (hash(i + 0.5, sd as f64) - 0.5) * 0.05 * o.wobble * size;
        let (s, c) = tilt.sin_cos();
        let put = |q: &P| {
            let (gx, gy) = (q[0] * size - l.w / 2.0, q[1] * size + lift + rise);
            [gx * c - gy * s, gx * s + gy * c]
        };
        let pts: Vec<Stroke> = l.strokes.iter().map(|st| st.iter().map(put).collect()).collect();
        let b = box_of(&pts);
        let band = r * 1.6 + size * 0.12;
        let mut g = Grid::new([b[0] - band, b[1] - band, b[2] + band, b[3] + band], size / 170.0, band);
        for (k, st) in pts.iter().enumerate() {
            let mut one = vec![band as f32; g.d.len()];
            g.draw(st, &mut one);
            g.d = if k == 0 { one } else { g.d.iter().zip(&one).map(|(a, b)| smin(*a as f64, *b as f64, r * 0.6) as f32).collect() };
        }
        // A rolled coil swells and thins a little along its length.
        let swell = move |x: f64, y: f64| r * (1.0 + 0.07 * noise3(x / (size * 0.35), y / (size * 0.35), i * 3.1, sd));
        let round = if o.style == Style::Puffy { h * 0.95 } else { (h * 0.7).min(r * 0.8) };
        let (f, zr) = match o.style {
            Style::Coil => (Sdf::func(move |x, y, z| g.at(x, y).hypot(z) - swell(x, y)), r * 1.1),
            _ => (Sdf::func(move |x, y, z| extrude(g.at(x, y) - swell(x, y), z, h, round)), h),
        };
        let pad = r * 0.35 + size * 0.02;
        Letter { ch: l.ch, f, bounds: [b[0] - r - pad, 0.0, -zr - pad, b[2] + r + pad, b[3] + r + pad, zr + pad], x: l.x, y: l.y }
    });
    Ok(Shape { letters: letters.collect(), width, height: (lines.len() as f64 - 1.0) * o.line_height * size + size + 2.0 * r })
}
fn box_of(polys: &[Vec<P>]) -> [f64; 4] {
    polys.iter().flatten().fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |b, q| [b[0].min(q[0]), b[1].min(q[1]), b[2].max(q[0]), b[3].max(q[1])])
}

/// A word standing in the scene: a group with one mesh per letter, each on its foot, ready to hop on its own.
pub struct Word {
    pub group: Id,
    pub letters: Vec<Id>,
    /// Where each letter stands in the word.
    pub home: Vec<[f64; 2]>,
    pub width: f64,
    pub height: f64,
}
impl Scene {
    /// Write in clay. The letters take the colours in turn. Panics on a character the font lacks: ask
    /// [`can_spell`] first if the text comes from someone else.
    pub fn text(&mut self, parent: Id, s: &str, colors: &[u32], o: &Text) -> Word {
        let shape = text_shape(s, o).unwrap_or_else(|e| panic!("{e}"));
        // At least five cells across a stroke, so thin letters stay round.
        let detail = o.detail.unwrap_or_else(|| (5.0 / (2.0 * o.weight * o.size)).ceil().max(48.0));
        let group = self.group(parent);
        let (mut letters, mut home) = (vec![], vec![]);
        for (i, l) in shape.letters.iter().enumerate() {
            let look = Piece { lumps: o.lumps, dents: o.dents, detail, clay: o.clay, ..seed(o.seed * 31 + i as i32) };
            let id = self.piece(group, &l.f, l.bounds, colors[i % colors.len()], look);
            self[id].at(l.x, l.y, 0.0).name = l.ch.to_string();
            letters.push(id);
            home.push([l.x, l.y]);
        }
        Word { group, letters, home, width: shape.width, height: shape.height }
    }
}

// ---- Logos.

/// SVG path data (M L H V C S Q T A Z, absolute and relative) as closed polygons in SVG units.
pub fn svg_polygons(d: &str) -> Result<Vec<Vec<P>>, String> {
    let toks = tokens(d);
    let mut c = Pen { toks, i: 0, x: 0.0, y: 0.0, cx: 0.0, cy: 0.0, polys: vec![], open: false };
    let (mut cmd, mut prev, mut sx, mut sy) = (' ', ' ', 0.0, 0.0);
    while c.i < c.toks.len() {
        if let Some(ch) = c.toks[c.i].chars().next().filter(|ch| ch.is_ascii_alphabetic()) {
            cmd = ch;
            c.i += 1;
        } else if cmd == ' ' {
            return Err("SVG path data must start with M".into());
        } else if cmd.eq_ignore_ascii_case(&'z') {
            return Err(format!("bad SVG path data: a number after Z near \"{}\"", c.near()));
        }
        let up = cmd.to_ascii_uppercase();
        let (ox, oy) = if cmd.is_ascii_lowercase() { (c.x, c.y) } else { (0.0, 0.0) };
        if !matches!(up, 'M' | 'Z') && !c.open {
            c.start(c.x, c.y);
        }
        match up {
            'M' => {
                let (x, y) = (c.num()? + ox, c.num()? + oy);
                c.start(x, y);
                (sx, sy) = (x, y);
                cmd = if cmd == 'm' { 'l' } else { 'L' };
            }
            'L' => {
                let q = [c.num()? + ox, c.num()? + oy];
                c.line(q);
            }
            'H' => {
                let q = [c.num()? + ox, c.y];
                c.line(q);
            }
            'V' => {
                let q = [c.x, c.num()? + oy];
                c.line(q);
            }
            'C' | 'S' => {
                let a = match up {
                    'C' => [c.num()? + ox, c.num()? + oy],
                    _ if matches!(prev, 'C' | 'S') => [2.0 * c.x - c.cx, 2.0 * c.y - c.cy],
                    _ => [c.x, c.y],
                };
                let b = [c.num()? + ox, c.num()? + oy];
                let e = [c.num()? + ox, c.num()? + oy];
                c.curve(&[a, b, e]);
            }
            'Q' | 'T' => {
                let a = match up {
                    'Q' => [c.num()? + ox, c.num()? + oy],
                    _ if matches!(prev, 'Q' | 'T') => [2.0 * c.x - c.cx, 2.0 * c.y - c.cy],
                    _ => [c.x, c.y],
                };
                let e = [c.num()? + ox, c.num()? + oy];
                c.curve(&[a, e]);
            }
            'A' => {
                let (rx, ry, rot, large, sweep) = (c.num()?, c.num()?, c.num()?, c.flag()?, c.flag()?);
                let e = [c.num()? + ox, c.num()? + oy];
                c.arc(rx, ry, rot, large, sweep, e);
            }
            'Z' => (c.x, c.y, c.open) = (sx, sy, false),
            _ => return Err(format!("SVG path command \"{cmd}\" is not supported")),
        }
        prev = up;
    }
    Ok(c.polys.into_iter().filter(|p| p.len() >= 3).collect())
}
/// Letters and numbers; everything else only separates them.
fn tokens(d: &str) -> Vec<String> {
    let b = d.as_bytes();
    let digits = |mut i: usize| {
        while b.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        i
    };
    let (mut out, mut i) = (vec![], 0);
    while i < b.len() {
        if b[i].is_ascii_alphabetic() {
            out.push((b[i] as char).to_string());
            i += 1;
            continue;
        }
        let from = if matches!(b[i], b'+' | b'-') { i + 1 } else { i };
        let whole = digits(from);
        let mut end = whole;
        if b.get(whole) == Some(&b'.') {
            end = digits(whole + 1);
            if end == whole + 1 && whole == from {
                end = from; // a lone dot
            }
        }
        if end == from {
            i += 1;
            continue;
        }
        if matches!(b.get(end), Some(b'e' | b'E')) {
            let e = if matches!(b.get(end + 1), Some(b'+' | b'-')) { end + 2 } else { end + 1 };
            if digits(e) > e {
                end = digits(e);
            }
        }
        out.push(d[i..end].to_string());
        i = end;
    }
    out
}
struct Pen {
    toks: Vec<String>,
    i: usize,
    x: f64,
    y: f64,
    /// The last control point, which S and T mirror.
    cx: f64,
    cy: f64,
    polys: Vec<Vec<P>>,
    open: bool,
}
impl Pen {
    fn near(&self) -> String {
        self.toks[self.i.saturating_sub(2)..(self.i + 2).min(self.toks.len())].join(" ")
    }
    fn num(&mut self) -> Result<f64, String> {
        let v = self.toks.get(self.i).and_then(|t| t.parse().ok()).ok_or_else(|| format!("bad SVG path data near \"{}\"", self.near()))?;
        self.i += 1;
        Ok(v)
    }
    /// Arc flags may be written without separators ("a1 1 0 011 1").
    fn flag(&mut self) -> Result<bool, String> {
        if let Some(t) = self.toks.get_mut(self.i)
            && t.len() > 1
            && t.starts_with(['0', '1'])
        {
            return Ok(t.remove(0) == '1');
        }
        Ok(self.num()? != 0.0)
    }
    fn start(&mut self, x: f64, y: f64) {
        self.polys.push(vec![[x, y]]);
        (self.x, self.y, self.open) = (x, y, true);
    }
    fn line(&mut self, q: P) {
        self.polys.last_mut().expect("a path is open").push(q);
        [self.x, self.y] = q;
    }
    fn steps(len: f64) -> f64 {
        ((len / 0.25).sqrt() * 2.0).ceil().clamp(4.0, 64.0)
    }
    /// A quadratic or cubic Bezier from here, by its remaining control points.
    fn curve(&mut self, rest: &[P]) {
        let mut pts = vec![[self.x, self.y]];
        pts.extend(rest);
        let n = Self::steps(pts.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum());
        for k in 1..=n as usize {
            let t = k as f64 / n;
            let mut q = pts.clone();
            while q.len() > 1 {
                q = q.windows(2).map(|w| [0, 1].map(|j| w[0][j] * (1.0 - t) + w[1][j] * t)).collect();
            }
            self.line(q[0]);
        }
        [self.cx, self.cy] = rest[rest.len() - 2];
    }
    /// Endpoint to centre form: SVG specification, appendix F.6.
    fn arc(&mut self, rx: f64, ry: f64, rot: f64, large: bool, sweep: bool, [ex, ey]: P) {
        let (x, y) = (self.x, self.y);
        if rx == 0.0 || ry == 0.0 || (ex == x && ey == y) {
            return self.line([ex, ey]);
        }
        let (mut rx, mut ry) = (rx.abs(), ry.abs());
        let (sp, cp) = rot.to_radians().sin_cos();
        let (dx, dy) = ((x - ex) / 2.0, (y - ey) / 2.0);
        let (x1, y1) = (cp * dx + sp * dy, -sp * dx + cp * dy);
        let lam = (x1 / rx).powi(2) + (y1 / ry).powi(2);
        if lam > 1.0 {
            rx *= lam.sqrt();
            ry *= lam.sqrt();
        }
        let under = (rx * y1).powi(2) + (ry * x1).powi(2);
        let co = ((rx * ry).powi(2) / under - 1.0).max(0.0).sqrt() * if large == sweep { -1.0 } else { 1.0 };
        let (ccx, ccy) = (co * rx * y1 / ry, -co * ry * x1 / rx);
        let (mx, my) = (cp * ccx - sp * ccy + (x + ex) / 2.0, sp * ccx + cp * ccy + (y + ey) / 2.0);
        let t1 = ((y1 - ccy) / ry).atan2((x1 - ccx) / rx);
        let mut dt = ((-y1 - ccy) / ry).atan2((-x1 - ccx) / rx) - t1;
        dt = if sweep { dt.rem_euclid(TAU) } else { -(-dt).rem_euclid(TAU) };
        let n = (dt.abs() / TAU * Self::steps(TAU * rx.max(ry))).ceil().max(4.0) as usize;
        for k in 1..n {
            let (s, c) = (t1 + dt * k as f64 / n as f64).sin_cos();
            self.line([cp * rx * c - sp * ry * s + mx, sp * rx * c + cp * ry * s + my]);
        }
        self.line([ex, ey]);
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Logo {
    /// Its height, or its width with `fit_width`.
    pub size: f64,
    pub fit_width: bool,
    /// Thickness of the slab, in world units.
    pub depth: f64,
    /// How far the edges roll over.
    pub round: Option<f64>,
    /// Thickens lines too fine for clay.
    pub inflate: f64,
    /// Count winding rather than crossings, so an inner path the same way round stays solid.
    pub nonzero: bool,
    pub resolution: f64,
    pub seed: i32,
    pub lumps: f64,
    pub dents: usize,
    pub detail: Option<f64>,
    pub clay: Clay,
}
impl Default for Logo {
    fn default() -> Self {
        Logo { size: 1.0, fit_width: false, depth: 0.22, round: None, inflate: 0.0, nonzero: false, resolution: 220.0, seed: 1, lumps: 0.8, dents: 2, detail: None, clay: m() }
    }
}
pub struct LogoShape {
    pub f: Sdf,
    pub bounds: Bounds,
    pub width: f64,
    pub height: f64,
}
/// An SVG path as a slab of clay, standing on y = 0 and centred on x.
pub fn logo_shape(d: &str, o: &Logo) -> Result<LogoShape, String> {
    let mut polys = svg_polygons(d)?;
    if polys.is_empty() {
        return Err("the SVG path data has no closed shape".into());
    }
    let [x0, y0, x1, y1] = box_of(&polys);
    let k = o.size / if o.fit_width { x1 - x0 } else { y1 - y0 };
    // SVG's y runs down.
    polys.iter_mut().flatten().for_each(|q| *q = [(q[0] - (x0 + x1) / 2.0) * k, (y1 - q[1]) * k]);
    let (w, h) = ((x1 - x0) * k, (y1 - y0) * k);
    let (band, cell) = (w.max(h) * 0.12, w.max(h) / o.resolution);
    let mut g = Grid::new([-w / 2.0 - band, -band, w / 2.0 + band, h + band], cell, band);
    let mut out = std::mem::take(&mut g.d);
    for q in &mut polys {
        q.push(q[0]);
        g.draw(q, &mut out);
    }
    g.d = out;
    // Inside or outside, row by row.
    for j in 0..g.ny {
        let py = g.y0 + j as f64 * cell + cell * 1e-3;
        let mut xs: Vec<(f64, i32)> = polys
            .iter()
            .flat_map(|q| q.windows(2))
            .filter(|e| (e[0][1] > py) != (e[1][1] > py))
            .map(|e| (e[0][0] + (py - e[0][1]) * (e[1][0] - e[0][0]) / (e[1][1] - e[0][1]), if e[1][1] > e[0][1] { 1 } else { -1 }))
            .collect();
        xs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut wind, mut n) = (0, 0);
        for i in 0..g.nx {
            while n < xs.len() && xs[n].0 < g.x0 + i as f64 * cell {
                wind += if o.nonzero { xs[n].1 } else { 1 };
                n += 1;
            }
            if if o.nonzero { wind != 0 } else { wind % 2 == 1 } {
                g.d[i + g.nx * j] *= -1.0;
            }
        }
    }
    let (t, inflate) = (o.depth / 2.0, o.inflate);
    let r = o.round.unwrap_or((t * 0.7).min(o.size * 0.08));
    let lift = t.min(o.size * 0.04) * 0.5;
    let pad = inflate + o.size * 0.04;
    Ok(LogoShape {
        f: Sdf::func(move |x, y, z| extrude(g.at(x, y - lift) - inflate, z, t, r)),
        bounds: [-w / 2.0 - pad, 0.0, -t - pad, w / 2.0 + pad, h + lift + pad, t + pad],
        width: w,
        height: h + lift,
    })
}
/// A logo in clay as one mesh, facing +z.
pub fn logo(d: &str, color: u32, o: &Logo) -> Result<Mesh, String> {
    let s = logo_shape(d, o)?;
    let detail = o.detail.unwrap_or_else(|| (6.0 / o.depth.min(s.height)).ceil().max(48.0));
    Ok(piece(s.f, s.bounds, color, Piece { lumps: o.lumps, dents: o.dents, detail, clay: o.clay, ..seed(o.seed) }))
}
