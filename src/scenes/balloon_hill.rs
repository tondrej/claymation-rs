//! A landscape built as a tabletop set: the hill is an island lifted off the floor on a lumpy underside of soil, stones
//! and roots, and the clouds hang in the air as a set builder would hang them. Chimney smoke and birds are replaced
//! frame by frame, and the balloon's stripes are one shape split into slices, so the seams show.

use crate::prelude::*;

pub const FILM: Film = Film { name: "balloon-hill", about: "A hot-air balloon bobs beside a floating clay island with a cottage and a tree", meta, build };

fn meta() -> Meta {
    Meta {
        light: "morning",
        set: Set { backdrop: 0x9fd3ea, back: Some(2.2), shadow_size: Some(3.4), ..Set::default() },
        lens: Some(Lens { focus: 0.5, band: 0.3, blur: 2.6, vignette: 0.22, ..Lens::default() }),
        still: 0.5,
        ..Meta::default()
    }
}

const HX: f64 = 2.2;
const HZ: f64 = 1.6;
const HY: f64 = 1.05;
const H0: f64 = -0.4;
/// Height of the grass over (x, z).
fn ground(x: f64, z: f64) -> f64 {
    H0 + HY * (1.0 - (x / HX).powi(2) - (z / HZ).powi(2)).max(0.0).sqrt()
}

fn flower(s: &mut Scene, parent: Id, color: u32, n: i32) -> Id {
    let g = s.group(parent);
    s.piece(g, sd::coil(&[[0.0, 0.0, 0.0], [0.01, 0.08, 0.0], [0.0, 0.14, 0.01]], 0.012, 0.012), [-0.04, -0.02, -0.04, 0.04, 0.17, 0.05], 0x4f8f3c, seed(n).lumps(0.0).dents(0).detail(220.0).aloft());
    let mut head = sd::sphere(0.0, 0.16, 0.0, 0.022);
    for i in 0..5 {
        let (sn, c) = (i as f64 / 5.0 * TAU).sin_cos();
        head = op::blend(0.015, [head, sd::ellipsoid(c * 0.035, 0.16, sn * 0.035, 0.028, 0.012, 0.028)]);
    }
    s.piece(g, head, [-0.08, 0.12, -0.08, 0.08, 0.2, 0.08], color, seed(n + 1).lumps(0.0).dents(0).detail(260.0).aloft());
    g
}

/// A puff of white clay `w` wide, its foot cut flat.
fn cloud(n: i32, w: f64, detail: f64) -> Mesh {
    let balls = [(0.0, 0.0, 0.0, 0.26), (-0.3 * w, -0.06, 0.02, 0.2), (0.3 * w, -0.05, -0.02, 0.21), (0.1 * w, 0.1 * w, 0.05, 0.2)];
    let f = op::intersect(op::blend(0.12, balls.map(|(x, y, z, r)| sd::sphere(x, y, z, r * w))), sd::cube(0.0, 0.25, 0.0, 2.0, 0.34 * w + 0.17, 2.0, 0.0));
    piece(f, [-0.6 * w, -0.2, -0.32 * w, 0.6 * w, 0.42 * w, 0.32 * w], 0xfbf7f2, seed(n).lumps(0.6).dents(1).detail(detail).aloft().clay(m().shine(0.2)))
}

