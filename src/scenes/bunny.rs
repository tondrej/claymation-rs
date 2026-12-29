//! The shortest whole scene.

use crate::prelude::*;

pub const FILM: Film = Film { name: "bunny", about: "A clay bunny hops on the spot", meta, build };

fn meta() -> Meta {
    Meta { seconds: 2.0, set: Set { backdrop: 0xf3c871, ..Set::default() }, lens: Some(Lens { vignette: 0.0, blur: 0.0, ..Lens::default() }), still: 0.45, ..Meta::default() }
}

fn build(s: &mut Scene) -> Live {
    // `sd` has the shapes and `op` joins them. A piece is a shape, the box it fits in (two corners) and a colour.
    let ear = |side: f64| sd::capsule([side * 0.15, 0.75, 0.0], [side * 0.22, 1.22, 0.0], 0.1, 0.075);
    let body = op::blend(0.08, [sd::ellipsoid(0.0, 0.42, 0.0, 0.42, 0.42, 0.36), ear(-1.0), ear(1.0)]);
    let bunny = s.piece(ROOT, body, [-0.6, -0.1, -0.5, 0.6, 1.4, 0.5], 0xf58aa5, seed(1).clay(m().hand(1.0)));
    for side in [-1.0, 1.0] {
        let e = s.eye(bunny, 0.09);
        s[e].at(side * 0.13, 0.54, 0.33).turn(-0.3, 0.0, 0.0);
    }
    let nose = s.piece(bunny, sd::sphere(0.0, 0.0, 0.0, 0.05), [-0.1, -0.1, -0.1, 0.1, 0.1, 0.1], 0xd8435f, seed(1));
    s[nose].at(0.0, 0.42, 0.37);

    Live::default()
        .resize(|s, aspect| {
            s.camera.frame(aspect, Frame { target: [0.0, 0.82, 0.0], dir: [0.12, 0.3, 1.0], width: 2.3, height: 2.3, ..Frame::default() });
        })
        .update(move |s, t, _| {
            let (y, squash) = hop(t, 1.0, 0.35); // one hop a second, 0.35 high
            s[bunny].at(0.0, y, 0.0).squash(squash).turn(0.0, 0.0, 0.08 * (PI * t).sin());
        })
}
