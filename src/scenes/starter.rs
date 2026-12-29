//! Copy this file to begin a new scene. It has one of each kind of piece (a body with a patch pressed on, bead eyes, a
//! two-colour object, small dots, a coil) and one move, so the material, light and lens can be judged first.

use crate::prelude::*;

pub const FILM: Film = Film { name: "starter", about: "A round blue bird hopping beside a mushroom, a pebble and a snail shell", meta, build };

fn meta() -> Meta {
    Meta {
        seconds: 2.0,
        set: Set { backdrop: 0xe9cdb4, size: 5.0, ..Set::default() },
        // A wide sharp band: the bird's head stays in it at the top of the hop.
        lens: Some(Lens { focus: 0.52, band: 0.24, ..Lens::default() }),
        still: 0.5,
        ..Meta::default()
    }
}

fn build(s: &mut Scene) -> Live {
    // A round body with a pressed-on belly patch, little arms and feet.
    let hero = s.group(ROOT);
    let torso = sd::ellipsoid(0.0, 0.62, 0.0, 0.55, 0.6, 0.5);
    let arm = |x: f64| sd::capsule([x * 0.5, 0.6, 0.05], [x * 0.72, 0.35, 0.15], 0.11, 0.09);
    s.piece(hero, op::blend(0.12, [torso.clone(), arm(-1.0), arm(1.0)]), [-0.95, 0.0, -0.6, 0.95, 1.3, 0.6], 0x5aa9e6, seed(3));
    let belly = op::skin(torso, sd::ellipsoid(0.0, 0.48, 0.45, 0.32, 0.32, 0.4), 0.035, 0.04);
    s.piece(hero, belly, [-0.45, 0.05, 0.0, 0.45, 0.95, 0.62], 0xf4e9d6, seed(4).lumps(0.5));
    let feet = op::union([-0.22, 0.22].map(|x| sd::ellipsoid(x, 0.07, 0.18, 0.17, 0.09, 0.22)));
    s.piece(hero, feet, [-0.45, 0.0, -0.1, 0.45, 0.2, 0.45], 0xf29e4c, seed(5));
    for side in [-1.0, 1.0] {
        let e = s.eye(hero, 0.11);
        s[e].at(side * 0.19, 0.9, 0.42).turn(0.0, side * 0.15, 0.0);
    }
    let beak = s.piece(hero, sd::drop(0.0, 0.0, 0.0, 0.09, 0.02, 0.2), [-0.12, -0.05, -0.12, 0.12, 0.25, 0.12], 0xf29e4c, seed(6).dents(0));
    s[beak].at(0.0, 0.78, 0.47).turn(PI / 2.0, 0.0, 0.0);

    // A mushroom: two colours pressed together, and dots pressed into the cap.
    let mush = s.group(ROOT);
    let cap = op::carve(0.05, sd::ellipsoid(0.0, 0.62, 0.0, 0.42, 0.3, 0.42), sd::ellipsoid(0.0, 0.45, 0.0, 0.5, 0.2, 0.5));
    s.piece(mush, cap, [-0.5, 0.35, -0.5, 0.5, 0.95, 0.5], 0xd8453b, seed(7));
    s.piece(mush, sd::cylinder(0.0, 0.3, 0.0, 0.13, 0.32, 0.08), [-0.2, -0.05, -0.2, 0.2, 0.7, 0.2], 0xf1e4cc, seed(8));
    for i in 0..5 {
        let a = i as f64 * 1.3 + 0.4;
        let dot = s.piece(mush, sd::ellipsoid(0.0, 0.0, 0.0, 0.07, 0.03, 0.07), [-0.1, -0.05, -0.1, 0.1, 0.05, 0.1], 0xf8f0e0, seed(20 + i).lumps(0.5).dents(0));
        // Each sits on the cap's curve, a little sunk in and tilted to follow the slope, so none of them hovers.
        let r = 0.2 + 0.03 * (i % 2) as f64;
        let up = (1.0 - (r / 0.42f64).powi(2)).sqrt();
        let tilt = (0.3 * r / (0.42 * 0.42 * up)).atan();
        s[dot].at(a.cos() * r, 0.62 + 0.3 * up - 0.014, a.sin() * r).turn(a.sin() * tilt, 0.0, -a.cos() * tilt);
    }
    s[mush].at(-1.55, 0.0, -0.2).turn(0.0, 0.3, 0.0);

    let pebble = s.piece(ROOT, sd::ellipsoid(0.0, 0.12, 0.0, 0.3, 0.14, 0.22), [-0.4, -0.05, -0.3, 0.4, 0.3, 0.3], 0x9a8f86, seed(9));
    s[pebble].at(1.15, 0.0, 0.55);
    // A snail shell: a coil rolled up on itself, standing on its edge. The bounds cut it flat where it rests.
    let pts: Vec<[f64; 3]> = (0..=26)
        .map(|i| {
            let (a, r) = (i as f64 * 0.42, 0.27 * (1.0 - i as f64 / 34.0));
            [a.cos() * r, 0.36 + a.sin() * r, i as f64 * 0.006]
        })
        .collect();
    let snail = s.piece(ROOT, sd::coil(&pts, 0.12, 0.045), [-0.45, 0.0, -0.18, 0.45, 0.72, 0.32], 0xc98a4b, seed(10).lumps(0.7));
    s[snail].at(1.75, -0.04, -0.25).turn(0.0, -0.5, 0.0);

    Live::default()
        .resize(|s, aspect| {
            s.camera.frame(aspect, Frame { target: [0.0, 0.55, 0.0], dir: [0.0, 1.0, 5.2], width: 5.0, height: 2.8, ..Frame::default() });
        })
        .update(move |s, t, _| {
            let (y, squash) = hop(t, 1.0, 0.35);
            s[hero].pos.y = y;
            s[hero].squash(squash);
        })
}
