//! A log as one turned cylinder with carved bark, moss and an end-grain face pressed on as skins, a spiral shell stood
//! upright, eye stalks that grow and shrink on twos. Around it a wood in three layers: leaf litter in front, the log in
//! focus, ferns and paler trunks behind, so the set reads as a place and not a prop on a table.

use crate::prelude::*;

pub const FILM: Film = Film { name: "snail-log", about: "A clay snail on a mossy log pokes out its eye stalks and looks around", meta, build };

fn meta() -> Meta {
    Meta {
        size: (1080, 1920),
        light: "morning",
        set: Set { backdrop: 0xd4e0c6, size: 8.0, back: Some(5.0), shadow_size: Some(2.8), ..Set::default() },
        lens: Some(Lens { focus: 0.6, band: 0.13, blur: 3.6, ..Lens::default() }),
        still: 1.5,
        ..Meta::default()
    }
}

fn mushroom(s: &mut Scene, parent: Id, h: f64, r: f64, n: i32, color: u32) -> Id {
    let g = s.group(parent);
    s.piece(g, sd::capsule([0.0; 3], [0.0, h, 0.0], 0.035, 0.028), [-0.06, -0.05, -0.06, 0.06, h + 0.05, 0.06], 0xf1e4cc, seed(n).dents(0).lumps(0.4).detail(140.0).aloft());
    let cap = op::carve(0.02, sd::ellipsoid(0.0, h, 0.0, r, r * 0.6, r), sd::ellipsoid(0.0, h - r * 0.45, 0.0, r * 1.1, r * 0.45, r * 1.1));
    s.piece(g, cap, [-r - 0.04, h - r * 0.5, -r - 0.04, r + 0.04, h + r * 0.7, r + 0.04], color, seed(n + 1).dents(1).lumps(0.6).detail(140.0).aloft());
    g
}

