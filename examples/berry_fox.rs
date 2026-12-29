//! "A clay fox catches falling berries and hops over the stones that come rolling in." A small game.
//!
//!     cargo run --release --example berry_fox -- --play
//!     cargo web berry_fox --serve
//!
//! Arrows or A and D run, Space or Up jumps. With a mouse or a finger the fox runs after it; a click or a tap jumps.

use claymation::prelude::*;

const FILM: Film = Film { name: "berry-fox", about: "A game: catch the berries, hop the stones", meta, build };
const LIVES: u32 = 3;
/// How far the fox may run to either side.
const EDGE: f64 = 2.2;

fn meta() -> Meta {
    Meta {
        light: "morning",
        set: Set { backdrop: 0xcfe6ee, size: 7.0, back: Some(5.0), ..Set::default() },
        lens: Some(Lens { focus: 0.45, band: 0.5, blur: 1.8, ..Lens::default() }),
        ..Meta::default()
    }
}

/// One thing in play. Berries fall, stones roll.
#[derive(Clone, Copy)]
struct Thing {
    berry: Id,
    stone: Id,
    is_stone: bool,
    live: bool,
    at: DVec2,
    speed: DVec2,
}

fn build(s: &mut Scene) -> Live {
    // The meadow.
    let lawn = Geometry::sheet(26.0, 24.0, 52, 48).color_by(|x, _, z| [0.88 + 0.14 * noise3(x * 0.8, 0.0, z * 0.8, 3); 3]);
    let lawn = s.mesh(ROOT, mesh(lawn, m().scale(2.2).shine(0.15).vertex_colors(true).color(0xa3c466), false, true));
    s[lawn].at(0.0, 0.012, 0.0); // clear of the paper, which trembles too
    let dome = Arc::new(Geometry::sphere_part(1.0, 40, 20, PI / 2.0));
    for (x, z, r, h, c) in [(-3.6, -4.6, 4.0, 1.3, 0xa9c6a6), (3.4, -4.9, 4.4, 1.6, 0xb4cfae)] {
        let hill = s.mesh(ROOT, mesh(dome.clone(), m().scale(1.2).shine(0.1).wax(0.5).color(c), false, false));
        s[hill].at(x, 0.0, z).stretch(r, h, r * 0.4);
    }
    let blades = (0..4).map(|k| sd::drop(k as f64 * 0.08 - 0.12, 0.0, 0.0, 0.05, 0.014, 0.18 + (k % 2) as f64 * 0.08));
    let tuft = piece(op::union(blades), [-0.2, -0.02, -0.08, 0.2, 0.33, 0.08], 0x79ad4c, seed(30).lumps(0.3).dents(0).detail(60.0));
    for (x, z, size) in [(-2.5, 1.1, 1.7), (2.3, 1.2, 1.9), (-1.2, -1.2, 1.1), (1.7, -1.0, 1.2), (0.3, -1.7, 1.0)] {
        let t = s.mesh(ROOT, tuft.clone());
        s[t].at(x, 0.0, z).turn(0.0, x * 2.0, 0.0).size(size);
    }

    // The fox stands in a group of its own, so it can turn about its feet.
    let fox = s.group(ROOT);
    let look = Critter { ears: Ears::Fox, muzzle: 0.9, tail: Tail::Brush, coat: 0xd2692f, belly: 0xf3e8d6, points: Some(0x3d2c25), detail: 48.0, ..Critter::default() };
    let animal = s.critter(fox, &look);

    // A berry and a stone, kept on a hidden shelf and copied.
    let shelf = s.group(ROOT);
    s[shelf].visible = false;
    let berry = s.group(shelf);
    s.piece(berry, sd::ellipsoid(0.0, 0.0, 0.0, 0.16, 0.17, 0.16), [-0.22, -0.23, -0.22, 0.22, 0.23, 0.22], 0xd8434e, seed(40).aloft().clay(m().shine(0.8)));
    let leaves = op::union((0..5).map(|i| op::rotate_y(sd::ellipsoid(0.07, 0.16, 0.0, 0.07, 0.022, 0.035), i as f64 / 5.0 * TAU)));
    s.piece(berry, leaves, [-0.17, 0.1, -0.17, 0.17, 0.22, 0.17], 0x5a9a42, seed(41).lumps(0.2).dents(0).detail(90.0).aloft());
    let stone = s.piece(shelf, sd::ellipsoid(0.0, 0.0, 0.0, 0.2, 0.18, 0.2), [-0.27, -0.25, -0.27, 0.27, 0.25, 0.27], 0x8d8a92, seed(42).lumps(1.5).flats(9).aloft().clay(m().wax(0.0)));
    let mut things: Vec<Thing> = (0..10)
        .map(|_| Thing { berry: s.copy(berry, ROOT), stone: s.copy(stone, ROOT), is_stone: false, live: false, at: DVec2::ZERO, speed: DVec2::ZERO })
        .collect();

    // The score and the lives stand on the lawn behind, in clay like everything else.
    let score = s.digits(ROOT, 3, 0xf6f0e4, &Text { size: 0.62, weight: 0.1, ..Text::default() });
    s[score.group].at(0.0, 0.0, -2.2);
    let heart = op::blend(0.04, [-1.0, 1.0].map(|side| sd::capsule([0.0, 0.05, 0.0], [side * 0.07, 0.2, 0.0], 0.03, 0.085)));
    let heart = piece(heart, [-0.21, -0.03, -0.12, 0.21, 0.33, 0.12], 0xe0626c, seed(50).lumps(0.5).detail(70.0));
    let hearts: Vec<Id> = (0..LIVES)
        .map(|i| {
            let h = s.mesh(ROOT, heart.clone());
            s[h].at(1.55 + i as f64 * 0.42, 0.0, -2.0);
            h
        })
        .collect();
    let sign = s.text(ROOT, "PLAY", &[0xe2604f, 0xf2b84b, 0x6fa8dc, 0x7fbf6a], &Text { size: 0.7, ..Text::default() });

    let (mut x, mut y, mut rise, mut facing) = (0.0f64, 0.0f64, 0.0f64, 1.0f64);
    let (mut playing, mut points, mut lives) = (false, 0u32, LIVES);
    let (mut clock, mut next, mut made, mut luck) = (0.0f64, 0.0f64, 0i64, 0i64);
    let (mut hurt, mut happy, mut over) = (0.0f64, 0.0f64, 1.0f64);
    let mut mouse = false;

    Live::default()
        .resize(|s, aspect| {
            let view = Frame { target: [0.0, 1.35, 0.0], dir: [0.0, 0.2, 1.0], width: 5.6, height: 3.3, tall_width: Some(6.0), tall_target: Some([0.0, 1.9, 0.0]), ..Frame::default() };
            s.camera.frame(aspect, view);
        })
        .play(move |s, dt| {
            clock += dt;
            over += dt;
            (hurt, happy) = ((hurt - dt).max(0.0), (happy - dt).max(0.0));

            // Start again, but not with the same press that ended the last game.
            if !playing && over > 0.6 && s.input.go() {
                (playing, points, lives, next, made) = (true, 0, LIVES, clock + 0.4, 0);
                luck = (s.input.time * 1000.0) as i64; // no two games alike
                things.iter_mut().for_each(|t| t.live = false);
            }

            // Run and jump. Whichever was used last leads: the keys or the pointer.
            let keys = s.input.arrows();
            if keys.x != 0.0 {
                mouse = false;
            } else if s.input.moved || s.input.clicked {
                mouse = true;
            }
            let mut run = keys.x;
            if let Some(p) = s.pointer_at(0.0).filter(|_| mouse) {
                let gap = p.x.clamp(-EDGE, EDGE) - x;
                run = if gap.abs() < 0.06 { 0.0 } else { (gap * 4.0).clamp(-1.0, 1.0) };
            }
            x = (x + run * 3.6 * dt).clamp(-EDGE, EDGE);
            if run.abs() > 0.2 {
                facing = run.signum();
            }
            if y == 0.0 && playing && (s.input.go() || s.input.pressed(KeyCode::ArrowUp) || s.input.pressed(KeyCode::KeyW)) {
                rise = 5.2;
            }
            rise -= 14.0 * dt;
            y += rise * dt;
            if y <= 0.0 {
                (y, rise) = (0.0, 0.0);
            }

            // More to do as the score grows. The first things are berries, to learn on.
            let pace = 1.0 + (points as f64 / 40.0).min(1.0);
            if playing && clock > next {
                next = clock + 0.95 / pace;
                let chance = |k: i64| hash3(made, k, luck, 7);
                if let Some(t) = things.iter_mut().find(|t| !t.live) {
                    t.live = true;
                    t.is_stone = made > 3 && chance(0) < 0.3;
                    if t.is_stone {
                        let side = if chance(1) < 0.5 { -1.0 } else { 1.0 };
                        (t.at, t.speed) = (dvec2(side * 3.6, 0.18), dvec2(-side * 1.9 * pace, 0.0));
                    } else {
                        (t.at, t.speed) = (dvec2((chance(1) * 2.0 - 1.0) * (EDGE - 0.1), 3.6), dvec2(0.0, -1.5 * pace));
                    }
                }
                made += 1;
            }
            for t in things.iter_mut().filter(|t| t.live) {
                t.at += t.speed * if playing { dt } else { 0.0 };
                let gap = t.at - dvec2(x, y);
                if t.is_stone {
                    if gap.x.abs() < 0.42 && gap.y > -0.3 && hurt == 0.0 && playing {
                        (lives, hurt, t.live) = (lives - 1, 1.2, false);
                    }
                    t.live &= t.at.x.abs() < 4.0;
                } else if gap.x.abs() < 0.55 && (0.1..1.0).contains(&gap.y) {
                    (points, happy, t.live) = (points + 1, 0.3, false);
                } else if t.at.y < 0.1 {
                    t.live = false;
                }
            }
            if playing && lives == 0 {
                (playing, over) = (false, 0.0);
            }

            // Everything above is a game; from here on it is clay. Turns and squashes are held on twos.
            let beat = (clock * 12.0).floor() / 12.0;
            let trot = if y == 0.0 { run.abs() * (beat * 22.0).sin().abs() } else { 0.0 };
            let stretch = if y > 0.0 { 1.0 + rise.abs() * 0.025 } else { 1.0 - 0.07 * trot };
            let yaw = if facing > 0.0 { -0.5 } else { 0.5 - PI };
            s[fox].at(x, y + trot * 0.06, 0.0).turn(0.0, yaw, 0.0).squash(stretch * if happy > 0.0 { 1.08 } else { 1.0 });
            s[fox].visible = hurt == 0.0 || (hurt * 8.0) as i64 % 2 == 0;
            s[animal.head].rot = euler(0.0, 0.0, if happy > 0.0 { 0.25 } else { 0.05 * (beat * 3.0).sin() });
            for t in &things {
                s[t.berry].at(t.at.x, t.at.y, 0.0).turn(0.0, 0.0, 0.25 * (beat * 7.0 + t.at.x).sin()).visible = t.live && !t.is_stone;
                s[t.stone].at(t.at.x, t.at.y, 0.0).turn(0.0, 0.0, -t.at.x / 0.19).visible = t.live && t.is_stone;
            }
            score.show(s, points);
            for (i, h) in hearts.iter().enumerate() {
                s[*h].size(if (i as u32) < lives { 1.0 } else { 0.35 });
            }
            s[sign.group].at(0.0, 1.55 + 0.05 * (beat * 2.5).sin(), 0.6).visible = !playing;
        })
}

fn main() -> std::process::ExitCode {
    cli::main(&[FILM])
}
