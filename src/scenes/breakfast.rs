//! Food read through simple pressed shapes: a spiral coil mat, glossy wet parts (yolk, coffee) against matte clay, tiny
//! repeated details, a plank table painted in vertex colours, and a living still where only the steam and the boil move.

use crate::prelude::*;

pub const FILM: Film = Film { name: "breakfast", about: "Fried egg on toast, strawberries, coffee with steam, jam and daisies", meta, build };

const SECONDS: f64 = 3.0;

fn meta() -> Meta {
    Meta {
        seconds: SECONDS,
        light: "morning",
        set: Set { backdrop: 0xf3d7b5, size: 5.0, back: Some(2.6), ..Set::default() },
        lens: Some(Lens { focus: 0.5, band: 0.2, blur: 3.0, ..Lens::default() }),
        still: 1.0,
        ..Meta::default()
    }
}

/// A rounded cone, a scatter of seed pits, a green leaf crown.
fn berry(s: &mut Scene, parent: Id) -> Id {
    let g = s.group(parent);
    let mut fruit = op::blend(0.12, [sd::ellipsoid(0.0, 0.15, 0.0, 0.13, 0.13, 0.13), sd::drop(0.0, -0.02, 0.0, 0.02, 0.1, 0.22)]);
    let seeds: Vec<[f64; 3]> = (0..26)
        .map(|i| {
            let (u, a) = ((i as f64 + 0.5) / 26.0, i as f64 * 2.399);
            let y = 0.02 + u * 0.24;
            let r = 0.135 * (((y + 0.02) / 0.2f64).min(1.0) * PI / 2.0).sin() * if y > 0.2 { ((y - 0.2) / 0.1).cos() } else { 1.0 };
            [a.cos() * r, y, a.sin() * r]
        })
        .collect();
    for p in &seeds {
        fruit = op::carve(0.01, fruit, sd::sphere(p[0], p[1], p[2], 0.016));
    }
    s.piece(g, fruit, [-0.18, -0.05, -0.18, 0.18, 0.32, 0.18], 0xdc3545, seed(20).lumps(0.5).dents(1).detail(150.0).floor(-0.02).clay(m().shine(0.6)));
    let (pip, gold) = (Arc::new(Geometry::sphere(0.011, 8, 6)), Arc::new(bead(0xf6d365)));
    for p in &seeds {
        let q = s.mesh(g, mesh(pip.clone(), gold.clone(), false, false));
        s[q].at(p[0] * 0.95, p[1], p[2] * 0.95);
    }
    let mut leaf = sd::ellipsoid(0.0, 0.28, 0.0, 0.02, 0.02, 0.02);
    for i in 0..5 {
        let (sn, c) = (i as f64 / 5.0 * TAU).sin_cos();
        leaf = op::blend(0.03, [leaf, sd::capsule([0.0, 0.29, 0.0], [c * 0.12, 0.25, sn * 0.12], 0.035, 0.012)]);
    }
    leaf = op::blend(0.02, [leaf, sd::capsule([0.0, 0.29, 0.0], [0.01, 0.36, 0.0], 0.016, 0.012)]);
    s.piece(g, op::squash(leaf, 0.6, 0.28), [-0.17, 0.2, -0.17, 0.17, 0.4, 0.17], 0x58a842, seed(21).lumps(0.3).dents(0).detail(150.0).aloft());
    g
}