fn build(s: &mut Scene) -> Live {
    // Everything near sits in one group turned so the log runs away to the left and the snail faces us.
    let world = s.group(ROOT);
    s[world].turn(0.0, -0.38, 0.0);

    // The log: a cylinder laid along x, eleven grooves carved along it as one so the bark stays one sculpted shape, cut
    // flat where it rests on the floor.
    const R: f64 = 0.42;
    const HALF: f64 = 1.25;
    const Y: f64 = 0.4;
    let trunk = op::shift(op::rotate_z(sd::cylinder(0.0, 0.0, 0.0, R, HALF, 0.09), PI / 2.0), 0.0, Y, 0.0);
    let grooves = (0..11).map(|i| {
        let a = i as f64 / 11.0 * TAU + 0.3;
        let pts: Vec<[f64; 3]> = (0..=8)
            .map(|k| {
                let w = a + 0.05 * (k as f64 * 1.7 + i as f64).sin();
                [-HALF + 0.12 + k as f64 * (2.0 * HALF - 0.24) / 8.0, Y + w.sin() * (R + 0.005), w.cos() * (R + 0.005)]
            })
            .collect();
        sd::coil(&pts, 0.022, 0.016)
    });
    let bark = op::carve(0.025, &trunk, op::union(grooves));
    let log = op::intersect(bark, sd::cube(0.0, 0.5, 0.0, 2.0, 0.5, 1.0, 0.01));
    s.piece(world, log, [-HALF - 0.1, -0.04, -R - 0.12, HALF + 0.1, Y + R + 0.1, R + 0.12], 0x8a5a3c, seed(11).lumps(1.2).dents(4).detail(64.0));

    // End grain: a pale disc pressed on, with a darker rolled spiral for the rings.
    let grain = op::skin(&trunk, sd::cube(HALF + 0.05, Y, 0.0, 0.12, R + 0.1, R + 0.1, 0.02), 0.025, 0.02);
    s.piece(world, grain, [HALF - 0.12, Y - R - 0.08, -R - 0.08, HALF + 0.12, Y + R + 0.08, R + 0.08], 0xe2c08c, seed(12).lumps(0.4).dents(0).detail(90.0).aloft());
    let rings = op::shift(op::rotate_z(sd::spiral(0.0, 0.0, 0.0, 0.04, 0.3, 0.016, 0.03), -PI / 2.0), HALF + 0.035, Y, 0.0);
    s.piece(world, rings, [HALF - 0.02, Y - 0.38, -0.38, HALF + 0.08, Y + 0.38, 0.38], 0xb7864f, seed(13).lumps(0.3).dents(0).detail(140.0).aloft());

    // Moss: a skin over the top of the log in three overlapping patches. Real moss is a mat of tiny cushions, so it is
    // pushed in and out by a fine noise and catches the light in little bumps.
    let patches = op::union([
        sd::ellipsoid(-0.55, Y + R, 0.05, 0.55, 0.22, 0.32),
        sd::ellipsoid(0.15, Y + R, -0.05, 0.45, 0.2, 0.3),
        sd::ellipsoid(0.75, Y + R - 0.05, 0.12, 0.3, 0.2, 0.26),
    ]);
    let moss = op::noise(op::noise(op::skin(&trunk, patches, 0.05, 0.04), 18.0, 0.014, 5), 41.0, 0.007, 6);
    let mat = m().detail(1.6).prints(0.1).shine(0.1);
    s.piece(world, moss, [-1.15, Y + 0.1, -R - 0.06, 1.1, Y + R + 0.12, R + 0.06], 0x5f8c38, seed(14).lumps(1.2).dents(3).detail(90.0).aloft().clay(mat));

    let a = mushroom(s, world, 0.2, 0.11, 20, 0xe08a4f);
    s[a].at(-0.55, 0.0, R + 0.16).turn(0.1, 0.0, 0.12);
    let b = mushroom(s, world, 0.13, 0.08, 22, 0xe08a4f);
    s[b].at(-0.32, 0.0, R + 0.3).turn(0.05, 0.0, -0.18);

    // The forest floor: leaf litter laid over the table, with greener mossy patches.
    let floor = Geometry::sheet(22.0, 12.0, 110, 60).translate(0.0, 0.0, 0.2).color_by(|x, _, z| {
        let g = ((noise3(x * 0.55, 0.0, z * 0.55, 7) - 0.36) * 3.2).clamp(0.0, 1.0); // 0 is soil, 1 moss
        let v = 0.92 + 0.08 * noise3(x * 2.3, 1.0, z * 2.3, 8);
        [(1.0 - 0.4 * g) * v, (1.0 + 0.04 * g) * v, (1.0 - 0.42 * g) * v]
    });
    let litter = m().scale(2.6).detail(1.4).prints(0.3).shine(0.12).vertex_colors(true).color(0x9a8862);
    let floor = s.mesh(ROOT, mesh(floor, litter, false, true));
    s[floor].at(0.0, 0.004, 0.0);

    // Behind the log, trunks: farther ones are paler and bluer, as distance does to colour. One lathe for all of them, a
    // slight taper and a root flare that spreads into the ground.
    let barks = [0x7e5d47, 0x93806f, 0xa59c90].map(|c| Arc::new(m().scale(1.6).detail(1.2).shine(0.08).wax(0.5).color(c)));
    let outline: Vec<[f64; 2]> = (0..24)
        .map(|i| {
            let y = (i as f64 / 23.0).powf(1.8) * 9.0;
            [1.0 - 0.012 * y + 0.75 * (-y / 0.3).exp(), y]
        })
        .collect();
    let stem = Arc::new(Geometry::lathe(&outline, 40));
    for (x, z, r, k) in [(-2.9, -3.2, 0.42, 0), (2.6, -3.6, 0.5, 0), (-0.6, -5.2, 0.38, 1), (4.6, -5.6, 0.45, 1), (-5.0, -5.4, 0.5, 1), (1.4, -7.0, 0.36, 2), (-3.4, -7.6, 0.4, 2)] {
        let t = s.mesh(ROOT, mesh(stem.clone(), barks[k].clone(), k == 0, true));
        s[t].at(x, 0.0, z).stretch(r, 1.0, r);
    }

    // A fern frond: a curved spine with leaflets that shrink toward the tip, sculpted once and fanned out in clumps.
    let spine = |u: f64| [0.95 * u, 0.62 * (u * 2.3).sin() * (1.0 - 0.25 * u), 0.0];
    let leaflets = (1..=11).flat_map(|k| {
        let u = 0.1 + k as f64 * 0.078;
        let ([x, y, _], len) = (spine(u), 0.17 * (1.0 - 0.72 * (u - 0.1) / 0.86));
        [-1.0, 1.0].map(|side| sd::ellipsoid(x + 0.02, y - 0.015, side * len * 0.75, 0.038, 0.016, len * 0.8))
    });
    let frond = op::union([sd::coil(&[0.0, 0.2, 0.4, 0.6, 0.8, 1.0].map(spine), 0.018, 0.008)].into_iter().chain(leaflets));
    let frond = piece(frond, [-0.06, -0.06, -0.3, 1.0, 0.7, 0.3], 0x689a58, seed(60).lumps(0.3).dents(0).detail(120.0).clay(m().wax(0.7)));
    for (x, z, size, turn, n) in [(-2.4, -2.7, 1.6, 0.2, 6), (2.5, -3.0, 1.8, 1.1, 6), (-4.2, -3.9, 2.0, 0.7, 6), (0.4, -4.2, 1.5, 2.0, 5)] {
        let g = s.group(ROOT);
        s[g].at(x, 0.0, z).turn(0.0, turn, 0.0).size(size);
        for k in 0..n {
            let (f, q) = (s.mesh(g, frond.clone()), k as f64);
            s[f].turn(0.0, q / n as f64 * TAU + 0.3 * (q * 3.0).sin(), 0.12 * (q * 5.1).sin()).size(0.85 + 0.25 * ((k * 7) % 3) as f64 / 2.0);
        }
    }

    // Fallen leaves in three autumn colours, and a thinner scatter further back that carries on into the blur.
    let leaf = op::carve(0.01, sd::ellipsoid(0.0, 0.02, 0.0, 0.26, 0.025, 0.13), sd::capsule([-0.22, 0.045, 0.0], [0.22, 0.045, 0.0], 0.008, 0.008));
    let leaves = [(0xe0863c, 34), (0xc9563a, 35), (0xe2b54a, 36)].map(|(c, n)| piece(&leaf, [-0.3, -0.02, -0.16, 0.3, 0.07, 0.16], c, seed(n).lumps(0.4).dents(1).detail(150.0)));
    let fallen = [
        (-1.0, 0.85, 0.5, 0),
        (0.55, 1.25, 2.1, 1),
        (-1.75, 1.3, 1.2, 2),
        (1.75, 0.95, -0.4, 0),
        (-0.35, 1.75, 0.9, 2),
        (1.05, 1.9, 2.6, 1),
        (-2.3, 0.2, 2.2, 1),
        (2.4, -0.2, 0.7, 2),
        (-0.9, -0.9, 1.9, 0),
        (0.7, -1.0, 0.3, 1),
        (2.0, 2.4, 1.4, 0),
        (-1.6, 2.5, 0.2, 1),
    ];
    for (k, (x, z, r, c)) in fallen.into_iter().enumerate() {
        let (l, q) = (s.mesh(world, leaves[c].clone()), k as f64);
        s[l].at(x, 0.0, z).turn(0.06 * (q * 2.7).sin(), r, 0.05 * (q * 1.9).cos()).size(0.8 + 0.12 * (k % 4) as f64);
    }
    let random = |k: usize| {
        let v = (k as f64 * 12.9898).sin() * 43758.5453;
        v - v.floor()
    };
    for k in 0..22 {
        let (x, z) = (-4.6 + 9.2 * random(k + 1), -1.5 - 3.6 * random(k + 51));
        let c = if k % 3 == 2 && x > -0.3 && x < 1.9 { 1 } else { k % 3 }; // no bright yellow right behind the snail's pale head
        let l = s.mesh(ROOT, leaves[c].clone());
        s[l].at(x, 0.0, z).turn(0.0, k as f64 * 2.39, 0.0).size(0.9 + 0.3 * ((k as f64 * 0.7) % 1.0));
    }

    // Clover: three heart-shaped leaflets on a stem; one patch of five stems, copied.
    let clover = [(0.0, 0.0, 0.11), (0.07, 0.05, 0.08), (-0.06, 0.06, 0.09), (0.04, -0.07, 0.07), (-0.08, -0.04, 0.1)].into_iter().flat_map(|(cx, cz, h): (f64, f64, f64)| {
        let lobes = (0..3).flat_map(move |j| {
            let (dz, dx) = (j as f64 * 2.094 + cx * 9.0).sin_cos();
            [0.014, -0.014].map(|o| sd::ellipsoid(cx + dx * 0.03 - dz * o, h + 0.006, cz + dz * 0.03 + dx * o, 0.022, 0.007, 0.022))
        });
        [sd::capsule([cx, 0.0, cz], [cx, h, cz], 0.008, 0.008)].into_iter().chain(lobes)
    });
    let clover = piece(op::union(clover), [-0.15, -0.02, -0.14, 0.14, 0.14, 0.13], 0x6fae4c, seed(50).lumps(0.2).dents(0).detail(220.0));
    for (k, (x, z, size)) in [(-1.3, 0.7, 1.3), (1.35, 1.25, 1.1), (0.2, 1.45, 1.4), (-2.0, 0.9, 1.2), (2.1, 0.45, 1.3)].into_iter().enumerate() {
        let c = s.mesh(world, clover.clone());
        s[c].at(x, 0.0, z).turn(0.0, k as f64 * 1.7, 0.0).size(size);
    }

    // Grass tufts and pebbles.
    let blades = (0..5).map(|k| sd::drop(k as f64 * 0.055 - 0.11, 0.0, (k as f64 * 2.1).sin() * 0.04, 0.045, 0.014, 0.12 + (k % 2) as f64 * 0.06));
    let tuft = piece(op::union(blades), [-0.17, -0.02, -0.09, 0.17, 0.25, 0.09], 0x8cc05a, seed(30).lumps(0.4).dents(0).detail(110.0));
    for (k, (x, z, r)) in [(-1.55, 0.35, 0.2), (1.6, -0.1, -0.6), (-0.3, 0.75, 2.2), (0.95, 0.65, 0.9), (-2.6, -0.6, 1.1), (2.7, 1.3, 2.6)].into_iter().enumerate() {
        let t = s.mesh(world, tuft.clone());
        s[t].at(x, 0.0, z).turn(0.0, r, 0.0).size(0.9 + 0.2 * (k % 2) as f64);
    }
    for (r, c, n, x, z) in [(0.13, 0xa59886, 32, 1.15, 0.75), (0.09, 0xc4b8a5, 33, 1.38, 0.62)] {
        let p = s.piece(world, sd::ellipsoid(0.0, 0.06, 0.0, r, 0.07, r * 0.75), [-r - 0.05, -0.02, -r, r + 0.05, 0.16, r], c, seed(n).dents(0).detail(100.0));
        s[p].at(x, 0.0, z);
    }

    // A toadstool by the right end of the log, white spots pressed on its red cap, and small pale mushrooms beside it.
    const TH: f64 = 0.26;
    const TR: f64 = 0.15;
    let toad = s.group(world);
    s[toad].at(1.62, 0.0, -0.12).turn(0.0, 0.4, -0.08);
    s.piece(toad, sd::capsule([0.0; 3], [0.0, TH, 0.0], 0.045, 0.034), [-0.07, -0.05, -0.07, 0.07, TH + 0.05, 0.07], 0xf3e8d4, seed(70).dents(0).lumps(0.4).detail(150.0).aloft());
    let cap = op::carve(0.02, sd::ellipsoid(0.0, TH, 0.0, TR, TR * 0.62, TR), sd::ellipsoid(0.0, TH - TR * 0.45, 0.0, TR * 1.1, TR * 0.45, TR * 1.1));
    s.piece(toad, cap, [-TR - 0.04, TH - TR * 0.5, -TR - 0.04, TR + 0.04, TH + TR * 0.72, TR + 0.04], 0xd2463a, seed(71).dents(1).lumps(0.6).detail(130.0).aloft());
    let spots: [(f64, f64); 10] = [(0.0, 0.2), (1.1, 0.75), (2.3, 0.85), (3.4, 0.7), (4.5, 0.8), (5.5, 0.62), (0.5, 0.95), (2.9, 1.05), (4.0, 1.1), (5.9, 1.0)];
    let spots = spots.map(|(th, ph)| sd::ellipsoid(TR * ph.sin() * th.cos(), TH + TR * 0.62 * ph.cos(), TR * ph.sin() * th.sin(), 0.022, 0.012, 0.022));
    s.piece(toad, op::union(spots), [-TR - 0.04, TH - 0.02, -TR - 0.04, TR + 0.04, TH + TR * 0.72, TR + 0.04], 0xf6f0e2, seed(72).dents(0).lumps(0.3).detail(180.0).aloft());
    let mut pale = None;
    for (x, z, size, lean) in [(1.82, 0.12, 0.9, 0.15), (1.74, 0.28, 0.7, -0.2), (1.98, 0.02, 0.6, 0.25)] {
        let p = match pale {
            Some(p) => s.copy(p, world),
            None => mushroom(s, world, 0.11, 0.06, 74, 0xd9b98c),
        };
        pale = Some(p);
        s[p].at(x, 0.0, z).turn(0.0, 0.0, lean).size(size);
    }

    // The snail. Its origin is on the log's top line, under the middle of its foot.
    let snail = s.group(world);
    s[snail].at(0.15, Y + R + 0.03, 0.02);
    let skin = 0xe2cf9f;
    let foot = op::blend(0.06, [sd::capsule([-0.34, 0.05, 0.0], [0.24, 0.07, 0.0], 0.07, 0.09), sd::ellipsoid(0.3, 0.13, 0.0, 0.11, 0.11, 0.1)]);
    let foot = op::carve(0.015, foot, sd::capsule([0.395, 0.1, -0.035], [0.395, 0.1, 0.035], 0.012, 0.012));
    let foot = op::intersect(foot, sd::cube(0.0, 0.25, 0.0, 0.6, 0.25, 0.3, 0.01));
    let body = s.piece(snail, foot, [-0.45, -0.02, -0.16, 0.45, 0.28, 0.16], skin, seed(40).lumps(0.6).dents(1).detail(130.0));
    // The shell: a rolled spiral of clay stood upright on the snail's back.
    let shell = op::scale(op::rotate_x(sd::spiral(0.0, 0.0, 0.0, 0.03, 0.25, 0.058, 0.0), PI / 2.0), 1.0, 1.0, 1.35);
    let shell = s.piece(snail, shell, [-0.34, -0.34, -0.14, 0.34, 0.34, 0.14], 0xc8693a, seed(41).lumps(0.6).dents(2).detail(120.0).aloft());
    s[shell].at(-0.1, 0.32, 0.0).turn(0.0, 0.0, 0.12);
    // Eye stalks: a coil standing on the head with an eye on its tip.
    const STALK: f64 = 0.24;
    let stalk = piece(sd::capsule([0.0; 3], [0.0, STALK, 0.0], 0.028, 0.022), [-0.05, -0.04, -0.05, 0.05, STALK + 0.04, 0.05], skin, seed(42).dents(0).lumps(0.3).detail(180.0).aloft());
    let head = s.group(snail);
    let stalks = [-1.0, 1.0].map(|side| {
        let pivot = s.group(head);
        s[pivot].at(0.02, 0.0, side * 0.06);
        let stem = s.mesh(pivot, stalk.clone());
        let eye = s.eye(pivot, 0.062);
        s[eye].turn(0.0, PI / 2.0 - side * 0.15, 0.0);
        (side, pivot, stem, eye)
    });

    // Out with an overshoot, look left, look right, blink, tuck back in. Closed at 4 s.
    let ramp = |t: f64, a: f64, b: f64, f: fn(f64) -> f64| f(((t - a) / (b - a)).clamp(0.0, 1.0));
    Live::default()
        .resize(|s, a| {
            let wide = a >= 1.0;
            let target = if wide { [0.25, 0.7, 0.1] } else { [0.2, 0.78, 0.1] };
            let view = Frame { target, dir: [0.1, 0.5, 1.0], tall_dir: Some([0.05, 0.62, 1.0]), width: if wide { 3.9 } else { 1.75 }, height: 2.0, tall_fov: 32.0, ..Frame::default() };
            s.camera.frame(a, view);
        })
        .update(move |s, t, _| {
            let io = ease::in_out;
            let out = ramp(t, 0.15, 0.75, ease::back) * (1.0 - ramp(t, 3.1, 3.75, io));
            let look = 0.55 * (ramp(t, 1.0, 1.35, io) - 2.0 * ramp(t, 1.75, 2.15, io) + ramp(t, 2.6, 2.95, io));
            let blink = if (2.35..2.5).contains(&t) { 0.15 } else { 1.0 };
            let len = 0.2 + 0.8 * out;
            for (side, pivot, stem, eye) in stalks {
                s[stem].stretch(1.0, len, 1.0);
                s[eye].at(0.0, STALK * len + 0.03, 0.0).stretch(1.0, blink, 1.0);
                s[pivot].turn(-side * 0.38, 0.0, -0.25 - 0.25 * (1.0 - out));
            }
            // The body stretches forward as the stalks come out, and breathes a little.
            let breath = 0.015 * (t * PI).sin();
            s[body].stretch(1.0 + 0.08 * out, 1.0 - 0.04 * out + breath, 1.0 - 0.03 * out);
            s[head].at(0.31 + 0.03 * out, 0.18, 0.0).turn(0.0, look, 0.0);
            s[shell].pos.y = 0.32 + breath * 0.6 + 0.02 * out;
        })
}
