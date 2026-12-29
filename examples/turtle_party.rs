//! "A clay turtle in a party hat waves hello beside its birthday cake, in a sunny garden."
use claymation::prelude::*;

const FILM: Film = Film { name: "turtle-party", about: "A turtle in a party hat waves beside its birthday cake", meta, build };

fn meta() -> Meta {
    Meta {
        seconds: 4.0,
        light: "morning",
        still: 1.0,
        set: Set { backdrop: 0xbfe0f2, size: 8.0, back: Some(6.0), shadow_size: Some(3.4), ..Set::default() },
        lens: Some(Lens { focus: 0.5, band: 0.32, blur: 2.6, ..Lens::default() }),
        ..Meta::default()
    }
}

/// The z of the front of an ellipsoid at (x, y): where a mouth or a line must lie to cut into it.
fn front(c: [f64; 3], r: [f64; 3], x: f64, y: f64) -> f64 {
    c[2] + r[2] * (1.0 - ((x - c[0]) / r[0]).powi(2) - ((y - c[1]) / r[1]).powi(2)).max(0.0).sqrt()
}

fn build(s: &mut Scene) -> Live {
    // The garden: a lawn, soft hills that pale with distance.
    let lawn = Geometry::sheet(30.0, 17.0, 80, 48).color_by(|x, _, z| {
        let v = 0.88 + 0.14 * noise3(x * 0.7, 0.0, z * 0.7, 3);
        [v, v, v * 0.96]
    });
    let lawn = s.mesh(ROOT, mesh(lawn, m().scale(2.2).detail(1.3).prints(0.3).shine(0.15).vertex_colors(true).color(0xa3c466), false, true));
    s[lawn].at(0.0, 0.012, 0.0); // clear of the paper, which trembles too
    let dome = Arc::new(Geometry::sphere_part(1.0, 48, 24, PI / 2.0));
    for (x, z, r, h, c) in [(-4.5, -6.6, 4.6, 1.5, 0xa9c6a6), (3.8, -7.0, 5.2, 1.8, 0xa9c6a6), (0.4, -5.4, 3.6, 0.8, 0xb7cf8a)] {
        let hill = s.mesh(ROOT, mesh(dome.clone(), m().scale(1.2).shine(0.1).wax(0.5).color(c), false, false));
        s[hill].at(x, 0.0, z).stretch(r, h, r * 0.5);
    }

    // The turtle. Origin at its feet, facing +z.
    let turtle = s.group(ROOT);
    s[turtle].at(-0.75, 0.0, 0.0).turn(0.0, 0.3, 0.0);
    let skin = 0x9cc46a;
    let shell = op::intersect(sd::ellipsoid(0.0, 0.62, -0.12, 0.66, 0.66, 0.52), sd::cube(0.0, 1.0, 0.0, 2.0, 0.93, 2.0, 0.02));
    let grooves = (0..6).map(|i| {
        let a = i as f64 / 6.0 * TAU;
        sd::capsule([a.cos() * 0.2, 0.62 + a.sin() * 0.2, -0.7], [a.cos() * 0.8, 0.62 + a.sin() * 0.8, -0.3], 0.03, 0.03)
    });
    s.piece(turtle, op::carve(0.03, shell, op::union(grooves)), [-0.75, 0.0, -0.75, 0.75, 1.36, 0.45], 0xb0713f, seed(1).dents(3).detail(60.0));
    let tummy = sd::ellipsoid(0.0, 0.6, 0.12, 0.5, 0.54, 0.4);
    let ribs = (0..3).map(|i| {
        let y = 0.4 + i as f64 * 0.21;
        let across: Vec<[f64; 3]> = (-5..=5).map(|k| k as f64 * 0.09).map(|x| [x, y, front([0.0, 0.6, 0.12], [0.5, 0.54, 0.4], x, y)]).collect();
        sd::coil(&across, 0.022, 0.022)
    });
    s.piece(turtle, op::carve(0.025, tummy, op::union(ribs)), [-0.6, 0.0, -0.35, 0.6, 1.2, 0.6], 0xefdca4, seed(2).lumps(0.6).detail(70.0));
    let legs = op::union([-0.3, 0.3].map(|x: f64| op::blend(0.06, [sd::capsule([x, 0.3, 0.1], [x * 1.1, 0.1, 0.2], 0.16, 0.15), sd::ellipsoid(x * 1.1, 0.08, 0.32, 0.18, 0.1, 0.24)])));
    s.piece(turtle, legs, [-0.6, 0.0, -0.15, 0.6, 0.52, 0.62], skin, seed(3).detail(60.0));

    // The head nods in its own group, with its origin at the neck.
    let head = s.group(turtle);
    s[head].at(0.0, 1.05, 0.12);
    let skull = op::blend(0.08, [sd::capsule([0.0, -0.1, 0.0], [0.0, 0.2, 0.05], 0.17, 0.17), sd::ellipsoid(0.0, 0.4, 0.1, 0.4, 0.34, 0.35)]);
    let smile: Vec<[f64; 3]> = (-4..=4)
        .map(|k| {
            let x = k as f64 * 0.045;
            let y = 0.215 + 3.2 * x * x;
            [x, y, front([0.0, 0.4, 0.1], [0.4, 0.34, 0.35], x, y)]
        })
        .collect();
    let smile = sd::coil(&smile, 0.024, 0.024);
    s.piece(head, op::carve(0.015, skull.clone(), smile), [-0.5, -0.35, -0.35, 0.5, 0.82, 0.55], skin, seed(4).lumps(0.6).detail(80.0).aloft());
    for side in [-1.0, 1.0] {
        let cheek = op::skin(skull.clone(), sd::ellipsoid(side * 0.27, 0.32, 0.34, 0.075, 0.055, 0.12), 0.03, 0.02);
        s.piece(head, cheek, [side * 0.27 - 0.14, 0.2, 0.15, side * 0.27 + 0.14, 0.44, 0.5], 0xf0938a, seed(5).lumps(0.2).dents(0).detail(130.0).aloft());
    }
    let eyes = [-1.0, 1.0].map(|side| {
        let e = s.eye(head, 0.105);
        s[e].at(side * 0.17, 0.5, 0.375).turn(0.0, side * 0.15, 0.0);
        e
    });
    // The hat: a cone in two colours, painted, with a pompom.
    let hat = s.group(head);
    s[hat].at(0.06, 0.69, 0.06).turn(0.0, 0.0, -0.14);
    let stripes = |_x: f64, y: f64, _z: f64, _n| lerp(hex(0xf2b84b), hex(0xe2604f), smoothstep((y * 17.0).sin(), -0.25, 0.25));
    s.piece(hat, sd::cone(0.0, 0.0, 0.0, 0.2, 0.03, 0.46), [-0.27, -0.05, -0.27, 0.27, 0.52, 0.27], 0xffffff, seed(7).lumps(0.4).dents(1).detail(90.0).aloft().paint(stripes));
    s.piece(hat, sd::sphere(0.0, 0.48, 0.0, 0.08), [-0.12, 0.36, -0.12, 0.12, 0.6, 0.12], 0xfbf4e6, seed(8).lumps(1.2).detail(120.0).aloft());

    // Arms: origins at the shoulders. The one on our right rests, the other waves.
    let arms = [-1.0, 1.0].map(|side| {
        let g = s.group(turtle);
        s[g].at(side * 0.42, 0.85, 0.14);
        let arm = op::blend(0.05, [sd::capsule([0.0; 3], [side * 0.36, 0.0, 0.05], 0.11, 0.1), sd::sphere(side * 0.44, 0.0, 0.06, 0.13)]);
        let (a, b) = (side * 0.62, side * -0.15);
        s.piece(g, arm, [a.min(b), -0.2, -0.17, a.max(b), 0.2, 0.25], skin, seed(9).lumps(0.7).detail(70.0).aloft());
        g
    });

    // The cake on its plate.
    let cake = s.group(ROOT);
    s[cake].at(1.0, 0.0, 0.25);
    s.piece(cake, sd::cylinder(0.0, 0.05, 0.0, 0.72, 0.045, 0.04), [-0.8, -0.02, -0.8, 0.8, 0.16, 0.8], 0xf6f1e7, seed(20).lumps(0.4).clay(m().shine(0.7)));
    let sponge = sd::cylinder(0.0, 0.37, 0.0, 0.52, 0.28, 0.07);
    let cream = sd::torus(0.0, 0.36, 0.0, 0.52, 0.035);
    s.piece(cake, sponge.clone(), [-0.62, 0.04, -0.62, 0.62, 0.72, 0.62], 0xd9a066, seed(21).dents(3).detail(56.0).floor(0.09));
    s.piece(cake, cream, [-0.62, 0.28, -0.62, 0.62, 0.44, 0.62], 0xfbf1e2, seed(22).lumps(1.2).detail(80.0).aloft());
    // Icing runs over the edge in drips of different lengths.
    let drips = (0..11).map(|i| {
        let (sn, c) = (i as f64 / 11.0 * TAU).sin_cos();
        sd::capsule([c * 0.52, 0.66, sn * 0.52], [c * 0.53, 0.5 - 0.07 * (i as f64 * 2.3).sin(), sn * 0.53], 0.075, 0.06)
    });
    let icing = op::skin(sponge, op::blend(0.05, drips.chain([sd::cylinder(0.0, 0.72, 0.0, 0.62, 0.1, 0.03)])), 0.045, 0.03);
    s.piece(cake, icing, [-0.64, 0.33, -0.64, 0.64, 0.75, 0.64], 0xf2a7b5, seed(23).lumps(0.5).detail(72.0).aloft().clay(m().shine(0.7)));
    let sprinkle = Arc::new(Geometry::sphere(1.0, 12, 8).scale(0.045, 0.016, 0.016));
    for i in 0..26 {
        let k = i as f64;
        let (a, r) = (k * 2.4, 0.44 * ((k + 0.5) / 26.0).sqrt());
        let q = s.mesh(cake, mesh(sprinkle.clone(), m().detail(0.3).color([0x6fa8dc, 0xf2c84b, 0xfbf4e6, 0x7fbf6a][i % 4]), true, true));
        s[q].at(a.cos() * r, 0.7, a.sin() * r).turn(0.0, k * 1.9, 0.0);
    }
    let candle = piece(sd::capsule([0.0; 3], [0.0, 0.26, 0.0], 0.035, 0.032), [-0.06, -0.05, -0.06, 0.06, 0.31, 0.06], 0x7db4d8, seed(24).lumps(0.4).dents(0).detail(140.0).aloft());
    let flame = Arc::new(sculpt(&sd::drop(0.0, 0.0, 0.0, 0.035, 0.008, 0.12), [-0.06, -0.04, -0.06, 0.06, 0.15, 0.06], Sculpt { detail: 160.0, ao: 0.0, ..Sculpt::default() }));
    let flames = [(-0.2, 0.08), (0.02, -0.18), (0.2, 0.1)].map(|(x, z)| {
        let c = s.mesh(cake, candle.clone());
        s[c].at(x, 0.68, z);
        let f = s.mesh(cake, mesh(flame.clone(), Material::flat(0xffc04d), false, false));
        s[f].at(x, 1.01, z);
        f
    });

    // Tufts and daisies: sculpted once, then set out, some large and close to the lens.
    let blades = (0..5).map(|k| sd::drop(k as f64 * 0.07 - 0.14, 0.0, (k as f64 * 2.1).sin() * 0.05, 0.05, 0.014, 0.18 + (k % 2) as f64 * 0.08));
    let tuft = piece(op::union(blades), [-0.22, -0.02, -0.12, 0.22, 0.33, 0.12], 0x79ad4c, seed(30).lumps(0.3).dents(0).detail(90.0));
    let daisy = s.group(ROOT);
    s.piece(daisy, sd::coil(&[[0.0; 3], [0.02, 0.14, 0.0], [0.0, 0.27, 0.0]], 0.022, 0.018), [-0.05, -0.02, -0.05, 0.07, 0.31, 0.05], 0x5a9a42, seed(31).lumps(0.2).dents(0).detail(100.0));
    let bloom = s.group(daisy);
    s[bloom].at(0.0, 0.28, 0.0).turn(0.6, 0.0, 0.0);
    let ring = op::union((0..7).map(|j| op::rotate_y(sd::ellipsoid(0.075, 0.0, 0.0, 0.055, 0.018, 0.03), j as f64 / 7.0 * TAU)));
    s.piece(bloom, ring, [-0.16, -0.04, -0.16, 0.16, 0.04, 0.16], 0xfbf6ee, seed(32).lumps(0.2).dents(0).detail(110.0).aloft());
    s.piece(bloom, sd::ellipsoid(0.0, 0.015, 0.0, 0.045, 0.03, 0.045), [-0.07, -0.03, -0.07, 0.07, 0.06, 0.07], 0xf2c13a, seed(33).dents(0).detail(130.0).aloft());
    s[daisy].at(-2.0, 0.0, -0.5);
    for (x, z, size, turn) in [(1.95, -0.7, 1.1, 1.0), (0.25, -1.1, 1.0, 2.2), (-1.6, -1.3, 1.2, 4.0), (2.5, 0.4, 1.0, 5.0), (2.6, -2.0, 1.3, 3.0)] {
        let d = s.copy(daisy, ROOT);
        s[d].at(x, 0.0, z).turn(0.0, turn * 0.1, 0.0).size(size);
    }
    for (k, (x, z, size)) in [(-1.75, 1.5, 2.2), (1.95, 1.5, 2.2), (1.6, 1.8, 1.7), (-1.95, -0.2, 1.1), (0.1, -0.7, 1.0), (2.2, -0.5, 1.2), (-0.9, -1.8, 1.3), (1.2, -1.7, 1.2), (-2.9, -1.2, 1.4)].into_iter().enumerate() {
        let q = s.mesh(ROOT, tuft.clone());
        s[q].at(x, 0.0, z).turn(0.0, k as f64 * 1.3, 0.0).size(size);
    }

    let ramp = |t: f64, a: f64, b: f64| ease::in_out(((t - a) / (b - a)).clamp(0.0, 1.0));
    Live::default()
        .resize(|s, aspect| {
            let view = Frame { target: [0.12, 1.1, 0.0], dir: [0.0, 0.3, 1.0], width: 4.2, height: 2.75, tall_width: Some(3.5), ..Frame::default() };
            s.camera.frame(aspect, view);
        })
        .update(move |s, t, frame| {
            // Arm up, three waves, down. The head leans into it, and the body crouches a little first.
            let up = ramp(t, 0.35, 0.7) - ramp(t, 2.9, 3.3);
            let wave = if up > 0.95 { ((t - 0.7) / 2.2 * 3.0 * TAU).sin() } else { 0.0 };
            s[arms[0]].turn(0.0, 0.0, 0.9 - 1.6 * up + 0.28 * wave);
            s[arms[1]].turn(0.0, 0.0, -0.95 - 0.05 * up);
            s[head].turn(0.03 * (t * PI).sin(), 0.0, 0.13 * up + 0.03 * wave);
            let dip = if (0.15..0.4).contains(&t) { 0.95 } else { 1.0 };
            s[turtle].squash(dip + 0.012 * (t * PI).sin());
            for e in eyes {
                s[e].stretch(1.0, if frame == 30 || frame == 31 { 0.12 } else { 1.0 }, 1.0);
            }
            for (i, &f) in flames.iter().enumerate() {
                s[f].squash(1.0 + 0.18 * hash3(frame, i as i64, 0, 5) - 0.05);
            }
        })
}

fn main() -> std::process::ExitCode {
    cli::main(&[FILM])
}
