//! A character with squash and stretch along a hop path, a belly pressed onto a body, carved details, ripples swapped
//! each frame, and a set dressed in depth: blurred grass in front, the pond in the middle, a bank of flowers, soft hills.

use crate::prelude::*;

pub const FILM: Film = Film { name: "lily-pond", about: "A frog hops between lily pads on a little clay pond", meta, build };

fn meta() -> Meta {
    Meta {
        seconds: 4.5,
        light: "morning",
        set: Set { backdrop: 0xcfe2ea, size: 10.0, back: Some(7.0), shadow_size: Some(4.2), ..Set::default() },
        lens: Some(Lens { focus: 0.42, band: 0.22, blur: 3.0, ..Lens::default() }),
        still: 0.25,
        ..Meta::default()
    }
}

const SX: f64 = 1.25;
const SZ: f64 = 0.78;
/// The pond's uneven, hand-cut outline: how far it reaches at an angle.
fn edge(a: f64) -> f64 {
    2.62 * (1.0 + 0.07 * (2.0 * a + 0.6).sin() + 0.045 * (3.0 * a + 2.1).sin() + 0.025 * (5.0 * a + 0.3).sin())
}
/// A place on the bank, `out` beyond the rim.
fn bank(a: f64, out: f64) -> (f64, f64) {
    let r = edge(a) + 0.2 + out;
    (a.cos() * r * SX, a.sin() * r * SZ)
}
/// A tall coil, slightly bent, with a leaf and perhaps a brown seed head.
fn reed(s: &mut Scene, (x, z): (f64, f64), h: f64, lean: f64, n: i32, headed: bool) {
    let stem = sd::coil(&[[0.0; 3], [lean * 0.3, h * 0.5, 0.0], [lean, h, 0.02]], 0.04, 0.024);
    let stem = s.piece(ROOT, stem, [-0.35, -0.05, -0.2, 0.35, h + 0.1, 0.2], 0x5f9a45, seed(100 + n).lumps(0.5).dents(0).detail(56.0));
    s[stem].at(x, 0.0, z);
    if headed {
        let head = s.piece(ROOT, sd::capsule([0.0; 3], [0.0, 0.34, 0.0], 0.075, 0.07), [-0.1, -0.1, -0.1, 0.1, 0.44, 0.1], 0x7a4b2e, seed(120 + n).dents(1).detail(76.0).aloft());
        s[head].at(x + lean * 0.95, h - 0.44, z).turn(0.0, 0.0, -lean * 0.5);
    }
    let leaf = op::intersect(sd::ellipsoid(0.0, h * 0.35, 0.0, 0.1, h * 0.38, 0.03), sd::cube(0.0, h * 0.35, 0.0, 0.2, h * 0.4, 0.2, 0.01));
    let leaf = s.piece(ROOT, leaf, [-0.15, -0.05, -0.08, 0.15, h * 0.75, 0.08], 0x75b257, seed(140 + n).lumps(0.4).dents(0).detail(56.0));
    s[leaf].at(x + 0.09, 0.0, z + 0.05).turn(0.05, n as f64, -0.25 - lean * 0.4);
}
/// A flattened disc with a notch and carved veins.
pub fn pad(r: f64) -> Sdf {
    let mut f = op::carve(0.03, sd::cylinder(0.0, 0.0, 0.0, r, 0.035, 0.03), sd::cube(r * 0.7, 0.0, 0.0, r * 0.7, 0.2, 0.06, 0.02));
    for i in 0..6 {
        let (sn, c) = (0.6 + i as f64 * 0.95).sin_cos();
        f = op::carve(0.02, f, sd::capsule([0.0, 0.04, 0.0], [c * r * 0.8, 0.04, sn * r * 0.8], 0.012, 0.012));
    }
    f
}
/// The frog. Origin at its feet; faces +z.
pub fn frog(s: &mut Scene, parent: Id) -> Id {
    let frog = s.group(parent);
    let torso = op::blend(0.12, [sd::ellipsoid(0.0, 0.3, 0.0, 0.36, 0.27, 0.33), sd::ellipsoid(0.0, 0.44, 0.12, 0.3, 0.2, 0.25)]);
    let both = |f: fn(f64) -> Sdf| [f(-1.0), f(1.0)];
    let mut parts = vec![torso.clone()];
    parts.extend(both(|x| sd::ellipsoid(x * 0.17, 0.6, 0.16, 0.12, 0.11, 0.11))); // eye bumps
    parts.extend(both(|x| sd::capsule([x * 0.28, 0.14, -0.08], [x * 0.44, 0.06, 0.12], 0.11, 0.08))); // thighs
    parts.extend(both(|x| sd::capsule([x * 0.2, 0.25, 0.22], [x * 0.24, 0.04, 0.32], 0.06, 0.045))); // arms
    let mouth = sd::coil(&[[-0.2, 0.42, 0.3], [-0.1, 0.385, 0.37], [0.0, 0.378, 0.385], [0.1, 0.385, 0.37], [0.2, 0.42, 0.3]], 0.016, 0.016);
    s.piece(frog, op::carve(0.02, op::blend(0.08, parts), mouth), [-0.62, -0.05, -0.5, 0.62, 0.8, 0.6], 0x6fbf4a, seed(160).dents(2).detail(64.0));
    let belly = op::skin(torso, sd::ellipsoid(0.0, 0.17, 0.3, 0.24, 0.17, 0.3), 0.03, 0.04);
    s.piece(frog, belly, [-0.4, -0.02, 0.0, 0.4, 0.55, 0.5], 0xd9eaa2, seed(161).lumps(0.4).dents(0).detail(64.0));
    let feet = both(|x| sd::ellipsoid(x * 0.42, 0.03, 0.2, 0.13, 0.04, 0.1)).into_iter().chain(both(|x| sd::ellipsoid(x * 0.25, 0.03, 0.36, 0.08, 0.035, 0.07)));
    s.piece(frog, op::union(feet), [-0.6, -0.03, -0.05, 0.6, 0.1, 0.5], 0x5aa83a, seed(162).dents(0).detail(70.0));
    let cheeks = op::union(both(|x| sd::ellipsoid(x * 0.24, 0.42, 0.27, 0.055, 0.035, 0.02)));
    s.piece(frog, cheeks, [-0.35, 0.35, 0.2, 0.35, 0.5, 0.33], 0xf28c8c, seed(163).lumps(0.2).dents(0).detail(120.0).aloft());
    for side in [-1.0, 1.0] {
        let e = s.eye(frog, 0.1);
        s[e].at(side * 0.17, 0.66, 0.2).turn(0.0, side * 0.2, 0.0);
    }
    frog
}
/// The short way round from facing `a` to facing `b`.
fn turn_to(b: f64) -> f64 {
    b.sin().atan2(b.cos())
}

