//! Triangle meshes: what `sculpt` makes, and the few plain solids a set needs.

use crate::sdf::{Bounds, Sdf};
use glam::{DMat4, DVec3, Vec3};
use rayon::prelude::*;
use std::f64::consts::{PI, TAU};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

static NEXT: AtomicU64 = AtomicU64::new(1);

/// What a sculpt cost, for `--stats`.
#[derive(Clone, Debug, Default)]
pub struct Cost {
    pub ms: f64,
    pub cell: f64,
    /// Sides where the shape ran into its bounds and was cut flat.
    pub cut: Vec<&'static str>,
}

#[derive(Debug)]
pub struct Geometry {
    /// Changes whenever the contents do, so the renderer knows what it already uploaded.
    pub id: u64,
    pub pos: Vec<[f32; 3]>,
    pub nrm: Vec<[f32; 3]>,
    pub col: Option<Vec<[f32; 3]>>,
    /// The shape before it was bent, for materials with `rest`: finger marks stay on the clay as it moves.
    pub rest: Option<Vec<[f32; 3]>>,
    pub idx: Vec<u32>,
    pub cost: Option<Cost>,
}

impl Clone for Geometry {
    fn clone(&self) -> Self {
        Geometry {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            pos: self.pos.clone(),
            nrm: self.nrm.clone(),
            col: self.col.clone(),
            rest: self.rest.clone(),
            idx: self.idx.clone(),
            cost: self.cost.clone(),
        }
    }
}

fn f3(x: f64, y: f64, z: f64) -> [f32; 3] {
    [x as f32, y as f32, z as f32]
}