fn build(s: &mut Scene) -> Live {
    // The table: wide planks running across the view, each a slightly different brown, with dark gaps between them and
    // grain streaked along their length. A sheet with colours, so it costs nothing to build.
    let planks = Geometry::sheet(16.0, 12.0, 160, 240).color_by(|x, _, z| {
        let u = z / 0.92 + 0.3;
        let n = u.floor();
        let edge = (u - n).min(1.0 - (u - n));
        let tone = 0.88 + 0.12 * (n * 12.9898).sin();
        let v = tone * (0.92 + 0.08 * noise3(x * 0.6, n * 5.1, z * 7.0, 3)) * (0.55 + 0.45 * (edge / 0.03).min(1.0));
        [v, v * 0.98, v * 0.95]
    });
    let wood = m().scale(2.2).detail(1.1).prints(0.4).shine(0.25).vertex_colors(true).color(0x9c6a44);
    let table = s.mesh(ROOT, mesh(planks, wood, false, true));
    s[table].at(0.0, 0.003, 0.0);
    let paper = s.backdrop;
    s[paper].pos.y -= 0.04; // the paper trembles a little under the table, and must not come through it

    // A placemat: one long flat snake wound in a spiral.
    let mat = op::scale(sd::spiral(0.0, 0.075, 0.0, 0.1, 1.95, 0.075, 0.0), 1.0, 0.7, 1.0);
    s.piece(ROOT, mat, [-2.1, -0.04, -2.1, 2.1, 0.15, 2.1], 0xd8a868, seed(1).lumps(0.6).dents(0).detail(72.0));

    // A shallow plate with a rolled blue rim.
    let plate = s.group(ROOT);
    s[plate].at(-0.35, 0.0, 0.15);
    let dish = op::carve(0.08, sd::cylinder(0.0, 0.1, 0.0, 1.15, 0.07, 0.06), sd::cylinder(0.0, 0.2, 0.0, 0.95, 0.06, 0.08));
    s.piece(plate, dish, [-1.25, -0.02, -1.25, 1.25, 0.22, 1.25], 0xf6f1e7, seed(2).lumps(0.6).dents(3).detail(60.0).clay(m().shine(0.7)));
    s.piece(plate, sd::torus(0.0, 0.17, 0.0, 1.1, 0.04), [-1.2, 0.1, -1.2, 1.2, 0.24, 1.2], 0x5b8fd6, seed(3).lumps(0.4).dents(0).detail(70.0).aloft());

    // Toast: a thick slab with a darker crust all round its edge and a pale crumb on top.
    let toast = s.group(plate);
    s[toast].at(-0.55, 0.12, 0.25).turn(0.0, 0.35, 0.0);
    let ears = [-0.22, 0.22].map(|x| sd::ellipsoid(x, 0.1, -0.44, 0.24, 0.07, 0.14));
    let bread = op::blend(0.1, [sd::cube(0.0, 0.1, 0.0, 0.42, 0.07, 0.46, 0.06)].into_iter().chain(ears));
    s.piece(toast, &bread, [-0.55, -0.02, -0.68, 0.55, 0.22, 0.58], 0xb7743c, seed(4).dents(2).detail(70.0));
    let crumb = op::intersect(op::inflate(bread, 0.012), sd::cube(0.0, 0.2, -0.04, 0.37, 0.05, 0.53, 0.04));
    s.piece(toast, crumb, [-0.5, 0.1, -0.65, 0.5, 0.25, 0.55], 0xf0cf8f, seed(5).lumps(1.4).dents(3).detail(70.0).aloft().clay(m().detail(1.6)));

    // The egg: a spread white with a raised glossy yolk.
    let egg = s.group(toast);
    s[egg].at(0.0, 0.21, 0.0).turn(0.0, -0.2, 0.0);
    let white = [(0.0, 0.0, 0.32), (0.16, 0.13, 0.22), (-0.14, -0.12, 0.2)].map(|(x, z, r)| sd::cylinder(x, 0.035, z, r, 0.03, 0.028));
    s.piece(egg, op::blend(0.04, white), [-0.6, -0.02, -0.5, 0.6, 0.1, 0.5], 0xfbf7ef, seed(6).lumps(0.5).dents(2).detail(80.0).aloft().clay(m().shine(0.8)));
    let wet = Material { sheen: 0.4, sheen_color: hex(0xffd27a), ..Material::plain(0xf5a623, 0.25, 1.0, 0.12) };
    let yolk = s.mesh(egg, mesh(Geometry::sphere_part(0.15, 40, 24, PI / 2.0), wet, true, false));
    s[yolk].at(0.02, 0.05, 0.02);

    // One strawberry, three times: turned differently they read as three. Each starts from how the first one lies.
    let first = berry(s, plate);
    let mut lie = [PI / 2.0 * 0.95, 0.0];
    for (i, (x, y, z, a)) in [(0.62, 0.18, -0.45, 0.3), (0.55, 0.18, -0.05, 2.2), (0.32, 0.18, -0.6, 4.1)].into_iter().enumerate() {
        let b = if i == 0 { first } else { s.copy(first, plate) };
        let rot = euler(lie[0], lie[1], a) * DQuat::from_rotation_y(a);
        s[b].at(x, y + 0.13, z).rot = rot;
        if i == 0 {
            let (tilt, turn, _) = rot.to_euler(glam::EulerRot::XYZ);
            lie = [tilt, turn];
        }
    }

    // A pat of butter melting on the corner of the toast.
    let pat = op::blend(0.04, [sd::cube(0.0, 0.04, 0.0, 0.11, 0.035, 0.09, 0.025), sd::ellipsoid(0.04, 0.01, 0.05, 0.14, 0.012, 0.12)]);
    let butter = s.piece(toast, pat, [-0.2, -0.02, -0.15, 0.25, 0.1, 0.25], 0xffe08a, seed(30).lumps(0.3).dents(0).detail(140.0).aloft().clay(m().shine(0.9)));
    s[butter].at(-0.22, 0.2, 0.28);

    // The mug: a fat cylinder hollowed out, a coil handle, dark glossy coffee with a cream swirl.
    let mug = s.group(ROOT);
    s[mug].at(1.35, 0.06, -0.35).turn(0.0, -2.3, 0.0);
    let bowl = op::carve(0.04, sd::cylinder(0.0, 0.38, 0.0, 0.42, 0.38, 0.1), sd::cylinder(0.0, 0.62, 0.0, 0.34, 0.38, 0.08));
    let handle = sd::coil(&[[0.38, 0.6, 0.0], [0.62, 0.58, 0.0], [0.66, 0.36, 0.0], [0.56, 0.18, 0.0], [0.38, 0.2, 0.0]], 0.065, 0.065);
    s.piece(mug, op::blend(0.08, [bowl, handle]), [-0.5, -0.03, -0.5, 0.78, 0.85, 0.5], 0xe2725b, seed(40).dents(3).detail(60.0));
    let coffee = s.mesh(mug, mesh(Geometry::disc(0.34, 48), Material::plain(0x4a2a17, 0.2, 1.0, 0.0), false, false));
    s[coffee].at(0.0, 0.66, 0.0);
    let swirl: Vec<[f64; 3]> = (0..=26)
        .map(|i| {
            let (a, r) = (i as f64 * 0.36, 0.02 * (1.0 + i as f64 * 0.4));
            [a.cos() * r, 0.0, a.sin() * r]
        })
        .collect();
    let cream = s.piece(mug, sd::coil(&swirl, 0.024, 0.016), [-0.3, -0.04, -0.3, 0.3, 0.04, 0.3], 0xe9c9a0, seed(41).lumps(0.2).dents(0).detail(150.0).aloft().clay(m().shine(0.9)));
    s[cream].at(0.0, 0.665, 0.0).stretch(1.0, 0.4, 1.0);

    // A butter knife laid on the mat beside the plate, with a smear of butter on the blade.
    let knife = s.group(ROOT);
    s[knife].at(0.55, 0.1, 1.25).turn(0.0, 0.5, 0.0);
    let blade = op::intersect(sd::ellipsoid(0.27, 0.02, 0.0, 0.32, 0.022, 0.075), sd::cube(0.27, 0.02, 0.02, 0.34, 0.05, 0.075, 0.03));
    s.piece(knife, &blade, [-0.08, -0.03, -0.1, 0.62, 0.07, 0.1], 0xd3d6da, seed(50).lumps(0.3).dents(0).detail(160.0).aloft().clay(m().shine(0.85).prints(0.3)));
    let smear = op::skin(blade, sd::ellipsoid(0.38, 0.05, 0.0, 0.12, 0.06, 0.07), 0.012, 0.015);
    s.piece(knife, smear, [0.22, 0.0, -0.09, 0.54, 0.08, 0.09], 0xffe08a, seed(51).lumps(0.2).dents(0).detail(200.0).aloft().clay(m().shine(0.9)));
    s.piece(knife, sd::capsule([-0.48, 0.04, 0.0], [-0.02, 0.035, 0.0], 0.045, 0.038), [-0.56, -0.02, -0.07, 0.04, 0.1, 0.07], 0x5b8fd6, seed(52).lumps(0.4).dents(1).detail(140.0).aloft());

    // Behind the mat, out of focus: a jar of jam with a cloth-topped lid, and a little vase of daisies.
    let jar = s.group(ROOT);
    s[jar].at(0.45, 0.0, -1.85).turn(0.0, 0.4, 0.0);
    let glass = sd::cylinder(0.0, 0.22, 0.0, 0.25, 0.21, 0.06);
    s.piece(jar, &glass, [-0.3, -0.02, -0.3, 0.3, 0.46, 0.3], 0xb5303b, seed(54).lumps(0.6).dents(1).detail(80.0).clay(m().shine(0.6)));
    let label = op::skin(glass, sd::cube(0.0, 0.2, 0.0, 0.4, 0.09, 0.4, 0.01), 0.02, 0.015);
    s.piece(jar, label, [-0.3, 0.08, -0.3, 0.3, 0.32, 0.3], 0xf6efe0, seed(55).lumps(0.3).dents(0).detail(90.0).aloft());
    let cloth = op::blend(0.05, [sd::cylinder(0.0, 0.47, 0.0, 0.27, 0.035, 0.03), sd::cylinder(0.0, 0.43, 0.0, 0.33, 0.012, 0.012)]);
    s.piece(jar, cloth, [-0.38, 0.38, -0.38, 0.38, 0.54, 0.38], 0xe8a2a8, seed(56).lumps(0.8).dents(1).detail(90.0).aloft());
    let tie: Vec<[f64; 3]> = (0..=40)
        .map(|i| {
            let (sn, c) = (i as f64 / 40.0 * TAU).sin_cos();
            [c * 0.265, 0.425, sn * 0.265]
        })
        .collect();
    s.piece(jar, sd::coil(&tie, 0.018, 0.018), [-0.31, 0.39, -0.31, 0.31, 0.46, 0.31], 0xf6efe0, seed(57).lumps(0.2).dents(0).detail(100.0).aloft());

    let vase = s.group(ROOT);
    s[vase].at(-1.6, 0.0, -1.7);
    let pot = op::blend(0.08, [sd::ellipsoid(0.0, 0.2, 0.0, 0.19, 0.2, 0.19), sd::cylinder(0.0, 0.42, 0.0, 0.085, 0.1, 0.03)]);
    let pot = op::carve(0.03, pot, sd::cylinder(0.0, 0.5, 0.0, 0.055, 0.1, 0.02));
    s.piece(vase, pot, [-0.24, -0.02, -0.24, 0.24, 0.56, 0.24], 0x9cc3df, seed(58).lumps(0.6).dents(2).detail(90.0).clay(m().shine(0.5)));
    let ring = op::union((0..8).map(|j| op::rotate_y(sd::ellipsoid(0.075, 0.0, 0.0, 0.06, 0.016, 0.028), j as f64 / 8.0 * TAU)));
    let petals = piece(ring, [-0.16, -0.03, -0.16, 0.16, 0.03, 0.16], 0xfbf7ef, seed(59).lumps(0.2).dents(0).detail(120.0).aloft());
    let heart = piece(sd::ellipsoid(0.0, 0.0, 0.0, 0.042, 0.026, 0.042), [-0.06, -0.04, -0.06, 0.06, 0.04, 0.06], 0xf2c13a, seed(60).dents(0).detail(130.0).aloft());
    for (k, (h, lx, lz, tilt)) in [(0.26, -0.08, 0.15, 0.3), (0.4, 0.1, -0.05, -0.25), (0.32, -0.02, -0.12, 0.1)].into_iter().enumerate() {
        let stem = sd::coil(&[[0.0, 0.45, 0.0], [lx * 0.4, 0.5 + h * 0.5, lz * 0.4], [lx, 0.5 + h, lz]], 0.018, 0.018);
        s.piece(vase, stem, [-0.2, 0.4, -0.2, 0.2, 0.6 + h, 0.2], 0x5a9a42, seed(61 + k as i32).lumps(0.2).dents(0).detail(60.0).aloft());
        let f = s.group(vase);
        s[f].at(lx, 0.51 + h, lz).turn(0.6 + tilt, k as f64 * 1.3, tilt);
        s.mesh(f, petals.clone());
        let c = s.mesh(f, heart.clone());
        s[c].at(0.0, 0.018, 0.0);
    }

    // Steam: puffs of white clay that rise, drift and shrink, the way animators fake it with cotton or putty.
    let haze = Arc::new(m().shine(0.2).detail(1.5).boil(0.006).vertex_colors(true).color(0xfbf8f2).see_through(0.85));
    let steam = s.group(ROOT);
    s[steam].at(1.35, 0.7, -0.35);
    let puffs: Vec<Id> = (0..12)
        .map(|k| {
            let puff = piece(sd::sphere(0.0, 0.0, 0.0, 0.1), [-0.15, -0.15, -0.15, 0.15, 0.15, 0.15], &haze, seed(60 + k).lumps(2.5).dents(1).detail(160.0).aloft());
            s.mesh(steam, Mesh { casts: false, ..puff })
        })
        .collect();

    Live::default()
        .resize(|s, a| {
            let width = if a >= 1.0 { 5.9 } else { 4.3 };
            s.camera.frame(a, Frame { target: [0.1, 0.1, -0.12], dir: [0.1, 4.3, 4.5], tall_dir: Some([0.1, 7.0, 3.0]), width, height: 3.3, ..Frame::default() });
        })
        // Everything that moves goes round a whole number of times per loop, so the last frame leads into the first.
        .update(move |s, t, _| {
            let lap = TAU / SECONDS;
            for (k, &p) in puffs.iter().enumerate() {
                let col = (k % 3) as f64;
                let life = (t / SECONDS + k as f64 / 12.0 + col * 0.11) % 1.0;
                let sway = (life * 5.0 + col * 2.0 + t * lap).sin() * 0.08 * life;
                let fade = if life > 0.85 { (1.0 - life) / 0.15 } else { 1.0 };
                s[p].at((col - 1.0) * 0.09 + sway, 0.05 + life * 0.7, (life * 4.0 + col).cos() * 0.04);
                s[p].size((0.6 + 0.9 * ((life * 1.3).min(1.0) * PI * 0.6).sin()) * (1.0 - life * 0.55) * fade).visible = life > 0.04;
            }
            let w = 0.02 * (t * lap * 10.0).sin();
            s[yolk].stretch(1.0 + w, 0.75 - w, 1.0 + w);
        })
}