fn build(s: &mut Scene) -> Live {
    // The ground: a lawn laid over the table, darker toward the back where the hills start.
    let lawn = Geometry::sheet(30.0, 17.0, 80, 48).translate(0.0, 0.0, 0.5).color_by(|_, _, z| {
        let a = 0.84 + 0.16 * ((z + 6.0) / 5.0).clamp(0.0, 1.0);
        [a, a, a * 0.97]
    });
    let grass = m().scale(2.2).detail(1.3).prints(0.3).shine(0.15).vertex_colors(true).color(0xa3c466);
    let lawn = s.mesh(ROOT, mesh(lawn, grass, false, true));
    s[lawn].at(0.0, 0.004, 0.0);

    // Soft hills on its far edge: far ones paler and bluer, near ones warmer, and a few lollipop trees on top.
    let green = [0xa9c6a6, 0xb7cf8a, 0x93b872].map(|c| Arc::new(m().scale(1.2).detail(0.8).shine(0.1).boil(0.002).wax(0.5).color(c)));
    let dome = Arc::new(Geometry::sphere_part(1.0, 48, 24, PI / 2.0));
    for (x, z, r, h, k) in [(-7.5, -8.4, 5.2, 0.95, 0), (-0.8, -9.0, 5.6, 1.15, 0), (6.2, -8.6, 5.0, 1.0, 0), (-4.4, -7.0, 3.8, 0.62, 1), (3.4, -6.9, 4.0, 0.7, 2), (10.0, -7.4, 3.6, 0.75, 1)] {
        let hill = s.mesh(ROOT, mesh(dome.clone(), green[k].clone(), false, false));
        s[hill].at(x, 0.0, z).stretch(r, h, r * 0.55);
    }
    let wood = Arc::new(m().scale(3.0).shine(0.1).color(0x8a6447));
    let crowns = [0x6f9e55, 0x86ad5c, 0x5e8f52].map(|c| Arc::new(m().scale(2.4).shine(0.1).wax(0.6).color(c)));
    for (i, (x, z, y, k)) in [(-4.9, -7.2, 0.3, 0), (-4.35, -7.4, 0.32, 1), (3.0, -7.3, 0.38, 2), (4.6, -7.5, 0.3, 0)].into_iter().enumerate() {
        let t = s.mesh(ROOT, mesh(Geometry::cylinder(0.05, 0.07, 0.4, 10), wood.clone(), false, false));
        s[t].at(x, y + 0.2, z);
        let c = s.mesh(ROOT, mesh(Geometry::sphere(0.27 + (i % 2) as f64 * 0.06, 28, 18), crowns[k].clone(), false, false));
        s[c].at(x, y + 0.55, z).stretch(1.0, 1.15, 1.0);
    }

    // The pond: a slab of blue clay sunk into a rim that is one rolled snake of mud laid round it.
    let pond = Sdf::func(|x, y, z| (x.hypot(z) - edge(z.atan2(x))).max((y - 0.05).abs() - 0.06));
    let blue = m().scale(2.5).detail(1.4).prints(0.3).shine(0.75);
    let water = s.piece(ROOT, pond, [-3.0, -0.05, -3.0, 3.0, 0.2, 3.0], 0x5fb3c9, seed(31).lumps(0.6).dents(4).detail(22.0).clay(blue));
    s[water].stretch(SX, 1.0, SZ);
    let round: Vec<[f64; 3]> = (0..=72)
        .map(|i| {
            let a = i as f64 / 72.0 * TAU;
            let r = edge(a) + 0.02;
            [a.cos() * r, 0.08 + 0.015 * (a * 5.0).sin(), a.sin() * r]
        })
        .collect();
    let rim = s.piece(ROOT, sd::coil(&round, 0.17, 0.17), [-3.3, -0.12, -3.3, 3.3, 0.3, 3.3], 0x8a6a4f, seed(32).lumps(1.5).dents(10).detail(34.0));
    s[rim].stretch(SX, 1.0, SZ);
    // Swirls on the water's top: thin pale coils lying flat.
    let pale = Arc::new(m().shine(0.8).detail(0.6).vertex_colors(true).color(0x8fd0dc));
    for n in 0..7 {
        let (k, a) = ((n % 3) as f64, n as f64 * 2.4);
        let pts: Vec<[f64; 3]> = (0..=10)
            .map(|i| {
                let (b, r) = (i as f64 * 0.42 + n as f64, (0.12 + k * 0.04) * (1.0 + i as f64 * 0.09));
                [b.cos() * r, 0.0, b.sin() * r]
            })
            .collect();
        let q = s.piece(ROOT, sd::coil(&pts, 0.022, 0.012), [-0.4, -0.05, -0.4, 0.4, 0.05, 0.4], &pale, seed(40 + n).lumps(0.3).dents(0).detail(70.0).aloft());
        s[q].at(a.cos() * (0.6 + k * 0.55) * SX, 0.105, a.sin() * (0.5 + k * 0.45) * SZ);
    }

    const PADS: [(f64, f64, f64, f64); 6] = [(-1.6, 0.3, 0.52, 0.4), (-0.1, -0.75, 0.6, 2.1), (1.55, 0.2, 0.52, 4.0), (0.05, 0.95, 0.5, 1.0), (-2.25, -0.75, 0.36, 5.1), (2.35, -0.85, 0.34, 3.0)];
    for (i, (x, z, r, a)) in PADS.into_iter().enumerate() {
        let look = seed(50 + i as i32).lumps(0.8).dents(3).detail(60.0).aloft();
        let p = s.piece(ROOT, pad(r), [-r - 0.1, -0.08, -r - 0.1, r + 0.1, 0.08, r + 0.1], if i % 2 == 1 { 0x6cae4f } else { 0x7dbd5a }, look);
        s[p].at(x, 0.14, z).turn(0.0, a, 0.0);
    }

    // A lotus on the back pad: rings of pointed petals round a yellow heart.
    let lotus = s.group(ROOT);
    s[lotus].at(-0.1, 0.16, -0.75);
    for (ring, len, color, lean) in [(0, 0.34, 0xee9ab4, 0.75), (1, 0.26, 0xf7c6d4, 0.35)] {
        let petal = op::blend(0.04, [sd::ellipsoid(0.0, len * 0.5, 0.0, len * 0.26, len * 0.5, len * 0.12), sd::drop(0.0, len * 0.7, 0.0, len * 0.12, 0.01, len * 0.38)]);
        for i in 0..7 {
            let p = s.piece(lotus, &petal, [-0.15, -0.02, -0.08, 0.15, len + 0.05, 0.08], color, seed(70 + ring * 10 + i).lumps(0.4).dents(0).detail(90.0).aloft());
            let a = i as f64 / 7.0 * TAU + ring as f64 * 0.45;
            s[p].at(a.cos() * 0.05, 0.0, a.sin() * 0.05).turn(0.0, -a + PI / 2.0, 0.0).rot *= DQuat::from_rotation_x(lean);
        }
    }
    s.piece(lotus, sd::sphere(0.0, 0.1, 0.0, 0.08), [-0.12, -0.02, -0.12, 0.12, 0.22, 0.12], 0xf2c84b, seed(90).dents(0).detail(90.0).aloft());

    // Reeds and cattails in clumps at the back left and back right of the bank.
    let clumps = [
        (-1.95, -0.2, 1.5, -0.12, true),
        (-1.72, -0.05, 1.15, 0.1, false),
        (-1.5, -0.22, 1.75, 0.16, true),
        (-2.15, -0.38, 1.25, -0.2, false),
        (-0.95, -0.1, 1.6, 0.14, true),
        (-0.75, 0.05, 1.2, -0.1, false),
        (-0.62, -0.15, 1.42, 0.2, true),
    ];
    for (i, (a, out, h, lean, headed)) in clumps.into_iter().enumerate() {
        reed(s, bank(a, out), h, lean, i as i32, headed);
    }

    // The bank: pebbles, daisies and grass tufts, sculpted once and set round the rim.
    let shelf = s.group(ROOT);
    let pebble = s.piece(shelf, sd::ellipsoid(0.0, 0.06, 0.0, 0.13, 0.07, 0.1), [-0.16, -0.02, -0.13, 0.16, 0.16, 0.13], 0xb9ad9c, seed(200).lumps(1.2).dents(1).detail(70.0));
    let tufts = [(0, 0x6aa444), (1, 0x7db552)].map(|(k, c)| {
        let blades = (0..4).map(|j| {
            let ((sn, co), l) = ((j as f64 * 1.7 + k as f64).sin_cos(), 0.22 + ((j + k) % 3) as f64 * 0.07);
            sd::capsule([co * 0.03, 0.0, sn * 0.03], [co * 0.12, l, sn * 0.12], 0.035, 0.012)
        });
        s.piece(shelf, op::union(blades), [-0.2, -0.02, -0.2, 0.2, 0.4, 0.2], c, seed(210 + k).lumps(0.3).dents(0).detail(80.0))
    });
    let daisy = s.group(shelf);
    s.piece(daisy, sd::coil(&[[0.0; 3], [0.02, 0.12, 0.0], [0.0, 0.24, 0.01]], 0.022, 0.016), [-0.06, -0.02, -0.05, 0.06, 0.28, 0.06], 0x5a9a42, seed(220).lumps(0.2).dents(0).detail(90.0));
    let ring = op::union((0..8).map(|j| op::rotate_y(sd::ellipsoid(0.06, 0.0, 0.0, 0.048, 0.014, 0.022), j as f64 / 8.0 * TAU)));
    let petals = s.piece(daisy, ring, [-0.13, -0.03, -0.13, 0.13, 0.03, 0.13], 0xf8f3ea, seed(221).lumps(0.2).dents(0).detail(110.0).aloft());
    s[petals].at(0.0, 0.25, 0.0);
    let heart = s.piece(daisy, sd::ellipsoid(0.0, 0.0, 0.0, 0.035, 0.022, 0.035), [-0.05, -0.03, -0.05, 0.05, 0.03, 0.05], 0xf2c13a, seed(222).dents(0).detail(120.0).aloft());
    s[heart].at(0.0, 0.265, 0.0);
    let mut place = |what: Id, x: f64, z: f64, size: f64, turn: f64| {
        let q = s.copy(what, ROOT);
        s[q].at(x, 0.0, z).turn(0.0, turn, 0.0).size(size);
    };
    for i in 0..26 {
        let k = i as f64;
        let (x, z) = bank(-PI + k / 26.0 * TAU + (k * 5.1).sin() * 0.08, 0.05 + ((i * 7) % 5) as f64 * 0.12);
        if z > 1.75 {
            continue; // the front of the bank sits under the lens; leave it clear
        }
        let turn = k * 2.39;
        match i % 3 {
            0 => place(pebble, x, z, 0.9 + (i % 4) as f64 * 0.2, turn),
            1 => place(tufts[i % 2], x, z, 1.25, turn),
            _ if z > -1.4 || i % 2 == 1 => place(daisy, x, z, 0.9 + (i % 4) as f64 * 0.12, turn),
            _ => {}
        }
    }
    // Right under the lens, at the two bottom corners: they blur into soft green shapes, as if peeking from the grass.
    let near = [(-2.6, 2.15, 3.2, 0.3), (-2.05, 2.35, 2.7, 1.9), (-1.5, 2.45, 2.0, 4.0), (-3.0, 1.95, 2.6, 2.7), (2.55, 2.15, 3.0, 1.1), (2.0, 2.4, 2.5, 3.3), (2.95, 1.9, 2.6, 5.2), (1.45, 2.5, 1.9, 0.7)];
    for (k, (x, z, size, turn)) in near.into_iter().enumerate() {
        place(tufts[k % 2], x, z, size, turn);
    }
    for (x, z, size, turn) in [(-2.3, 2.0, 2.2, 0.4), (2.3, 2.05, 2.0, 2.1), (-1.75, 2.55, 1.8, 1.2)] {
        place(daisy, x, z, size, turn);
    }
    s[shelf].visible = false;

    // A dragonfly that patrols the pond: a thin blue body and two pairs of wings that flick on alternate frames.
    let fly = s.group(ROOT);
    s[fly].size(1.7);
    s.piece(fly, sd::coil(&[[0.0, 0.0, -0.2], [0.0, 0.005, 0.0], [0.0, 0.0, 0.1]], 0.022, 0.012), [-0.05, -0.05, -0.25, 0.05, 0.05, 0.15], 0x2f7fb8, seed(230).lumps(0.1).dents(0).detail(120.0).aloft());
    let eyes = op::union([-0.022, 0.022].map(|x| sd::sphere(x, 0.01, 0.115, 0.026)));
    s.piece(fly, eyes, [-0.06, -0.03, 0.07, 0.06, 0.05, 0.16], 0x1d4f7a, seed(231).lumps(0.0).dents(0).detail(140.0).aloft());
    let gauze = Arc::new(m().shine(0.9).detail(0.3).prints(0.0).boil(0.001).wax(0.4).color(0xdcecf2).see_through(0.75));
    let wing = Arc::new(Geometry::sphere(1.0, 24, 8).scale(0.15, 0.006, 0.035));
    let wings = [(-1.0, 0.05), (1.0, 0.05), (-1.0, -0.01), (1.0, -0.01)].map(|(side, z)| {
        let w = s.mesh(fly, mesh(wing.clone(), gauze.clone(), true, false));
        s[w].at(side * 0.15, 0.02, z);
        (w, side)
    });

    let frog = frog(s, ROOT);

    // Ripple rings that spread where the frog takes off and lands.
    let foam = Arc::new(m().shine(0.9).detail(0.4).boil(0.002).color(0x9fd6e0));
    let hoop = Arc::new(Geometry::torus(1.0, 0.03, 10, 96).scale(1.0, 0.5, 1.0));
    let ripples = [0; 2].map(|_| s.mesh(ROOT, mesh(hoop.clone(), foam.clone(), false, true)));

    // Front-left pad, front pad, right pad and back to the start. Between hops the frog faces the camera, then turns
    // toward the next pad and crouches.
    const HOP: f64 = 1.5;
    let route = [0, 3, 2].map(|i: usize| DVec3::new(PADS[i].0, 0.18, PADS[i].1));
    Live::default()
        .resize(|s, a| {
            let wide = a >= 1.0;
            let target = if wide { [0.0, 0.42, 0.15] } else { [0.0, 0.4, -0.45] };
            let view = Frame { target, dir: [0.0, 0.36, 1.0], tall_dir: Some([0.0, 0.75, 1.0]), width: if wide { 5.8 } else { 3.4 }, height: 3.0, tall_fov: 36.0, ..Frame::default() };
            s.camera.frame(a, view);
        })
        .update(move |s, t, frame| {
            // A figure of eight over the back of the pond, one lap per loop.
            let u = t / 4.5 * TAU;
            s[fly].at(1.5 * u.sin(), 0.92 + 0.1 * (2.0 * u).sin(), -0.2 + 0.35 * (2.0 * u).sin()).turn(0.0, (1.6 * u.cos()).atan2(0.9 * (2.0 * u).cos()), -0.25 * u.cos());
            for (w, side) in wings {
                s[w].turn(0.0, 0.0, side * if frame % 2 != 0 { 0.35 } else { -0.15 });
            }

            let (k, p) = ((t / HOP).floor() as usize % 3, (t % HOP) / HOP);
            let (a, b) = (route[k], route[(k + 1) % 3]);
            let air = ((p - 0.45) / 0.35).clamp(0.0, 1.0);
            let flying = air > 0.0 && air < 1.0;
            let face = turn_to((b.x - a.x).atan2(b.z - a.z));
            let yaw = match p {
                0.2..0.38 => face * ease::in_out((p - 0.2) / 0.18),
                0.38..0.92 => face,
                0.92.. => face * (1.0 - ease::out((p - 0.92) / 0.08)),
                _ => 0.0,
            };
            let squash = if p > 0.32 && p < 0.45 {
                1.0 - 0.26 * ((p - 0.32) / 0.13 * PI / 2.0).sin() // crouch
            } else if flying {
                1.0 + 0.24 * (air * PI).sin() * if air < 0.5 { 1.0 } else { 0.5 } // stretch
            } else if (0.8..0.92).contains(&p) {
                1.0 - 0.28 * ((p - 0.8) / 0.12 * PI).sin() // land
            } else {
                1.0
            };
            s[frog].turn(if flying { (air - 0.5) * 0.6 } else { 0.0 }, yaw, 0.0).squash(squash).pos = a.lerp(b, ease::in_out(air)) + DVec3::Y * (air * PI).sin() * 0.7;

            // One ripple where it took off, one where it landed.
            let rings = [(a, p - 0.45), if p >= 0.8 { (b, p - 0.8) } else { (a, p + 0.2) }];
            for (q, (c, age)) in ripples.into_iter().zip(rings) {
                let r = 0.45 + age * 1.3;
                s[q].at(c.x, 0.11, c.z).stretch(r, 1.0, r).visible = (0.0..0.5).contains(&age);
            }
        })
}
