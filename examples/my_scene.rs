//! A film of your own. It gets every option the main command has:
//!
//!     cargo run --release --example my_scene -- --play
//!     cargo run --release --example my_scene -- --still --size square

use claymation::prelude::*;

const FILM: Film = Film { name: "my-scene", about: "A pear nods hello", meta, build };

fn meta() -> Meta {
    Meta { seconds: 2.0, light: "golden", set: Set { backdrop: 0xf2c9a1, ..Set::default() }, ..Meta::default() }
}

fn build(s: &mut Scene) -> Live {
    let pear = s.group(ROOT);
    let body = op::blend(0.18, [sd::ellipsoid(0.0, 0.42, 0.0, 0.42, 0.4, 0.4), sd::sphere(0.0, 0.92, 0.0, 0.22)]);
    s.piece(pear, body, [-0.55, -0.05, -0.55, 0.55, 1.3, 0.55], 0xb9c94a, seed(1).dents(3));
    s.piece(pear, sd::capsule([0.0, 1.1, 0.0], [0.05, 1.3, 0.0], 0.03, 0.025), [-0.1, 1.0, -0.1, 0.15, 1.4, 0.1], 0x6e4a33, seed(2).lumps(0.0).dents(0).detail(140.0).aloft());
    for side in [-1.0, 1.0] {
        let eye = s.eye(pear, 0.09);
        s[eye].at(side * 0.13, 0.85, 0.2);
    }

    Live::default()
        .resize(|s, aspect| {
            s.camera.frame(aspect, Frame { target: [0.0, 0.65, 0.0], dir: [0.0, 0.25, 1.0], width: 2.4, height: 1.9, ..Frame::default() });
        })
        .update(move |s, t, _frame| {
            let a = t / 2.0 * TAU; // a whole turn per loop, so the end meets the start
            s[pear].turn(0.12 * a.sin(), 0.25 * a.sin(), 0.05 * a.cos()).squash(1.0 + 0.05 * (2.0 * a).sin());
        })
}

fn main() -> std::process::ExitCode {
    cli::main(&[FILM])
}
