//! Shapes: signed distance fields. A [`Sdf`] is a cheap-to-clone tree; `eval` is negative inside.
//!
//! Every node that can carries a bounding box, so joining many parts skips the ones too far away to matter.

use std::f64::consts::{PI, TAU};
use std::sync::Arc;

pub type Bounds = [f64; 6];
type P3 = [f64; 3];
type Func = dyn Fn(f64, f64, f64) -> f64 + Send + Sync;

#[derive(Clone)]
pub struct Sdf(Arc<Node>);

struct Node {
    kind: Kind,
    bb: Option<Bounds>,
}

struct Seg {
    c: P3,
    bound: f64,
    a: P3,
    ba: P3,
    bb2: f64,
    ra: f64,
    dr: f64,
}
struct Run {
    c: P3,
    bound: f64,
    segs: Vec<Seg>,
}
/// A broad facet where a thumb flattened the clay.
struct Cut {
    p: P3,
    n: P3,
    depth: f64,
    k: f64,
    reach: f64,
}

enum Kind {
    Sphere { c: P3, r: f64 },
    Ellipsoid { c: P3, r: P3, min: f64 },
    Capsule { a: P3, ba: P3, bb2: f64, ra: f64, dr: f64 },
    Box { c: P3, h: P3, r: f64 },
    Torus { c: P3, big: f64, r: f64 },
    Cylinder { c: P3, radius: f64, half: f64, r: f64 },
    Cone { cx: f64, cz: f64, my: f64, r: f64, hh: f64, r1: f64, r2: f64, k2x: f64, k2y: f64, k2: f64 },
    Coil(Vec<Run>),
    Spiral { c: P3, r0: f64, r1: f64, tube: f64, b: f64, ea: [f64; 2], eb: [f64; 2] },
    Func(Box<Func>),
    Union(Vec<Sdf>),
    Blend(f64, Vec<Sdf>),
    Carve(f64, Sdf, Sdf),
    Intersect(Sdf, Sdf),
    Skin { a: Sdf, b: Sdf, thickness: f64, k: f64 },
    Inflate(Sdf, f64),
    Move(Sdf, P3),
    RotX(Sdf, f64, f64),
    RotY(Sdf, f64, f64),
    RotZ(Sdf, f64, f64),
    Scale(Sdf, P3, f64),
    Squash { f: Sdf, sx: f64, sy: f64, y0: f64, m: f64 },
    Folds { f: Sdf, a: P3, spacing: f64, depth: f64, seed: i32 },
    Noise { f: Sdf, scale: f64, amount: f64, seed: i32 },
    Handmade { f: Sdf, s: f64, amount: f64, seed: i32, dent: f64, cuts: Vec<Cut>, dents: Vec<P3> },
}

impl From<&Sdf> for Sdf {
    fn from(s: &Sdf) -> Sdf {
        s.clone()
    }
}

fn make(kind: Kind, bb: Option<Bounds>) -> Sdf {
    Sdf(Arc::new(Node { kind, bb }))
}
fn len3(x: f64, y: f64, z: f64) -> f64 {
    (x * x + y * y + z * z).sqrt()
}