fn build(s: &mut Scene) -> Live {
    const LIFT: f64 = 1.55;
    let island = s.group(ROOT);
    s[island].at(0.0, LIFT, 0.0);

    // The hill: a mound of grass clay with a band of soil pressed round its foot.
    let mound = op::intersect(sd::ellipsoid(0.0, H0, 0.0, HX, HY, HZ), sd::cube(0.0, 0.5, 0.0, 3.0, 0.5, 3.0, 0.0));
    s.piece(island, &mound, [-2.35, -0.05, -1.75, 2.35, 0.75, 1.75], 0x8cc66a, seed(1).lumps(1.2).dents(5).detail(40.0).clay(m().scale(3.0)));
    let band = op::skin(mound, sd::cube(0.0, 0.0, 0.0, 3.0, 0.13, 3.0, 0.0), 0.035, 0.03);
    s.piece(island, band, [-2.4, -0.05, -1.8, 2.4, 0.25, 1.8], 0x9a6b4a, seed(2).lumps(0.8).dents(0).detail(48.0).aloft());

    // Underneath: a lumpy cone of soil tapering to a point, with stones pressed into it and roots poking out.
    let under = op::blend(
        0.3,
        [
            op::intersect(sd::ellipsoid(0.0, 0.02, 0.0, HX * 0.98, 0.62, HZ * 0.98), sd::cube(0.0, -0.6, 0.0, 3.0, 0.62, 3.0, 0.0)),
            sd::drop(0.2, -1.3, 0.1, 0.05, 0.45, 0.85),
            sd::ellipsoid(-0.7, -0.35, 0.15, 0.75, 0.45, 0.7),
            sd::ellipsoid(0.85, -0.3, -0.1, 0.65, 0.4, 0.6),
        ],
    );
    s.piece(island, under, [-2.35, -1.4, -1.75, 2.35, 0.3, 1.75], 0x845739, seed(12).lumps(2.2).dents(8).detail(32.0).aloft().clay(m().scale(3.0).detail(1.4)));
    let stone = [(0.0, 0xa39a8e, 13), (1.0, 0x8b847a, 14)].map(|(k, c, n)| {
        let f = sd::ellipsoid(0.0, 0.0, 0.0, 0.17 - k * 0.05, 0.11 - k * 0.03, 0.14 - k * 0.04);
        piece(f, [-0.2, -0.14, -0.17, 0.2, 0.14, 0.17], c, seed(n).lumps(1.4).dents(1).detail(70.0).aloft())
    });
    let stones = [
        (-1.25, -0.22, 1.12, 0),
        (0.55, -0.42, 1.02, 1),
        (1.55, -0.2, 0.85, 0),
        (-0.35, -0.62, 0.78, 1),
        (0.3, -0.95, 0.42, 0),
        (-1.7, -0.08, 0.62, 1),
        (1.05, -0.6, 0.55, 1),
        (-0.9, -0.5, 0.75, 0),
    ];
    for (i, (x, y, z, k)) in stones.into_iter().enumerate() {
        let q = s.mesh(island, stone[k].clone());
        s[q].at(x, y, z).turn(i as f64, i as f64 * 2.0, 0.0);
    }
    let root = sd::coil(&[[0.0, 0.0, 0.0], [0.05, -0.15, 0.03], [-0.03, -0.32, 0.06], [0.04, -0.46, 0.05], [0.0, -0.56, 0.08]], 0.028, 0.01);
    let root = piece(root, [-0.1, -0.62, -0.06, 0.12, 0.05, 0.14], 0x6e4a33, seed(15).lumps(0.0).dents(0).detail(140.0).aloft());
    for (i, (x, y, z, k)) in [(-0.95, -0.3, 0.92, 0.55), (1.1, -0.32, 0.75, 0.45), (0.2, -1.05, 0.25, 0.7)].into_iter().enumerate() {
        let q = s.mesh(island, root.clone());
        s[q].at(x, y, z).turn(0.0, i as f64 * 1.7, 0.4 * (i as f64 - 1.0)).size(k);
    }

    // A cottage near the top: cream walls, a gable roof (a box turned on its edge, cut flat below), a door, two lit
    // windows and a chimney.
    let house = s.group(island);
    let door_step = DVec3::new(0.45, ground(0.45, -0.1) - 0.04, -0.1);
    s[house].turn(0.0, -0.35, 0.0).pos = door_step;
    s.piece(house, sd::cube(0.0, 0.26, 0.0, 0.32, 0.26, 0.26, 0.04), [-0.4, -0.02, -0.33, 0.4, 0.56, 0.33], 0xf3e3c3, seed(3).dents(2).detail(90.0));
    let gable = op::shift(op::rotate_z(sd::cube(0.0, 0.0, 0.0, 0.3, 0.3, 0.33, 0.04), PI / 4.0), 0.0, 0.5, 0.0);
    let gable = op::intersect(gable, sd::cube(0.0, 0.8, 0.0, 0.6, 0.3, 0.5, 0.0));
    s.piece(house, gable, [-0.5, 0.45, -0.4, 0.5, 0.95, 0.4], 0xd9654b, seed(4).dents(1).detail(90.0).aloft());
    s.piece(house, sd::cube(0.16, 0.86, -0.08, 0.05, 0.12, 0.05, 0.015), [0.08, 0.7, -0.16, 0.24, 1.01, 0.0], 0xb85a44, seed(5).dents(0).detail(140.0).aloft());
    s.piece(house, sd::cube(0.0, 0.14, 0.265, 0.08, 0.14, 0.02, 0.02), [-0.11, -0.01, 0.22, 0.11, 0.31, 0.31], 0x7a4b2e, seed(6).dents(0).detail(160.0).aloft());
    for x in [-0.19, 0.19] {
        s.piece(house, sd::cube(x, 0.33, 0.262, 0.065, 0.065, 0.02, 0.02), [x - 0.09, 0.24, 0.22, x + 0.09, 0.42, 0.3], 0xffe39a, seed(7).dents(0).detail(160.0).aloft().clay(m().shine(0.8)));
    }
    let knob = s.mesh(house, mesh(Geometry::sphere(0.018, 12, 8), bead(0xffd27a), false, false));
    s[knob].at(0.05, 0.13, 0.29);

    // A round tree: a short trunk and a canopy of three blended balls.
    let tree = s.group(island);
    s[tree].at(-0.85, ground(-0.85, 0.15) - 0.04, 0.15);
    s.piece(tree, sd::capsule([0.0, 0.0, 0.0], [0.03, 0.5, 0.0], 0.08, 0.055), [-0.12, -0.05, -0.12, 0.15, 0.6, 0.12], 0x8a5a3c, seed(9).dents(0).detail(90.0));
    let crown = op::blend(0.12, [sd::sphere(0.0, 0.78, 0.0, 0.3), sd::sphere(-0.2, 0.62, 0.05, 0.22), sd::sphere(0.2, 0.64, -0.04, 0.23)]);
    s.piece(tree, crown, [-0.48, 0.35, -0.36, 0.48, 1.12, 0.36], 0x5aa848, seed(10).dents(3).detail(70.0).aloft());

    // A winding path from the door down the front of the hill: a flattened pale coil on the surface. The squash is
    // about y = 0, so the points are lifted by 1 / 0.45 first to land on the surface.
    let path: Vec<[f64; 3]> = (0..=14)
        .map(|i| {
            let u = i as f64 / 14.0;
            let (x, z) = (0.5 + (u * 3.2).sin() * 0.35 - u * 0.3, 0.22 + u * 1.2);
            [x, (ground(x, z) + 0.01) / 0.45, z]
        })
        .collect();
    s.piece(island, op::scale(sd::coil(&path, 0.09, 0.09), 1.0, 0.45, 1.0), [-0.2, -0.05, 0.1, 1.2, 0.8, 1.7], 0xead6ad, seed(11).lumps(0.4).dents(0).detail(60.0).aloft());

    // Flowers: three sculpted once, then set round the hill, though not inside the house or the tree.
    let shelf = s.group(ROOT);
    let kinds = [(0xf7a8c4, 20), (0xffe066, 22), (0xffffff, 24)].map(|(c, n)| flower(s, shelf, c, n));
    for i in 0..16 {
        let (a, r) = (i as f64 * 2.4 + 0.3, 0.42 + (i % 4) as f64 * 0.1);
        let (x, z) = (a.cos() * HX * r, a.sin() * HZ * r + 0.1);
        if (x - 0.45).hypot(z + 0.1) < 0.45 || (x + 0.85).hypot(z - 0.15) < 0.35 {
            continue;
        }
        let f = s.copy(kinds[i % 3], island);
        s[f].at(x, ground(x, z) - 0.02, z).turn(0.0, a, 0.0).size(0.9 + (i % 3) as f64 * 0.15);
    }
    s[shelf].visible = false;

    // The balloon: one teardrop split into eight alternating slices, a wicker basket hung on four ropes.
    let balloon = s.group(ROOT);
    let envelope = op::blend(0.25, [sd::sphere(0.0, 0.0, 0.0, 0.55), sd::drop(0.0, -0.78, 0.0, 0.12, 0.3, 0.6)]);
    let half = |z: f64| sd::cube(0.0, 0.0, z, 4.0, 4.0, 2.0, 0.0);
    let wedge = op::inflate(op::intersect(half(2.0), op::rotate_y(half(-2.0), -PI / 4.0)), -0.006);
    for (from, color, n) in [(PI / 4.0, 0xe5533d, 30), (0.0, 0xf6e7c8, 31)] {
        let slices = op::union((0..4).map(|k| op::rotate_y(&wedge, from + k as f64 * PI / 2.0)));
        s.piece(balloon, op::intersect(&envelope, slices), [-0.62, -0.85, -0.62, 0.62, 0.62, 0.62], color, seed(n).lumps(0.5).dents(2).detail(80.0).aloft());
    }
    let brown = 0x8a5a3c;
    s.piece(balloon, sd::torus(0.0, -0.79, 0.0, 0.13, 0.03), [-0.2, -0.85, -0.2, 0.2, -0.73, 0.2], brown, seed(32).lumps(0.0).dents(0).detail(160.0).aloft());
    let basket = op::carve(0.02, sd::cube(0.0, -1.2, 0.0, 0.13, 0.1, 0.13, 0.035), sd::cube(0.0, -1.08, 0.0, 0.1, 0.06, 0.1, 0.02));
    s.piece(balloon, basket, [-0.18, -1.33, -0.18, 0.18, -1.06, 0.18], 0xb98552, seed(33).dents(0).detail(150.0).aloft().clay(m().detail(1.8).scale(9.0)));
    let rim = sd::coil(&[[-0.14, -1.1, -0.14], [0.14, -1.1, -0.14], [0.14, -1.1, 0.14], [-0.14, -1.1, 0.14], [-0.14, -1.1, -0.14]], 0.022, 0.022);
    s.piece(balloon, rim, [-0.19, -1.15, -0.19, 0.19, -1.05, 0.19], brown, seed(34).lumps(0.0).dents(0).detail(150.0).aloft());
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let rope = sd::capsule([x * 0.12, -1.1, z * 0.12], [x * 0.09, -0.8, z * 0.09], 0.009, 0.009);
        s.piece(balloon, rope, [-0.16, -1.13, -0.16, 0.16, -0.77, 0.16], 0x6b4e3d, seed(35).lumps(0.0).dents(0).detail(220.0).aloft());
    }

    // Clouds hang in the air at different depths. The last two are right in front of the lens, low down: they blur into
    // soft white and need no fine sculpt. The balloon's shadow would cut the second in half, so it takes none.
    let hung = [
        (-2.45, 3.15, -1.1, 1.1, 0.0),
        (3.0, 2.25, -1.3, 0.85, 2.0),
        (-1.05, 3.5, -1.8, 0.7, 4.0),
        (-2.0, 0.85, -1.2, 0.8, 1.0),
        (2.1, 0.55, -0.9, 0.65, 3.0),
        (-2.6, 0.95, 1.9, 1.8, 5.0),
        (2.85, 1.15, 1.7, 1.6, 6.0),
    ];
    let clouds: Vec<(Id, f64, f64)> = hung
        .into_iter()
        .enumerate()
        .map(|(i, (x, y, z, w, phase))| {
            let c = s.mesh(ROOT, Mesh { casts: false, receives: i != 1, ..cloud(40 + i as i32, w, if i > 4 { 28.0 } else { 60.0 }) });
            s[c].at(x, y, z);
            (c, x, phase)
        })
        .collect();

    // Chimney smoke: puffs that swell and rise, three in flight at once.
    let chimney = turned_y(DVec3::new(0.16, 1.03, -0.08), -0.35) + door_step;
    let puff = op::blend(0.03, [sd::sphere(0.0, 0.0, 0.0, 0.07), sd::sphere(0.06, 0.02, 0.01, 0.05), sd::sphere(-0.05, 0.03, -0.01, 0.05), sd::sphere(0.01, 0.06, 0.02, 0.045)]);
    let puff = piece(puff, [-0.12, -0.08, -0.08, 0.12, 0.12, 0.08], 0xf1ede6, seed(50).lumps(0.3).dents(0).detail(160.0).aloft().clay(m().shine(0.2)));
    let puffs = [0; 3].map(|_| s.mesh(island, puff.clone()));

    // Two little birds crossing the sky: a body and two wings that flap on alternate frames.
    let slate = Arc::new(m().detail(0.4).shine(0.3).color(0x3d3a45));
    let trunk = Arc::new(Geometry::sphere(1.0, 16, 10).scale(0.035, 0.03, 0.06));
    let wing = Arc::new(Geometry::sphere(1.0, 16, 8).scale(0.1, 0.012, 0.04).translate(0.09, 0.0, 0.0));
    let birds = [0; 2].map(|_| {
        let g = s.group(ROOT);
        s[g].size(2.2);
        s.mesh(g, mesh(trunk.clone(), slate.clone(), false, false));
        let wings = [-1.0, 1.0].map(|side| {
            let w = s.mesh(g, mesh(wing.clone(), slate.clone(), false, false));
            s[w].stretch(side, 1.0, 1.0);
            w
        });
        (g, wings)
    });

    let bleeds: Vec<Id> = clouds[5..].iter().map(|c| c.0).chain(birds.iter().map(|b| b.0)).collect();
    Live::default()
        .bleeds(bleeds)
        .resize(|s, a| {
            let width = if a >= 1.0 { 6.0 } else { 4.9 };
            s.camera.frame(a, Frame { target: [0.15, 2.05, 0.0], dir: [0.0, 0.22, 1.0], tall_dir: Some([0.0, 0.2, 1.0]), width, height: 4.1, ..Frame::default() });
        })
        // The balloon rises and sinks a hand's width and leans with it, clouds sway back and forth.
        .update(move |s, t, frame| {
            let a = t / 4.0 * TAU;
            for (i, &q) in puffs.iter().enumerate() {
                let i = i as f64;
                let p = (t / 4.0 * 3.0 + i / 3.0) % 1.0; // each takes 4/3 s from the chimney to gone
                s[q].at(chimney.x + 0.16 * p + 0.03 * (p * 9.0 + i).sin(), chimney.y + 0.04 + p * 0.38, chimney.z - 0.05 * p).turn(i + p, p * 2.0, 0.0);
                s[q].size((0.55 + p * 1.1) * if p > 0.8 { 1.0 - (p - 0.8) * 3.0 } else { 1.0 }).visible = p < 0.95;
            }
            for (i, (g, wings)) in birds.iter().enumerate() {
                let (k, p) = (i as f64, (t / 4.0 + i as f64 * 0.12) % 1.0);
                s[*g].at(-3.6 + p * 7.2, 2.95 + k * 0.22 + 0.06 * (p * 18.0).sin(), -0.4 - k * 0.35).turn(0.35, 1.0, 0.0);
                let flap = if (frame + i as i64) % 2 != 0 { 0.55 } else { -0.25 };
                s[wings[0]].turn(0.0, 0.0, flap);
                s[wings[1]].turn(0.0, 0.0, -flap);
            }
            s[balloon].at(1.8 + 0.05 * (a + 0.6).sin(), 1.6 + LIFT + 0.09 * a.sin(), 0.05).turn(0.03 * (a + 1.2).sin(), 0.2 + 0.1 * (a + 2.0).sin(), 0.05 * (a + 0.9).sin());
            for &(c, x, phase) in &clouds {
                s[c].pos.x = x + 0.08 * (a + phase).sin();
            }
        })
}
