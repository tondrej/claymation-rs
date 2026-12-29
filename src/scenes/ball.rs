//! The simplest scene to read: change a number and see what happens.

use crate::prelude::*;

pub const FILM: Film = Film { name: "ball", about: "A clay ball falls, squashes, stretches and bounces back up", meta, build };

fn meta() -> Meta {
    Meta { seconds: 2.0, set: Set { backdrop: 0xf2e6d0, ..Set::default() }, lens: Some(Lens { vignette: 0.0, blur: 0.0, ..Lens::default() }), still: 0.45, ..Meta::default() }
}

fn build(s: &mut Scene) -> Live {
    let radius = 0.42; // the ball's size
    let height = 0.9; // the top of its bounce
    let duration = 1.0; // seconds per bounce

    // The ball rests on y = 0, so squashing presses it onto the floor. The box it is made in has a little room to spare.
    let side = radius + 0.18;
    let shape = sd::sphere(0.0, radius, 0.0, radius);
    let ball = s.piece(ROOT, shape, [-side, -0.1, -side, side, radius * 2.0 + 0.16, side], 0xe85d4a, seed(1).clay(m().hand(1.0)));

    Live::default()
        .resize(|s, aspect| {
            s.camera.frame(aspect, Frame { target: [0.0, 0.9, 0.0], dir: [0.12, 0.25, 1.0], width: 2.4, height: 2.4, ..Frame::default() });
        })
        // Called twelve times a second: anticipates, stretches up, falls, squashes on landing and settles.
        .update(move |s, t, _| {
            let (y, squash) = hop(t, duration, height);
            s[ball].pos.y = y;
            s[ball].squash(squash);
        })
}