fn union_box<'a>(boxes: impl IntoIterator<Item = &'a Option<Bounds>>) -> Option<Bounds> {
    let mut o = [f64::INFINITY, f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    let mut any = false;
    for b in boxes {
        let b = b.as_ref()?;
        any = true;
        for k in 0..3 {
            o[k] = o[k].min(b[k]);
            o[k + 3] = o[k + 3].max(b[k + 3]);
        }
    }
    any.then_some(o)
}
fn expand(b: Option<Bounds>, r: f64) -> Option<Bounds> {
    b.map(|b| [b[0] - r, b[1] - r, b[2] - r, b[3] + r, b[4] + r, b[5] + r])
}
fn turn_box(b: Option<Bounds>, turn: impl Fn(P3) -> P3) -> Option<Bounds> {
    let b = b?;
    let corners: Vec<Option<Bounds>> = (0..8)
        .map(|m| {
            let p = turn([b[if m & 1 > 0 { 3 } else { 0 }], b[if m & 2 > 0 { 4 } else { 1 }], b[if m & 4 > 0 { 5 } else { 2 }]]);
            Some([p[0], p[1], p[2], p[0], p[1], p[2]])
        })
        .collect();
    union_box(&corners)
}

/// Join `d` with `e`, melting over `k`.
#[inline]
fn melt(d: f64, e: f64, k: f64) -> f64 {
    if k == 0.0 {
        return d.min(e);
    }
    let h = (k - (d - e).abs()).max(0.0) / k;
    d.min(e) - h * h * k * 0.25
}
/// The hard side of [`melt`]: the larger of the two with a soft lip.
#[inline]
fn lip(d: f64, e: f64, k: f64) -> f64 {
    if k == 0.0 {
        return d.max(e);
    }
    let h = (k - (d - e).abs()).max(0.0) / k;
    d.max(e) + h * h * k * 0.25
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn capsule_at(a: &P3, ba: &P3, bb2: f64, ra: f64, dr: f64, x: f64, y: f64, z: f64) -> f64 {
    let (px, py, pz) = (x - a[0], y - a[1], z - a[2]);
    let h = if bb2 > 0.0 { ((px * ba[0] + py * ba[1] + pz * ba[2]) / bb2).clamp(0.0, 1.0) } else { 0.0 };
    len3(px - ba[0] * h, py - ba[1] * h, pz - ba[2] * h) - (ra + dr * h)
}

impl Sdf {
    /// Any function of (x, y, z) as a shape.
    pub fn func(f: impl Fn(f64, f64, f64) -> f64 + Send + Sync + 'static) -> Sdf {
        make(Kind::Func(Box::new(f)), None)
    }

    /// Whether this part is further than `lim` from the point, so that it cannot matter.
    #[inline]
    fn beyond(&self, x: f64, y: f64, z: f64, lim: f64) -> bool {
        if lim <= 0.0 {
            return false;
        }
        if let Some(b) = &self.0.bb {
            return x < b[0] - lim || x > b[3] + lim || y < b[1] - lim || y > b[4] + lim || z < b[2] - lim || z > b[5] + lim;
        }
        if let Kind::Ellipsoid { c, r, min } = &self.0.kind
            && *min > 0.0
        {
            let s = 1.0 + lim / min;
            return (x - c[0]).abs() > r[0] * s || (y - c[1]).abs() > r[1] * s || (z - c[2]).abs() > r[2] * s;
        }
        false
    }

    pub fn eval(&self, x: f64, y: f64, z: f64) -> f64 {
        match &self.0.kind {
            Kind::Sphere { c, r } => len3(x - c[0], y - c[1], z - c[2]) - r,
            Kind::Ellipsoid { c, r, min } => {
                let p = [(x - c[0]) / r[0], (y - c[1]) / r[1], (z - c[2]) / r[2]];
                let k0 = len3(p[0], p[1], p[2]);
                let k1 = len3(p[0] / r[0], p[1] / r[1], p[2] / r[2]);
                if k1 == 0.0 { -min } else { k0 * (k0 - 1.0) / k1 }
            }
            Kind::Capsule { a, ba, bb2, ra, dr } => capsule_at(a, ba, *bb2, *ra, *dr, x, y, z),
            Kind::Box { c, h, r } => {
                let q = [(x - c[0]).abs() - h[0] + r, (y - c[1]).abs() - h[1] + r, (z - c[2]).abs() - h[2] + r];
                len3(q[0].max(0.0), q[1].max(0.0), q[2].max(0.0)) + q[0].max(q[1]).max(q[2]).min(0.0) - r
            }
            Kind::Torus { c, big, r } => {
                let (dx, dy, dz) = (x - c[0], y - c[1], z - c[2]);
                let q = (dx * dx + dz * dz).sqrt() - big;
                (q * q + dy * dy).sqrt() - r
            }
            Kind::Cylinder { c, radius, half, r } => {
                let (rx, rz) = (x - c[0], z - c[2]);
                let (dx, dy) = ((rx * rx + rz * rz).sqrt() - radius + r, (y - c[1]).abs() - half + r);
                let (mx, my) = (dx.max(0.0), dy.max(0.0));
                dx.max(dy).min(0.0) + (mx * mx + my * my).sqrt() - r
            }
            Kind::Cone { cx, cz, my, r, hh, r1, r2, k2x, k2y, k2 } => {
                let (rx, rz) = (x - cx, z - cz);
                let (qx, qy) = ((rx * rx + rz * rz).sqrt(), y - my);
                let (ax, ay) = (qx - qx.min(if qy < 0.0 { *r1 } else { *r2 }), qy.abs() - hh);
                let t = (((r2 - qx) * k2x + (hh - qy) * k2y) / k2).clamp(0.0, 1.0);
                let (bx, by) = (qx - r2 + k2x * t, qy - hh + k2y * t);
                let s = if bx < 0.0 && ay < 0.0 { -1.0 } else { 1.0 };
                s * (ax * ax + ay * ay).min(bx * bx + by * by).sqrt() - r
            }
            Kind::Coil(runs) => {
                let mut d = f64::INFINITY;
                for r in runs {
                    let lim = d + r.bound;
                    let (dx, dy, dz) = (x - r.c[0], y - r.c[1], z - r.c[2]);
                    if lim <= 0.0 || dx * dx + dy * dy + dz * dz >= lim * lim {
                        continue;
                    }
                    for s in &r.segs {
                        let lim = d + s.bound;
                        let (dx, dy, dz) = (x - s.c[0], y - s.c[1], z - s.c[2]);
                        if lim > 0.0 && dx * dx + dy * dy + dz * dz < lim * lim {
                            d = d.min(capsule_at(&s.a, &s.ba, s.bb2, s.ra, s.dr, x, y, z));
                        }
                    }
                }
                d
            }
            Kind::Spiral { c, r0, r1, tube, b, ea, eb } => {
                let (dx, dy, dz) = (x - c[0], y - c[1], z - c[2]);
                let r = (dx * dx + dz * dz).sqrt();
                let th = dz.atan2(dx) + PI;
                let mut best = len3(dx - ea[0], dy, dz - ea[1]).min(len3(dx - eb[0], dy, dz - eb[1])) - tube;
                let n0 = ((r / b - th) / TAU).floor();
                for n in [n0 - 1.0, n0, n0 + 1.0] {
                    let rr = b * (th + n * TAU);
                    if rr >= r0 - 1e-6 && rr <= r1 + 1e-6 {
                        best = best.min(((r - rr) * (r - rr) + dy * dy).sqrt() - tube);
                    }
                }
                best
            }
            Kind::Func(f) => f(x, y, z),
            Kind::Union(ch) => {
                let mut d = f64::INFINITY;
                for c in ch {
                    if !c.beyond(x, y, z, d) {
                        d = d.min(c.eval(x, y, z));
                    }
                }
                d
            }
            Kind::Blend(k, ch) => {
                let mut d = ch[0].eval(x, y, z);
                for c in &ch[1..] {
                    if !(*k > 0.0 && c.beyond(x, y, z, d + k)) {
                        d = melt(d, c.eval(x, y, z), *k);
                    }
                }
                d
            }
            Kind::Carve(k, a, b) => {
                let d = a.eval(x, y, z);
                // Too far from the scoop, or already deeper outside than it could reach: nothing to take away.
                if *k > 0.0 && b.beyond(x, y, z, (k - d).max(1e-12)) {
                    return d;
                }
                lip(d, -b.eval(x, y, z), *k)
            }
            Kind::Intersect(a, b) => a.eval(x, y, z).max(b.eval(x, y, z)),
            Kind::Skin { a, b, thickness, k } => lip(a.eval(x, y, z) - thickness, b.eval(x, y, z), *k),
            Kind::Inflate(f, r) => f.eval(x, y, z) - r,
            Kind::Move(f, d) => f.eval(x - d[0], y - d[1], z - d[2]),
            Kind::RotX(f, c, s) => f.eval(x, c * y - s * z, s * y + c * z),
            Kind::RotY(f, c, s) => f.eval(c * x + s * z, y, -s * x + c * z),
            Kind::RotZ(f, c, s) => f.eval(c * x - s * y, s * x + c * y, z),
            Kind::Scale(f, s, m) => f.eval(x / s[0], y / s[1], z / s[2]) * m,
            Kind::Squash { f, sx, sy, y0, m } => f.eval(x / sx, y0 + (y - y0) / sy, z / sx) * m,
            Kind::Folds { f, a, spacing, depth, seed } => {
                let u = (x * a[0] + y * a[1] + z * a[2]) / spacing + 0.6 * noise3(x * 2.5, y * 2.5, z * 2.5, *seed);
                f.eval(x, y, z) - depth * (0.5 + 0.5 * (u * TAU).cos()).powi(2)
            }
            Kind::Noise { f, scale, amount, seed } => f.eval(x, y, z) - amount * noise3(x * scale, y * scale, z * scale, *seed),
            Kind::Handmade { f, s, amount, seed, dent, cuts, dents } => {
                let mut d = f.eval(x, y, z);
                if d > amount * 4.0 + 0.02 {
                    return d;
                }
                for c in cuts {
                    // The plane bends away past the thumb's reach, so it can't slice another part of a curled shape,
                    // nor go deeper than a thumb would where the surface bulges up beside it.
                    let (ex, ey, ez) = (x - c.p[0], y - c.p[1], z - c.p[2]);
                    let e = ex * c.n[0] + ey * c.n[1] + ez * c.n[2] + c.depth - 1.2 * (len3(ex, ey, ez) - c.reach).max(0.0);
                    let e = e.min(d + c.depth * 1.5);
                    if e > d - c.k {
                        d = lip(d, e, c.k);
                    }
                }
                d += amount * (noise3(x * s, y * s, z * s, *seed) * 0.75 + noise3(x * s * 2.3, y * s * 2.3, z * s * 2.3, seed + 9) * 0.25);
                for p in dents {
                    let (dx, dy, dz) = (x - p[0], y - p[1], z - p[2]);
                    let q = (dx * dx + dy * dy + dz * dz) / (dent * dent);
                    if q < 1.0 {
                        d += amount * 1.6 * (1.0 - q) * (1.0 - q);
                    }
                }
                d
            }
        }
    }
}

/// The shapes.
pub mod sd {
    use super::*;

    pub fn sphere(cx: f64, cy: f64, cz: f64, r: f64) -> Sdf {
        make(Kind::Sphere { c: [cx, cy, cz], r }, Some([cx - r, cy - r, cz - r, cx + r, cy + r, cz + r]))
    }
    pub fn ellipsoid(cx: f64, cy: f64, cz: f64, rx: f64, ry: f64, rz: f64) -> Sdf {
        make(Kind::Ellipsoid { c: [cx, cy, cz], r: [rx, ry, rz], min: rx.min(ry).min(rz) }, None)
    }
    /// A coil or limb from a to b, radius `ra` at a and `rb` at b.
    pub fn capsule(a: P3, b: P3, ra: f64, rb: f64) -> Sdf {
        let ba = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let m = ra.max(rb);
        let bb = [a[0].min(b[0]) - m, a[1].min(b[1]) - m, a[2].min(b[2]) - m, a[0].max(b[0]) + m, a[1].max(b[1]) + m, a[2].max(b[2]) + m];
        make(Kind::Capsule { a, ba, bb2: ba[0] * ba[0] + ba[1] * ba[1] + ba[2] * ba[2], ra, dr: rb - ra }, Some(bb))
    }
    /// A slab with rounded edges. Clay never has a sharp edge: keep r > 0.
    pub fn cube(cx: f64, cy: f64, cz: f64, hx: f64, hy: f64, hz: f64, r: f64) -> Sdf {
        make(Kind::Box { c: [cx, cy, cz], h: [hx, hy, hz], r }, Some([cx - hx, cy - hy, cz - hz, cx + hx, cy + hy, cz + hz]))
    }
    /// A ring lying flat, major radius `big`, tube radius `r`.
    pub fn torus(cx: f64, cy: f64, cz: f64, big: f64, r: f64) -> Sdf {
        make(Kind::Torus { c: [cx, cy, cz], big, r }, Some([cx - big - r, cy - r, cz - big - r, cx + big + r, cy + r, cz + big + r]))
    }
    /// A rounded cylinder standing on y.
    pub fn cylinder(cx: f64, cy: f64, cz: f64, radius: f64, half: f64, r: f64) -> Sdf {
        make(
            Kind::Cylinder { c: [cx, cy, cz], radius, half, r },
            Some([cx - radius, cy - half, cz - radius, cx + radius, cy + half, cz + radius]),
        )
    }
    /// A cone with a flat base of radius `rb` at y = cy, narrowing to `rt` at cy + h, its edges lightly rounded.
    pub fn cone(cx: f64, cy: f64, cz: f64, rb: f64, rt: f64, h: f64) -> Sdf {
        cone_r(cx, cy, cz, rb, rt, h, rb.min(h) * 0.2)
    }
    /// [`cone`] with every edge rounded by `r`.
    pub fn cone_r(cx: f64, cy: f64, cz: f64, rb: f64, rt: f64, h: f64, r: f64) -> Sdf {
        let r = r.min(rb).min(h / 2.0).max(1e-4);
        let (hh, r1, r2, my) = (h / 2.0 - r, rb - r, (rt - r).max(0.0), cy + h / 2.0);
        let (k2x, k2y) = (r2 - r1, 2.0 * hh);
        let mr = rb.max(rt).max(r);
        let (lo, hi) = (cy.min(my - hh.abs() - r), (cy + h).max(my + hh.abs() + r));
        make(
            Kind::Cone { cx, cz, my, r, hh, r1, r2, k2x, k2y, k2: k2x * k2x + k2y * k2y },
            Some([cx - mr, lo, cz - mr, cx + mr, hi, cz + mr]),
        )
    }
    /// A soft blob that tapers to a round tip: beaks, buds, drips, petals.
    pub fn drop(cx: f64, cy: f64, cz: f64, rb: f64, rt: f64, h: f64) -> Sdf {
        capsule([cx, cy + rb * 0.5, cz], [cx, cy + h - rt, cz], rb, rt)
    }
    /// A coil along a path of points, its radius going from `r0` to `r1`.
    pub fn coil(points: &[P3], r0: f64, r1: f64) -> Sdf {
        let n = points.len() - 1;
        let mut boxes = vec![];
        let mut segs: Vec<Seg> = points
            .windows(2)
            .enumerate()
            .map(|(i, w)| {
                let (a, b) = (w[0], w[1]);
                let at = |i: usize| r0 + (r1 - r0) * (i as f64 / n as f64);
                let (ra, rb) = (at(i), at(i + 1));
                let m = ra.max(rb);
                let ba = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                boxes.push(Some([a[0].min(b[0]) - m, a[1].min(b[1]) - m, a[2].min(b[2]) - m, a[0].max(b[0]) + m, a[1].max(b[1]) + m, a[2].max(b[2]) + m]));
                Seg {
                    c: [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[2] + b[2]) / 2.0],
                    bound: len3(ba[0], ba[1], ba[2]) / 2.0 + m,
                    a,
                    ba,
                    bb2: ba[0] * ba[0] + ba[1] * ba[1] + ba[2] * ba[2],
                    ra,
                    dr: rb - ra,
                }
            })
            .collect();
        // Runs of eight neighbours share one bound, so a long coil skips most of itself.
        let mut runs = vec![];
        while !segs.is_empty() {
            let rest = segs.split_off(segs.len().min(8));
            let mut c = [0.0; 3];
            for (k, v) in c.iter_mut().enumerate() {
                *v = segs.iter().map(|s| s.c[k]).sum::<f64>() / segs.len() as f64;
            }
            let bound = segs.iter().map(|s| len3(s.c[0] - c[0], s.c[1] - c[1], s.c[2] - c[2]) + s.bound).fold(0.0, f64::max);
            runs.push(Run { c, bound, segs });
            segs = rest;
        }
        make(Kind::Coil(runs), union_box(&boxes))
    }
    /// A flat spiral of rolled clay, wound from radius `r0` out to `r1`, turns `gap` apart.
    pub fn spiral(cx: f64, cy: f64, cz: f64, r0: f64, r1: f64, tube: f64, gap: f64) -> Sdf {
        let b = (2.0 * tube + gap) / TAU;
        let end = |r: f64| [(r / b - PI).cos() * r, (r / b - PI).sin() * r];
        let m = r0.max(r1) + tube + 1e-6;
        make(
            Kind::Spiral { c: [cx, cy, cz], r0, r1, tube, b, ea: end(r0), eb: end(r1) },
            Some([cx - m, cy - tube, cz - m, cx + m, cy + tube, cz + m]),
        )
    }
}

/// The operators. `k` is how far two pieces melt into each other, in world units.
pub mod op {
    use super::*;

    pub fn union(parts: impl IntoIterator<Item = Sdf>) -> Sdf {
        let mut flat = vec![];
        for p in parts {
            match &p.0.kind {
                Kind::Union(ch) => flat.extend(ch.iter().cloned()),
                _ => flat.push(p),
            }
        }
        let bb = union_box(flat.iter().map(|c| &c.0.bb));
        make(Kind::Union(flat), bb)
    }
    pub fn blend(k: f64, parts: impl IntoIterator<Item = Sdf>) -> Sdf {
        let ch: Vec<Sdf> = parts.into_iter().collect();
        assert!(!ch.is_empty(), "op::blend needs at least one shape");
        let bb = if k >= 0.0 { expand(union_box(ch.iter().map(|c| &c.0.bb)), k * 0.25 * (ch.len() - 1) as f64) } else { None };
        make(Kind::Blend(k, ch), bb)
    }
    /// `a` with `b` scooped out.
    pub fn carve(k: f64, a: impl Into<Sdf>, b: impl Into<Sdf>) -> Sdf {
        let a = a.into();
        let bb = a.0.bb;
        make(Kind::Carve(k, a, b.into()), bb)
    }
    pub fn intersect(a: impl Into<Sdf>, b: impl Into<Sdf>) -> Sdf {
        let (a, b) = (a.into(), b.into());
        let vol = |q: &Bounds| (q[3] - q[0]) * (q[4] - q[1]) * (q[5] - q[2]);
        let bb = match (a.0.bb, b.0.bb) {
            (Some(p), Some(q)) => Some(if vol(&p) <= vol(&q) { p } else { q }),
            (p, q) => p.or(q),
        };
        make(Kind::Intersect(a, b), bb)
    }
    /// A patch pressed onto `base`, `thickness` proud of it, cut to `region` with a rolled edge of radius `k`.
    pub fn skin(base: impl Into<Sdf>, region: impl Into<Sdf>, thickness: f64, k: f64) -> Sdf {
        let b = region.into();
        let bb = b.0.bb;
        make(Kind::Skin { a: base.into(), b, thickness, k }, bb)
    }
    pub fn inflate(f: impl Into<Sdf>, r: f64) -> Sdf {
        let f = f.into();
        let bb = expand(f.0.bb, r.max(0.0));
        make(Kind::Inflate(f, r), bb)
    }
    pub fn shift(f: impl Into<Sdf>, dx: f64, dy: f64, dz: f64) -> Sdf {
        let f = f.into();
        let bb = f.0.bb.map(|b| [b[0] + dx, b[1] + dy, b[2] + dz, b[3] + dx, b[4] + dy, b[5] + dz]);
        make(Kind::Move(f, [dx, dy, dz]), bb)
    }
    pub fn rotate_x(f: impl Into<Sdf>, a: f64) -> Sdf {
        let (f, (s, c)) = (f.into(), a.sin_cos());
        let bb = turn_box(f.0.bb, |[x, y, z]| [x, c * y - s * z, s * y + c * z]);
        make(Kind::RotX(f, c, -s), bb)
    }
    pub fn rotate_y(f: impl Into<Sdf>, a: f64) -> Sdf {
        let (f, (s, c)) = (f.into(), a.sin_cos());
        let bb = turn_box(f.0.bb, |[x, y, z]| [c * x + s * z, y, -s * x + c * z]);
        make(Kind::RotY(f, c, -s), bb)
    }
    pub fn rotate_z(f: impl Into<Sdf>, a: f64) -> Sdf {
        let (f, (s, c)) = (f.into(), a.sin_cos());
        let bb = turn_box(f.0.bb, |[x, y, z]| [c * x - s * y, s * x + c * y, z]);
        make(Kind::RotZ(f, c, -s), bb)
    }
    /// Stretch a shape along each axis about the origin.
    pub fn scale(f: impl Into<Sdf>, sx: f64, sy: f64, sz: f64) -> Sdf {
        make(Kind::Scale(f.into(), [sx, sy, sz], sx.min(sy).min(sz)), None)
    }
    /// Soft folds in cloth: ridges `spacing` apart along `across`, `depth` deep.
    pub fn folds(f: impl Into<Sdf>, across: P3, spacing: f64, depth: f64, seed: i32) -> Sdf {
        let l = len3(across[0], across[1], across[2]).max(1e-12);
        make(Kind::Folds { f: f.into(), a: across.map(|v| v / l), spacing, depth, seed }, None)
    }
    /// Fine bumps (moss, rough stone, wool).
    pub fn noise(f: impl Into<Sdf>, scale: f64, amount: f64, seed: i32) -> Sdf {
        let f = f.into();
        let bb = expand(f.0.bb, amount.abs());
        make(Kind::Noise { f, scale, amount, seed }, bb)
    }
    /// Squash about the base `y0`, bulging sideways to keep the volume.
    pub fn squash(f: impl Into<Sdf>, sy: f64, y0: f64) -> Sdf {
        let sx = 1.0 / sy.sqrt();
        make(Kind::Squash { f: f.into(), sx, sy, y0, m: sx.min(sy) }, None)
    }
}

// ---- Hand-made irregularity. Nothing made by hand is symmetric or perfectly round.

#[inline]
fn mix_bits(h: i32) -> f64 {
    let h = (h ^ ((h as u32) >> 13) as i32).wrapping_mul(1274126177);
    ((h ^ ((h as u32) >> 16) as i32) as u32) as f64 / 4294967295.0
}
#[inline]
fn lattice(x: i64, y: i64, z: i64, seed: i32) -> i32 {
    (x.wrapping_mul(374761393))
        .wrapping_add(y.wrapping_mul(668265263))
        .wrapping_add(z.wrapping_mul(2147483647))
        .wrapping_add((seed as i64).wrapping_mul(1442695041)) as i32
}
/// A steady random number in 0..1 for whole numbers.
pub fn hash3(x: i64, y: i64, z: i64, seed: i32) -> f64 {
    mix_bits(lattice(x, y, z, seed))
}
/// Smooth value noise, -1..1.
pub fn noise3(x: f64, y: f64, z: f64, seed: i32) -> f64 {
    let (xi, yi, zi) = (x.floor(), y.floor(), z.floor());
    let ease = |f: f64| f * f * (3.0 - 2.0 * f);
    let (u, v, w) = (ease(x - xi), ease(y - yi), ease(z - zi));
    let h = lattice(xi as i64, yi as i64, zi as i64, seed);
    let at = |o: i32| mix_bits(h.wrapping_add(o));
    const X: i32 = 374761393;
    const Y: i32 = 668265263;
    const Z: i32 = 2147483647;
    let mix = |a: f64, b: f64, t: f64| a + (b - a) * t;
    let near = mix(mix(at(0), at(X), u), mix(at(Y), at(Y.wrapping_add(X)), u), v);
    let far = mix(mix(at(Z), at(Z.wrapping_add(X)), u), mix(at(Z.wrapping_add(Y)), at(Z.wrapping_add(Y).wrapping_add(X)), u), v);
    mix(near, far, w) * 2.0 - 1.0
}

/// How uneven a hand leaves a shape.
#[derive(Clone, Copy, Debug)]
pub struct Hand {
    pub seed: i32,
    /// Spacing and depth of the lumps.
    pub size: f64,
    pub amount: f64,
    /// Thumb presses, and how wide each is.
    pub dents: usize,
    pub dent_size: f64,
    /// Broad facets.
    pub flats: usize,
}

/// Uneven pressure all over, thumb dents and flats.
pub fn handmade(f: impl Into<Sdf>, h: Hand, b: Bounds) -> Sdf {
    let f = f.into();
    let ev = |p: P3| f.eval(p[0], p[1], p[2]);
    let mid = [0, 1, 2].map(|k| (b[k] + b[k + 3]) / 2.0);
    let span = (b[3] - b[0]).min(b[4] - b[1]).min(b[5] - b[2]);
    let cuts = (0..h.flats)
        .map(|i| {
            // Spread by the golden angle, jittered, then walked in to the surface.
            let y = 1.0 - 2.0 * (i as f64 + 0.5) / h.flats as f64;
            let (a, q) = (i as f64 * 2.39996 + hash3(i as i64, 5, 1, h.seed) * 1.2, (1.0 - y * y).sqrt());
            let (dir, h0) = ([a.cos() * q, y, a.sin() * q], mid[1] + (b[4] - b[1] - span) / 2.0 * y);
            let at = |t: f64| [mid[0] + dir[0] * t, h0 + dir[1] * t, mid[2] + dir[2] * t];
            let mut t = 0.0;
            for _ in 0..40 {
                let d = -ev(at(t));
                if d < 1e-3 {
                    break;
                }
                t += d;
            }
            let (p, e) = (at(t), 0.01);
            let g = [0, 1, 2].map(|k| {
                let (mut hi, mut lo) = (p, p);
                hi[k] += e;
                lo[k] -= e;
                ev(hi) - ev(lo)
            });
            let l = len3(g[0], g[1], g[2]);
            let l = if l == 0.0 { 1.0 } else { l };
            Cut { p, n: g.map(|v| v / l), depth: span * (0.012 + 0.016 * hash3(i as i64, 6, 1, h.seed)), k: span * 0.03, reach: span * 0.3 }
        })
        .collect();
    let dents = (0..h.dents as i64 * 6)
        .map(|i| [0, 1, 2].map(|k| b[k] + (b[k + 3] - b[k]) * hash3(i, k as i64 + 1, 7, h.seed)))
        .filter(|p| ev(*p).abs() < h.dent_size * 0.5)
        .take(h.dents)
        .collect();
    make(Kind::Handmade { s: 1.0 / h.size, amount: h.amount, seed: h.seed, dent: h.dent_size, cuts, dents, f }, None)
}