impl Geometry {
    pub fn new(pos: Vec<[f32; 3]>, nrm: Vec<[f32; 3]>, idx: Vec<u32>) -> Self {
        Geometry { id: NEXT.fetch_add(1, Ordering::Relaxed), pos, nrm, col: None, rest: None, idx, cost: None }
    }
    pub fn triangles(&self) -> usize {
        self.idx.len() / 3
    }
    /// Lowest and highest corner.
    pub fn extent(&self) -> (Vec3, Vec3) {
        self.pos.iter().fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(a, b), p| (a.min(Vec3::from(*p)), b.max(Vec3::from(*p))))
    }
    pub fn with_colors(mut self, col: Vec<[f32; 3]>) -> Self {
        assert_eq!(col.len(), self.pos.len());
        self.col = Some(col);
        self
    }
    /// One colour per vertex, worked out from where it is.
    pub fn color_by(self, f: impl Fn(f64, f64, f64) -> [f64; 3]) -> Self {
        let col = self.pos.iter().map(|p| f(p[0] as f64, p[1] as f64, p[2] as f64).map(|v| v as f32)).collect();
        self.with_colors(col)
    }
    pub fn transform(mut self, m: DMat4) -> Self {
        let n = m.inverse().transpose();
        for p in &mut self.pos {
            let q = m.transform_point3(Vec3::from(*p).as_dvec3());
            *p = q.as_vec3().to_array();
        }
        for p in &mut self.nrm {
            let q = n.transform_vector3(Vec3::from(*p).as_dvec3()).normalize_or_zero();
            *p = q.as_vec3().to_array();
        }
        self
    }
    pub fn translate(self, x: f64, y: f64, z: f64) -> Self {
        self.transform(DMat4::from_translation(DVec3::new(x, y, z)))
    }
    pub fn scale(self, x: f64, y: f64, z: f64) -> Self {
        self.transform(DMat4::from_scale(DVec3::new(x, y, z)))
    }
    pub fn rotate_x(self, a: f64) -> Self {
        self.transform(DMat4::from_rotation_x(a))
    }
    pub fn compute_normals(&mut self) {
        let mut n = vec![Vec3::ZERO; self.pos.len()];
        for t in self.idx.as_chunks::<3>().0 {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(self.pos[i as usize]));
            let f = (c - b).cross(a - b);
            for &i in t {
                n[i as usize] += f;
            }
        }
        self.nrm = n.into_iter().map(|v| v.normalize_or_zero().to_array()).collect();
    }

    /// A grid of (cols + 1) x (rows + 1) points joined into quads.
    fn grid(cols: usize, rows: usize, mut at: impl FnMut(f64, f64) -> (DVec3, DVec3)) -> Self {
        let (mut pos, mut nrm, mut idx) = (vec![], vec![], vec![]);
        for r in 0..=rows {
            for c in 0..=cols {
                let (p, n) = at(c as f64 / cols as f64, r as f64 / rows as f64);
                pos.push(p.as_vec3().to_array());
                nrm.push(n.normalize_or_zero().as_vec3().to_array());
            }
        }
        let w = cols as u32 + 1;
        for r in 0..rows as u32 {
            for c in 0..cols as u32 {
                let (a, b) = (r * w + c, r * w + c + 1);
                let (d, e) = (a + w, b + w);
                idx.extend([a, d, b, d, e, b]);
            }
        }
        Self::new(pos, nrm, idx)
    }
    /// A flat sheet lying on y = 0, w wide (x) and d deep (z).
    pub fn sheet(w: f64, d: f64, cols: usize, rows: usize) -> Self {
        Self::grid(cols, rows, |u, v| (DVec3::new((u - 0.5) * w, 0.0, (v - 0.5) * d), DVec3::Y))
    }
    pub fn sphere(r: f64, cols: usize, rows: usize) -> Self {
        Self::sphere_part(r, cols, rows, PI)
    }
    /// A ball from its top down to the angle `theta` (PI / 2 is a dome).
    pub fn sphere_part(r: f64, cols: usize, rows: usize, theta: f64) -> Self {
        Self::grid(cols, rows, |u, v| {
            let ((sp, cp), (st, ct)) = ((u * TAU).sin_cos(), (v * theta).sin_cos());
            let n = DVec3::new(-cp * st, ct, sp * st);
            (n * r, n)
        })
    }
    /// A disc lying on y = 0.
    pub fn disc(r: f64, segs: usize) -> Self {
        let (mut pos, mut idx) = (vec![[0.0; 3]], vec![]);
        for s in 0..=segs {
            let (sn, c) = (s as f64 / segs as f64 * TAU).sin_cos();
            pos.push(f3(r * c, 0.0, -r * sn));
        }
        for i in 1..=segs as u32 {
            idx.extend([i, i + 1, 0]);
        }
        let n = pos.len();
        Self::new(pos, vec![[0.0, 1.0, 0.0]; n], idx)
    }
    /// A ring lying flat.
    pub fn torus(r: f64, tube: f64, around: usize, along: usize) -> Self {
        Self::grid(along, around, |u, v| {
            let ((su, cu), (sv, cv)) = ((u * TAU).sin_cos(), (v * TAU).sin_cos());
            (DVec3::new((r + tube * cv) * cu, -tube * sv, (r + tube * cv) * su), DVec3::new(cv * cu, -sv, cv * su))
        })
        .facing_out()
    }
    /// An outline of (radius, y) points from the bottom up, spun round the y axis.
    pub fn lathe(points: &[[f64; 2]], segs: usize) -> Self {
        let n = points.len() - 1;
        let mut g = Self::grid(segs, n, |u, v| {
            let i = (v * n as f64).round() as usize;
            let (a, b) = (points[i.saturating_sub(1)], points[(i + 1).min(n)]);
            let (s, c) = (u * TAU).sin_cos();
            let [r, y] = points[i];
            let out = b[1] - a[1];
            (DVec3::new(r * s, y, r * c), DVec3::new(out * s, a[0] - b[0], out * c))
        });
        g = g.facing_out();
        g
    }
    /// A capped cylinder or cone standing round y = 0.
    pub fn cylinder(top: f64, bottom: f64, h: f64, segs: usize) -> Self {
        let mut g = Self::lathe(&[[bottom, -h / 2.0], [top, h / 2.0]], segs);
        for (r, y, up) in [(top, h / 2.0, true), (bottom, -h / 2.0, false)] {
            if r > 0.0 {
                let d = Self::disc(r, segs);
                let base = g.pos.len() as u32;
                g.pos.extend(d.pos.iter().map(|p| [p[0], y as f32, p[2]]));
                g.nrm.extend(d.pos.iter().map(|_| [0.0, if up { 1.0 } else { -1.0 }, 0.0]));
                g.idx.extend(d.idx.as_chunks::<3>().0.iter().flat_map(|t| if up { [t[0], t[1], t[2]] } else { [t[0], t[2], t[1]] }).map(|i| i + base));
            }
        }
        g
    }
    pub fn cone(r: f64, h: f64, segs: usize) -> Self {
        Self::cylinder(0.0, r, h, segs)
    }
    /// Wind every triangle the way its normals point.
    fn facing_out(mut self) -> Self {
        for t in self.idx.as_chunks_mut::<3>().0 {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(self.pos[i as usize]));
            let n: Vec3 = t.iter().map(|&i| Vec3::from(self.nrm[i as usize])).sum();
            if (b - a).cross(c - a).dot(n) < 0.0 {
                t.swap(1, 2);
            }
        }
        self
    }
}

/// How finely to sculpt, and how much shade to bake into the creases.
#[derive(Clone, Copy, Debug)]
pub struct Sculpt {
    /// Cells per world unit. A part needs at least four across its thinnest limb.
    pub detail: f64,
    pub max_samples: f64,
    pub ao: f64,
    pub ao_reach: f64,
    /// Height of the ground the piece sits on, if any.
    pub floor: Option<f64>,
}
impl Default for Sculpt {
    fn default() -> Self {
        Sculpt { detail: 48.0, max_samples: 3e6, ao: 1.0, ao_reach: 0.25, floor: None }
    }
}

