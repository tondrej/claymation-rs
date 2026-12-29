//! A four-legged animal as a modeller would build one: a chest and a haunch melted together, legs that end in paws,
//! a head with a muzzle, ears and eyes, and a tail. Facing +x, standing on y = 0, about a unit long.

use crate::geometry::Geometry;
use crate::kit::*;
use crate::scene::*;
use crate::sdf::{Sdf, op, sd};
use glam::{DQuat, DVec3};
use std::f64::consts::PI;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pose {
    Stand,
    Sit,
    /// Lying with the paws tucked under.
    Loaf,
    /// Asleep nose to tail.
    Curl,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ears {
    Cat,
    Fox,
    Round,
    Floppy,
    None,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tail {
    Thin,
    Brush,
    Stub,
    None,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Eyes {
    Open,
    Closed,
    None,
}

#[derive(Clone, Debug)]
pub struct Critter {
    pub pose: Pose,
    pub ears: Ears,
    /// 0 is a cat's flat face, 1 a fox's long snout.
    pub muzzle: f64,
    pub tail: Tail,
    pub eyes: Eyes,
    pub legs: f64,
    pub plump: f64,
    pub coat: u32,
    pub belly: u32,
    /// Ear tips and socks.
    pub points: Option<u32>,
    pub nose: u32,
    pub eye: u32,
    pub iris: Option<u32>,
    pub stripe: Option<u32>,
    pub ear: Option<u32>,
    /// Tabby bands, 0..1.
    pub stripes: f64,
    pub seed: i32,
    pub detail: f64,
    pub clay: Clay,
}
impl Default for Critter {
    fn default() -> Self {
        Critter {
            pose: Pose::Stand,
            ears: Ears::Cat,
            muzzle: 0.3,
            tail: Tail::Thin,
            eyes: Eyes::Open,
            legs: 0.5,
            plump: 1.0,
            coat: 0xd9823b,
            belly: 0xf3e6d0,
            points: None,
            nose: 0x3a2a26,
            eye: 0x1a120d,
            iris: None,
            stripe: None,
            ear: None,
            stripes: 0.0,
            seed: 1,
            detail: 90.0,
            clay: m().scale(6.0).prints(0.65),
        }
    }
}
/// The parts that move: `head` turns about its own centre; breathe by squashing `body`.
pub struct Animal {
    pub group: Id,
    pub head: Id,
    pub body: Id,
}

const W: f64 = 0.025;
fn above(v: f64, t: f64) -> f64 {
    smoothstep(v, t - W, t + W)
}
fn below(v: f64, t: f64) -> f64 {
    1.0 - above(v, t)
}
fn soft(a: f64) -> f64 {
    smoothstep(a, 0.0, 1.0)
}

/// A tube along a smooth path, its radius following a profile over 0..1. Also returns where it ends.
fn tube(pts: &[[f64; 3]], rad: &dyn Fn(f64) -> f64, n: usize) -> (Sdf, [f64; 3]) {
    let last = pts.len() as i64 - 1;
    let at = |u: f64| {
        let f = u * last as f64;
        let i = (f.floor() as i64).min(last - 1);
        let t = f - i as f64;
        let p = |k: i64| pts[k.clamp(0, last) as usize];
        let (a, b, c, d) = (p(i - 1), p(i), p(i + 1), p(i + 2));
        [0, 1, 2].map(|j| 0.5 * (2.0 * b[j] + (c[j] - a[j]) * t + (2.0 * a[j] - 5.0 * b[j] + 4.0 * c[j] - d[j]) * t * t + (3.0 * b[j] - a[j] - 3.0 * c[j] + d[j]) * t * t * t))
    };
    let u = |k: usize| k as f64 / n as f64;
    (op::union((0..n).map(|k| sd::capsule(at(u(k)), at(u(k + 1)), rad(u(k)), rad(u(k + 1))))), at(1.0))
}

impl Scene {
    pub fn critter(&mut self, parent: Id, o: &Critter) -> Animal {
        let p = o.plump;
        let brush = o.tail == Tail::Brush;
        let tail_rad = |u: f64| match o.tail {
            Tail::Thin => (0.045 - 0.012 * u) * p,
            Tail::Brush => (0.06 + 0.09 * (PI * (u * 1.15).min(1.0)).sin().max(0.0).powf(0.7)) * p,
            _ => 0.06 * p,
        };
        let mut parts = vec![];
        let (head_at, mut yaw, pitch, sock, bb);
        let tail_path: Vec<[f64; 3]>;
        let mut paws: Vec<[f64; 3]> = vec![];
        let stub = o.tail == Tail::Stub;
        let by = 0.16 + 0.3 * o.legs + 0.14 * p;
        yaw = 0.0;
        match o.pose {
            Pose::Stand => {
                parts.push(op::blend(0.14, [sd::ellipsoid(0.2, by + 0.02, 0.0, 0.24 * p, 0.17 * p, 0.15 * p), sd::ellipsoid(-0.2, by, 0.0, 0.23 * p, 0.165 * p, 0.15 * p)]));
                for x in [0.22, -0.21] {
                    for z in [-0.085, 0.085] {
                        parts.push(sd::capsule([x, by - 0.03, z * p], [x + 0.01, 0.06, z], 0.062 * p, 0.045));
                        parts.push(sd::ellipsoid(x + 0.04, 0.034, z, 0.066, 0.036, 0.05));
                    }
                }
                parts.push(sd::capsule([0.3, by + 0.06, 0.0], [0.4, by + 0.17, 0.0], 0.09 * p, 0.075));
                (head_at, pitch, sock) = ([0.44, by + 0.2, 0.0], -0.1, 0.12);
                tail_path = if brush {
                    vec![[-0.38, by + 0.02, 0.0], [-0.55, by - 0.08, 0.0], [-0.68, by - 0.1, 0.02], [-0.82, by - 0.04, 0.03]]
                } else if stub {
                    vec![[-0.38, by + 0.04, 0.0], [-0.45, by + 0.07, 0.0]]
                } else {
                    vec![[-0.38, by + 0.04, 0.0], [-0.52, by + 0.1, 0.0], [-0.58, by + 0.26, 0.02], [-0.53, by + 0.4, 0.03]]
                };
                bb = [-0.98, -0.01, -0.3, 0.5, 0.95, 0.3];
            }
            Pose::Loaf => {
                parts.push(op::blend(0.12, [sd::ellipsoid(-0.04, 0.19 * p, 0.0, 0.34 * p, 0.19 * p, 0.2 * p), sd::ellipsoid(0.18, 0.2 * p, 0.0, 0.19 * p, 0.18 * p, 0.18 * p)]));
                for z in [-0.075, 0.075] {
                    parts.push(sd::ellipsoid(0.37, 0.036, z, 0.072, 0.038, 0.052));
                }
                parts.push(sd::ellipsoid(-0.22, 0.05, 0.17 * p, 0.1, 0.05, 0.06));
                (head_at, pitch, sock) = ([0.37, 0.36 * p, 0.0], 0.05, 0.07);
                tail_path = if stub {
                    vec![[-0.36, 0.08, 0.0], [-0.42, 0.09, 0.02]]
                } else {
                    vec![[-0.34, 0.07, 0.03], [-0.3, 0.05, 0.19], [-0.05, 0.045, 0.255 * p], [0.2, 0.045, 0.225 * p], [0.31, 0.045, 0.13]]
                };
                bb = [-0.58, -0.01, -0.33, 0.55, 0.5, 0.45];
            }
            Pose::Sit => {
                parts.push(op::blend(
                    0.12,
                    [
                        sd::ellipsoid(-0.15, 0.18, 0.0, 0.21 * p, 0.18 * p, 0.17 * p),
                        sd::capsule([-0.1, 0.27, 0.0], [0.09, 0.47, 0.0], 0.15 * p, 0.115 * p),
                        sd::ellipsoid(0.12, 0.38, 0.0, 0.11 * p, 0.17, 0.115 * p),
                    ],
                ));
                for z in [-1.0, 1.0] {
                    parts.push(sd::ellipsoid(-0.08, 0.15, z * 0.12 * p, 0.15, 0.14, 0.075));
                    parts.push(sd::ellipsoid(0.07, 0.036, z * 0.165 * p, 0.1, 0.038, 0.05));
                    parts.push(sd::capsule([0.14, 0.34, z * 0.062 * p], [0.19, 0.06, z * 0.06], 0.062 * p, 0.045));
                    parts.push(sd::ellipsoid(0.225, 0.034, z * 0.06, 0.066, 0.036, 0.05));
                }
                parts.push(sd::capsule([0.1, 0.48, 0.0], [0.16, 0.6, 0.0], 0.1 * p, 0.08));
                (head_at, pitch, sock) = ([0.19, 0.67, 0.0], -0.04, 0.09);
                tail_path = if stub {
                    vec![[-0.32, 0.1, 0.0], [-0.4, 0.12, 0.0]]
                } else {
                    vec![[-0.3, 0.08, 0.0], [-0.44, 0.06, 0.1], [-0.3, 0.05, 0.29 * p], [-0.04, 0.05, 0.31 * p], [0.16, 0.05, 0.25 * p]]
                };
                bb = [-0.62, -0.01, -0.46, 0.4, 0.75, 0.46];
            }
            Pose::Curl => {
                // The back is an arc open towards +z, the head rests at its front end and the tail wraps round to it.
                let spine: Vec<[f64; 3]> = (0..=6)
                    .map(|k| {
                        let a = (-5.0 + k as f64 * 32.0f64).to_radians();
                        [0.25 * a.cos(), 0.15 * p, -0.25 * a.sin() * 0.95]
                    })
                    .collect();
                parts.push(tube(&spine, &|u| (0.16 + 0.03 * u) * p, 12).0);
                parts.push(sd::ellipsoid(-0.12, 0.045, 0.1, 0.1, 0.045, 0.06));
                let paw_y = if brush { 0.22 } else { 0.12 } * p;
                for dx in [0.0, 0.11] {
                    parts.push(sd::capsule([0.22 + dx * 0.4, 0.12, 0.08], [dx, paw_y, 0.31], 0.045, 0.035));
                    parts.push(sd::ellipsoid(-0.02 + dx, paw_y, 0.34, 0.05, 0.03, 0.045));
                    paws.push([-0.02 + dx, paw_y, 0.34]);
                }
                yaw = -2.0;
                (head_at, pitch, sock) = ([0.15, if brush { 0.27 } else { 0.19 } * p, 0.21], 0.04, 0.06);
                tail_path = if stub {
                    vec![[-0.38, 0.1, -0.05], [-0.42, 0.1, 0.0]]
                } else {
                    vec![[-0.3, 0.1, -0.12], [-0.42, 0.08, 0.08], [-0.3, 0.07, 0.27 * p], [-0.04, 0.07, 0.34 * p], [0.18, 0.08, 0.3 * p], [0.3, 0.08, 0.2]]
                };
                bb = [-0.58, -0.01, -0.33, 0.55, 0.5, 0.45];
            }
        }
        let tail_end = (o.tail != Tail::None).then(|| {
            let (f, end) = tube(&tail_path, &tail_rad, 14);
            parts.push(f);
            end
        });
        let (coat, belly, pts) = (hex(o.coat), hex(o.belly), o.points.map(hex));
        let dark = o.stripe.map_or(coat.map(|v| v * 0.62), hex);
        let inner = o.ear.map(hex);
        let (pose, stripes, h) = (o.pose, o.stripes, 0.16 + 0.3 * o.legs);
        let body_paint = move |x: f64, y: f64, z: f64, _: DVec3| {
            let mut c = coat;
            if stripes > 0.0 && y > 0.18 {
                let s = (if pose == Pose::Sit { (x + y) * 42.0 } else { x * 34.0 } + (z * 9.0).sin() * 1.5).sin();
                c = lerp(c, dark, stripes * soft((s - 0.35) / 0.4));
            }
            let b = match pose {
                Pose::Stand => (below(y, by - 0.08 * p) * above(y, h + 0.03) * below(x.abs(), 0.34)).max(above(x, 0.3) * below(y, by + 0.12) * above(y, by - 0.1)),
                Pose::Loaf => above(x, 0.3) * above(y, 0.07) * below(y, 0.3) * below(z.abs(), 0.1),
                Pose::Sit => above(x, 0.15) * above(y, 0.26) * below(y, 0.58) * below(z.abs(), 0.075),
                Pose::Curl => above(z, 0.02) * below(z, 0.2) * below(y, 0.12) * above(x, 0.05),
            };
            c = lerp(c, belly, 0.95 * b);
            let near = |q: &[f64; 3]| (DVec3::new(x, y, z) - DVec3::from(*q)).length();
            if let Some(pts) = pts {
                if y < sock {
                    c = lerp(c, pts, soft((sock - y) / 0.04));
                }
                for q in &paws {
                    c = lerp(c, pts, soft((0.065 - near(q)) / 0.02));
                }
            }
            match tail_end {
                Some(e) if brush => lerp(c, belly, soft((0.16 - near(&e)) / 0.05)),
                _ => c,
            }
        };
        let group = self.group(parent);
        let body = self.piece(group, op::blend(0.05, parts), bb, o.coat, seed(o.seed).lumps(0.9).dents(3).detail(o.detail).clay(o.clay).paint(body_paint));

        // The head, in its own space: facing +x, centred on the skull.
        let mz = o.muzzle;
        let ml = 0.05 + 0.15 * mz;
        let mut hp = vec![op::blend(
            0.06,
            [sd::ellipsoid(0.0, 0.0, 0.0, 0.13, 0.115, 0.125), sd::capsule([0.05, -0.03, 0.0], [0.05 + ml, -0.05, 0.0], 0.075 - 0.025 * mz, 0.045 - 0.012 * mz)],
        )];
        if mz < 0.5 {
            hp.extend([0.045, -0.045].map(|z| sd::ellipsoid(0.06, -0.04, z, 0.06, 0.045, 0.05)));
        }
        for s in [-1.0, 1.0] {
            // The tips lean out. Leaning in, the outer edge of the base would stick out of the head.
            let cone = |r: f64, h: f64, lean: f64, x: f64, y: f64| op::shift(op::rotate_x(sd::cone(0.0, 0.0, 0.0, r, 0.012, h), s * lean), x, y, s * 0.07);
            match o.ears {
                Ears::Cat => hp.push(cone(0.06, 0.13, 0.35, -0.015, 0.07)),
                Ears::Fox => hp.push(cone(0.07, 0.17, 0.3, -0.02, 0.065)),
                Ears::Round => hp.push(sd::ellipsoid(-0.03, 0.1, s * 0.085, 0.025, 0.055, 0.055)),
                Ears::Floppy => hp.push(op::shift(op::rotate_x(sd::ellipsoid(0.0, -0.06, 0.0, 0.055, 0.1, 0.025), s * 0.25), -0.02, 0.04, s * 0.12)),
                Ears::None => {}
            }
        }
        let mut f = op::blend(0.03, hp);
        let lids = (o.eyes == Eyes::Closed)
            .then(|| op::union([-1.0, 1.0].map(|s| sd::coil(&[[0.085, 0.032, s * 0.04], [0.1, 0.022, s * 0.06], [0.095, 0.03, s * 0.085]], 0.008, 0.008))));
        if let Some(l) = &lids {
            f = op::carve(0.006, f, l);
        }
        let lips = sd::coil(&[[0.08 + ml, -0.07, -0.026], [0.093 + ml, -0.079, 0.0], [0.08 + ml, -0.07, 0.026]], 0.009, 0.009);
        f = op::carve(0.012, f, &lips);
        let head_paint = move |x: f64, y: f64, z: f64, n: DVec3| {
            let mut c = coat;
            if stripes > 0.0 && y > 0.04 {
                c = lerp(c, dark, stripes * soft(((z * 75.0).cos() - 0.4) / 0.4) * soft((0.11 - x) / 0.04));
            }
            c = lerp(c, belly, 0.95 * below(y, -0.035).max(above(x, 0.07) * below(y, if mz >= 0.5 { -0.01 } else { 0.0 })));
            if let Some(i) = inner
                && y > 0.095
            {
                c = lerp(c, i, soft((n.x - 0.45) / 0.3) * soft((y - 0.095) / 0.02) * soft((0.19 - y) / 0.02));
            }
            if let Some(pts) = pts
                && y > 0.15
            {
                c = lerp(c, pts, soft((y - 0.15) / 0.04));
            }
            let mut k = 1.0 - 0.5 * (1.0 - smoothstep(lips.eval(x, y, z), 0.001, 0.009));
            if let Some(l) = &lids {
                k *= 1.0 - 0.45 * (1.0 - smoothstep(l.eval(x, y, z), 0.004, 0.016));
            }
            c.map(|v| v * k)
        };
        let head = self.group(group);
        let look = seed(o.seed + 1).lumps(0.5).dents(1).detail(o.detail * 1.6).aloft().clay(o.clay).paint(head_paint);
        self.piece(head, f, [-0.16, -0.14, -0.2, 0.17 + ml, 0.3, 0.2], o.coat, look);
        let nose = self.mesh(head, solid(Geometry::sphere(0.022 + 0.006 * mz, 16, 12), bead(o.nose)));
        self[nose].at(0.085 + ml, -0.04 + 0.005 * mz, 0.0).stretch(0.8, 0.8, 1.2);
        if o.eyes == Eyes::Open {
            for s in [-1.0, 1.0] {
                let e = self.mesh(head, solid(Geometry::sphere(0.026, 18, 14), bead(o.iris.unwrap_or(o.eye))));
                self[e].at(0.085, 0.03, s * 0.062);
                if o.iris.is_some() {
                    let q = self.mesh(e, solid(Geometry::sphere(0.026, 18, 14), bead(o.eye)));
                    self[q].at(0.0195, 0.001, s * 0.006).stretch(0.35, 0.68, 0.42);
                }
            }
        }
        self[head].pos = head_at.into();
        self[head].rot = DQuat::from_rotation_y(yaw) * DQuat::from_rotation_z(pitch);
        Animal { group, head, body }
    }
}
