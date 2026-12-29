//! Words and logos in clay: letters rolled from coils, one mesh each so they can move on their own, and an SVG path
//! pressed into a slab, here a heart that is also the hole its cutter left.

use crate::prelude::*;

pub const FILM: Film = Film { name: "clay-letters", about: "Rolled clay letters hop one after another, then a clay heart beats twice", meta, build };

fn meta() -> Meta {
    Meta {
        seconds: 3.0,
        set: Set { backdrop: 0xe6d3bf, floor: Some(0xc49a6c), size: 6.0, ..Set::default() },
        lens: Some(Lens { focus: 0.5, band: 0.2, blur: 2.4, ..Lens::default() }),
        still: 0.9,
        ..Meta::default()
    }
}

const HEART: &str = "M12 21.6C6.2 16.8 2 13 2 8.4 2 5.4 4.4 3 7.3 3c2 0 3.7 1.1 4.7 2.8C13 4.1 14.7 3 16.7 3 19.6 3 22 5.4 22 8.4c0 4.6-4.2 8.4-10 13.2z";
const COLORS: [u32; 5] = [0xd8574a, 0xeea64a, 0x7fae58, 0x5a9fd6, 0xb07cc6];

fn build(s: &mut Scene) -> Live {
    // The word. Each letter's origin is the middle of its foot, so it hops and squashes about where it stands.
    let word = s.text(ROOT, "HELLO", &COLORS, &Text { size: 0.82, weight: 0.095, seed: 4, ..Text::default() });
    s[word.group].at(-0.55, 0.0, 0.0);

    // The heart, puffy, standing at the end of the word.
    let heart = s.mesh(ROOT, logo(HEART, 0xe8848f, &Logo { size: 0.62, depth: 0.26, round: Some(0.11), seed: 5, ..Logo::default() }).expect("the heart is a good path"));
    s[heart].at(1.95, 0.0, 0.12).turn(0.0, -0.25, 0.0);

    // In front: the sheet of clay the heart was cut from, with its heart-shaped hole, and a rolling pin.
    let cut = logo_shape(HEART, &Logo { size: 0.5, depth: 1.0, ..Logo::default() }).expect("the heart is a good path").f;
    let hole = Sdf::func(move |x, y, z| cut.eval(x - 1.0, 1.1 - z, y)); // the heart lying flat, its point toward us
    let sheet = op::carve(0.02, sd::cube(1.0, 0.035, 0.85, 0.52, 0.035, 0.36, 0.03), hole);
    s.piece(ROOT, sheet, [0.4, 0.0, 0.42, 1.6, 0.09, 1.28], 0xe8848f, seed(6).dents(3).detail(90.0).clay(m().detail(1.3)));
    let pin = s.group(ROOT);
    s.piece(pin, sd::capsule([-0.55, 0.0, 0.0], [0.55, 0.0, 0.0], 0.11, 0.11), [-0.7, -0.13, -0.13, 0.7, 0.13, 0.13], 0xd9b07c, seed(7).dents(3).lumps(0.6).aloft());
    for (x, n) in [(-1.0, 7), (1.0, 9)] {
        let grip = op::blend(0.04, [sd::capsule([x * 0.62, 0.0, 0.0], [x * 0.86, 0.0, 0.0], 0.05, 0.05), sd::sphere(x * 0.88, 0.0, 0.0, 0.065)]);
        let (a, b) = if x > 0.0 { (0.55, 0.98) } else { (-0.98, -0.55) };
        s.piece(pin, grip, [a, -0.09, -0.09, b, 0.09, 0.09], 0xa8734a, seed(n).aloft());
    }
    s[pin].at(-1.0, 0.11, 1.0).turn(0.0, 0.28, 0.0);
    // A few crumbs of the colours used, left on the table.
    for (i, (x, z, c)) in [(-2.05, 0.75, 0), (-0.3, 1.15, 1), (0.15, 0.95, 3), (2.25, 0.85, 4), (1.7, 1.25, 2)].into_iter().enumerate() {
        let b = s.piece(ROOT, sd::ellipsoid(0.0, 0.035, 0.0, 0.07, 0.04, 0.06), [-0.09, 0.0, -0.08, 0.09, 0.08, 0.08], COLORS[c], seed(20 + i as i32).dents(0).lumps(0.6));
        s[b].at(x, 0.0, z).turn(0.0, i as f64 * 1.7, 0.0);
    }

    // Behind: a pot of modelling tools and a little cactus, paler and softer than the word.
    let pot = s.group(ROOT);
    let bowl = op::carve(0.03, sd::cylinder(0.0, 0.3, 0.0, 0.26, 0.3, 0.06), sd::cylinder(0.0, 0.62, 0.0, 0.2, 0.3, 0.05));
    s.piece(pot, bowl, [-0.32, 0.0, -0.32, 0.32, 0.64, 0.32], 0x8fb3c4, seed(9).clay(m().detail(0.8)));
    for (i, (dx, dz, top, c)) in [(0.08, 0.12, 0.98, 0xd8c39a), (-0.1, -0.03, 0.85, 0xcfa77a), (0.0, -0.1, 1.08, 0xe0cfae)].into_iter().enumerate() {
        let tool = op::blend(0.03, [sd::capsule([dx * 0.4, 0.3, dz * 0.4], [dx, top, dz], 0.035, 0.035), sd::ellipsoid(dx, top + 0.05, dz, 0.05, 0.09, 0.04)]);
        s.piece(pot, tool, [-0.25, 0.25, -0.25, 0.25, 1.25, 0.25], c, seed(30 + i as i32).dents(0).aloft());
    }
    s[pot].at(-1.2, 0.0, -1.9);
    let cactus = s.group(ROOT);
    s.piece(cactus, sd::cylinder(0.0, 0.16, 0.0, 0.2, 0.16, 0.05), [-0.24, 0.0, -0.24, 0.24, 0.34, 0.24], 0xc9764f, seed(11));
    let green = op::blend(
        0.08,
        [
            sd::capsule([0.0, 0.3, 0.0], [0.0, 0.78, 0.0], 0.13, 0.11),
            sd::capsule([0.0, 0.5, 0.0], [0.24, 0.58, 0.0], 0.07, 0.07),
            sd::capsule([0.24, 0.58, 0.0], [0.26, 0.76, 0.0], 0.065, 0.065),
        ],
    );
    s.piece(cactus, green, [-0.2, 0.25, -0.2, 0.38, 0.92, 0.2], 0x6f9a5c, seed(12).aloft());
    s[cactus].at(2.45, 0.0, -1.55).turn(0.0, -0.6, 0.0);

    let beat = |t: f64, at: f64| {
        let q = (t - at) / 0.25;
        if q > 0.0 && q < 1.0 { (q * PI).sin() * (1.0 - q * 0.3) } else { 0.0 }
    };
    Live::default()
        .resize(|s, aspect| {
            let view = Frame { target: [-0.1, 0.55, 0.15], dir: [0.0, 0.42, 1.0], tall_dir: Some([0.0, 0.75, 1.0]), width: 5.4, height: 2.7, ..Frame::default() };
            s.camera.frame(aspect, view);
        })
        // A wave of hops along the word, then the heart beats twice, then everything holds until the loop.
        .update(move |s, t, _| {
            for (i, (&l, home)) in word.letters.iter().zip(&word.home).enumerate() {
                let q = t - (0.25 + i as f64 * 0.2);
                let (y, squash) = if (0.0..0.58).contains(&q) { hop(q, 0.58, 0.3) } else { (0.0, 1.0) };
                // A small lean in the air, the way the hop throws it, back upright on landing.
                let q = q / 0.58;
                let side = if i % 2 == 1 { 1.0 } else { -1.0 };
                let lean = if q > 0.18 && q < 0.72 { ((q - 0.18) / 0.54 * PI).sin() * 0.09 * side } else { 0.0 };
                s[l].at(home[0], home[1] + y, 0.0).squash(squash).turn(0.0, 0.0, lean);
            }
            let b = beat(t, 1.75) + 0.8 * beat(t, 2.08);
            s[heart].stretch(1.0 + 0.13 * b, 1.0 + 0.16 * b, 1.0 + 0.1 * b);
        })
}