const CORNER: [[usize; 3]; 8] = [[0, 0, 0], [1, 0, 0], [0, 1, 0], [1, 1, 0], [0, 0, 1], [1, 0, 1], [0, 1, 1], [1, 1, 1]];
const EDGES: [[usize; 2]; 12] = [[0, 1], [2, 3], [4, 5], [6, 7], [0, 2], [1, 3], [4, 6], [5, 7], [0, 4], [1, 5], [2, 6], [3, 7]];

/// A shape to a mesh: surface nets over a grid, normals from the field, so pieces melt smoothly. Where the shape runs
/// past its bounds it is closed with a flat face. A coarse pass finds the surface; only cells near it are sampled finely.
pub fn sculpt(shape: &Sdf, b: Bounds, o: Sculpt) -> Geometry {
    let started = Instant::now();
    let cell = (1.0 / o.detail).max(((b[3] - b[0]) * (b[4] - b[1]) * (b[5] - b[2]) / o.max_samples).cbrt());
    let f = |x: f64, y: f64, z: f64| shape.eval(x, y, z).max(b[0] - x).max(x - b[3]).max(b[1] - y).max(y - b[4]).max(b[2] - z).max(z - b[5]);
    let pad = cell * 1.5;
    let [x0, y0, z0] = [b[0] - pad, b[1] - pad, b[2] - pad];
    let count = |k: usize| ((b[k + 3] + pad - (b[k] - pad)) / cell).ceil() as usize + 1;
    let (nx, ny, nz) = (count(0), count(1), count(2));
    let coarse_n = |n: usize| (n - 1).div_ceil(4) + 1;
    let (cx, cy, cz) = (coarse_n(nx), coarse_n(ny), coarse_n(nz));
    let far = (cell * 4.0 * 1.2) as f32;

    let mut coarse = vec![0f32; cx * cy * cz];
    coarse.par_chunks_mut(cx).enumerate().for_each(|(r, row)| {
        let (y, z) = (y0 + (r % cy) as f64 * 4.0 * cell, z0 + (r / cy) as f64 * 4.0 * cell);
        for (i, v) in row.iter_mut().enumerate() {
            *v = f(x0 + i as f64 * 4.0 * cell, y, z) as f32;
        }
    });

    // Blocks of 4 x 4 x 4 cells that the surface may pass through.
    let (bx, by, bz) = (cx - 1, cy - 1, cz - 1);
    let mut active = vec![false; bx * by * bz];
    let mut slab = vec![false; bz];
    for k in 0..bz {
        for j in 0..by {
            for i in 0..bx {
                let v = CORNER.map(|c| coarse[i + c[0] + cx * (j + c[1] + cy * (k + c[2]))]);
                let neg = v.iter().filter(|v| **v < 0.0).count();
                if v.iter().any(|v| v.abs() <= far) || (neg != 0 && neg != 8) {
                    active[i + bx * (j + by * k)] = true;
                    slab[k] = true;
                }
            }
        }
    }

    let near = |i: usize| (i + 2) / 4;
    let mut field = vec![0f32; nx * ny * nz];
    field.par_chunks_mut(nx).enumerate().for_each(|(r, row)| {
        let (j, k) = (r % ny, r / ny);
        let bk = k / 4;
        let quiet = bk < bz && !slab[bk] && (bk == 0 || !slab[bk - 1]);
        let base = cx * (near(j) + cy * near(k));
        let (y, z) = (y0 + j as f64 * cell, z0 + k as f64 * cell);
        for (i, v) in row.iter_mut().enumerate() {
            let c = coarse[base + near(i)];
            *v = if quiet || c.abs() > far || (i % 4 == 0 && j % 4 == 0 && k % 4 == 0) { c } else { f(x0 + i as f64 * cell, y, z) as f32 };
        }
    });

    // One vertex in every cell the surface crosses, moved onto it.
    let (mx, my) = (nx - 1, ny - 1);
    let found: Vec<Vec<(usize, DVec3, DVec3)>> = (0..nz - 1)
        .into_par_iter()
        .map(|k| {
            let mut out = vec![];
            if !slab[k / 4] {
                return out;
            }
            for j in 0..my {
                for i in 0..mx {
                    if !active[i / 4 + bx * (j / 4 + by * (k / 4))] {
                        continue;
                    }
                    let v = CORNER.map(|c| field[i + c[0] + nx * (j + c[1] + ny * (k + c[2]))]);
                    let neg = v.iter().filter(|v| **v < 0.0).count();
                    if neg == 0 || neg == 8 {
                        continue;
                    }
                    let (mut s, mut n) = (DVec3::ZERO, 0.0);
                    for [a, b] in EDGES {
                        if (v[a] < 0.0) != (v[b] < 0.0) {
                            let t = v[a] as f64 / (v[a] as f64 - v[b] as f64);
                            let at = |c: usize| DVec3::new(CORNER[c][0] as f64, CORNER[c][1] as f64, CORNER[c][2] as f64);
                            s += at(a) + (at(b) - at(a)) * t;
                            n += 1.0;
                        }
                    }
                    let mut p = DVec3::new(x0, y0, z0) + (DVec3::new(i as f64, j as f64, k as f64) + s / n) * cell;
                    let e = cell * 0.25;
                    let d0 = f(p.x + e, p.y - e, p.z - e);
                    let d1 = f(p.x - e, p.y - e, p.z + e);
                    let d2 = f(p.x - e, p.y + e, p.z - e);
                    let d3 = f(p.x + e, p.y + e, p.z + e);
                    let g = DVec3::new(d0 - d1 - d2 + d3, d2 + d3 - d0 - d1, d1 + d3 - d0 - d2).normalize_or_zero();
                    let d = (d0 + d1 + d2 + d3) * 0.25;
                    if d.abs() < cell {
                        p -= g * d;
                    }
                    out.push((i + mx * (j + my * k), p, g));
                }
            }
            out
        })
        .collect();
    let verts: Vec<_> = found.into_iter().flatten().collect();
    let mut vid = vec![u32::MAX; mx * my * (nz - 1)];
    for (n, v) in verts.iter().enumerate() {
        vid[v.0] = n as u32;
    }

    // A quad across every grid edge that crosses the surface.
    let mut idx = Vec::with_capacity(verts.len() * 6);
    let mxy = mx * my;
    for &(c, _, _) in &verts {
        let (k, j, i) = (c / mxy, c % mxy / mx, c % mx);
        if i == 0 || j == 0 || k == 0 {
            continue;
        }
        let here = i + nx * (j + ny * k);
        let inside = field[here] < 0.0;
        let mut quad = |next: usize, q: [usize; 4]| {
            if inside == (field[next] < 0.0) {
                return;
            }
            let [a, b, c, d] = q.map(|q| vid[q]);
            if [a, b, c, d].contains(&u32::MAX) {
                return;
            }
            idx.extend(if inside { [a, b, c, a, c, d] } else { [a, c, b, a, d, c] });
        };
        quad(here + 1, [c - mx - mxy, c - mxy, c, c - mx]);
        quad(here + nx, [c - 1 - mxy, c - 1, c, c - mxy]);
        quad(here + nx * ny, [c - 1 - mx, c - mx, c, c - 1]);
    }

    // Shade in the creases, under arms, and where the piece sits on the floor.
    let col = (o.ao > 0.0).then(|| {
        verts
            .par_iter()
            .map(|(_, p, n)| {
                let (mut occ, mut w) = (0.0, 1.0);
                for i in 1..=5 {
                    let h = o.ao_reach * i as f64 / 5.0;
                    let q = *p + *n * h;
                    let d = f(q.x, q.y, q.z);
                    let d = o.floor.map_or(d, |fl| d.min(q.y - fl));
                    occ += w * (h - d).max(0.0) / o.ao_reach;
                    w *= 0.62;
                }
                let a = (1.0 - o.ao * occ * 1.35).max(0.25);
                f3(a, a * 0.985 + 0.01 * (1.0 - a), a * 0.97)
            })
            .collect()
    });

    let mut cuts = [0usize; 5];
    let eps = cell * 0.05;
    for (_, p, n) in &verts {
        let hits = [
            n.x < -0.98 && (p.x - b[0]).abs() < eps,
            n.x > 0.98 && (p.x - b[3]).abs() < eps,
            n.y > 0.98 && (p.y - b[4]).abs() < eps,
            n.z < -0.98 && (p.z - b[2]).abs() < eps,
            n.z > 0.98 && (p.z - b[5]).abs() < eps,
        ];
        for (c, h) in cuts.iter_mut().zip(hits) {
            *c += h as usize;
        }
    }
    let cut = ["left", "right", "top", "back", "front"].into_iter().zip(cuts).filter(|(_, n)| *n > 12).map(|(s, _)| s).collect();
    let mut g = Geometry::new(
        verts.iter().map(|v| v.1.as_vec3().to_array()).collect(),
        verts.iter().map(|v| v.2.as_vec3().to_array()).collect(),
        idx,
    );
    g.col = col;
    g.cost = Some(Cost { ms: started.elapsed().as_secs_f64() * 1e3, cell, cut });
    g
}
