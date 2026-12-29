---
name: claymation
description: Make 3D scenes, characters, words and loops that look like stop-motion claymation (lumpy plasticine with finger marks, poses on twos, a miniature set under a lamp) with the Rust claymation kit in this project. Renders PNG, MP4, WebP, GIF and see-through cut-outs, exports GLB and OBJ, plays live in a window, and builds small games and scenes for the browser (WebAssembly). Use when the user asks for clay, claymation, plasticine or stop motion, a handmade or tactile 3D look, a clay version of a picture, a clay title, logo, character or diorama, or a mini game made of clay.
---

# Claymation in Rust

You write a scene as one Rust file, compile it (about 3 seconds), render a still, **look at it**, and fix it. The kit supplies the clay material, the light, the lens and the timing. Your job is the modelling, the poses and the framing.

The crate is the project's base folder, where `Cargo.toml` says `name = "claymation"`. Run every command below from there. Paths such as `examples/` and `src/scenes/` start there too; `references/` is beside this file.

## 1. Settle the brief

From the user's words, or sensible defaults: the subject, what to deliver (looping clip by default), the screen shape (16:9; `square`, `post` 4:5 or `reel` 9:16 for social) and the length (2 to 6 seconds). Don't ask about what has a sensible default.

If the user gives a picture, open it first. Write down what makes it *this* one: pose, which way it faces, two or three colours, markings, the one or two things around it that matter. Make it recognisable in clay, don't trace it. People become simple, kind figures, not likenesses. Never copy a studio's characters: make an original in the same spirit, and say so.

## 2. Write the scene

Copy `examples/my_scene.rs` to `examples/<name>.rs` (snake_case) and replace its pieces. Don't overwrite an existing example. Files in `examples/` need no entry in `Cargo.toml`.

```rust
//! "The brief, as one sentence."
use claymation::prelude::*;

const FILM: Film = Film { name: "fox-wave", about: "A clay fox waves", meta, build };

fn meta() -> Meta {
    Meta {
        seconds: 4.0, light: "morning", still: 1.0, // the second that makes the best still
        set: Set { backdrop: 0xf0dcc0, size: 6.0, ..Set::default() },
        lens: Some(Lens { focus: 0.45, band: 0.2, blur: 2.5, ..Lens::default() }),
        ..Meta::default() // 1280x720, 12 poses a second, looping
    }
}

fn build(s: &mut Scene) -> Live {
    let hero = s.group(ROOT); // origin at the feet, so squash works about the ground
    let body = sd::ellipsoid(0.0, 0.6, 0.0, 0.5, 0.58, 0.45);
    s.piece(hero, body, [-0.65, -0.05, -0.6, 0.65, 1.3, 0.6], 0xd9823b, seed(1));
    //      parent shape  bounds: x0,y0,z0,x1,y1,z1           colour    how it is sculpted
    Live::default()
        .resize(|s, aspect| {
            s.camera.frame(aspect, Frame { target: [0.0, 0.6, 0.0], dir: [0.0, 0.35, 1.0], width: 4.0, height: 2.4, ..Frame::default() });
        })
        .update(move |s, t, _frame| {
            let (y, squash) = hop(t, 2.0, 0.4); // a period that divides `seconds`
            s[hero].squash(squash).pos.y = y;
        })
}

fn main() -> std::process::ExitCode {
    cli::main(&[FILM])
}
```

In a loop, `update` must depend on `t` alone, and `t = seconds` must give the same pose as `t = 0`.

**Before modelling, read `references/shapes.md`** (every shape, operator and option, recipes, and the mistakes to avoid). Read `references/set-and-motion.md` for depth, light, framing and animation. For anything the user plays, also read `references/games.md`. For a finished scene close to yours, read one in `src/scenes/`:

| File | Shows |
|---|---|
| `starter.rs` | one of each kind of piece, one hop |
| `lily_pond.rs` | a character with a face, a route of hops, ripples, layers of depth |
| `snail_log.rs` | a 9:16 forest: bark, moss, ferns, eye stalks |
| `balloon_hill.rs` | landscape, house, smoke, stripes, clouds |
| `breakfast.rs` | food, painted table, steam |
| `clay_letters.rs` | words, a logo, a cut-out |
| `examples/pad_hop/` | a whole game: score, an endless world, day and night, fog, a travelling camera, sound, a kept best score, swipes, pause, rules apart from the drawing |
| `examples/turtle_party.rs` | a whole example file: a face, a waving arm, a cake, a garden |

(Those start with `use crate::prelude::*;`. Yours needs `use claymation::prelude::*;` and a `main`.)

## 3. Render and look

```bash
cargo run --release --example <name> -- --still 1 --fast                    # out/<film-name>.png
cargo run --release --example <name> -- --sheet 6                           # poses across the loop
cargo run --release --example <name> -- --still 1 --crop 600,200,320,180 --ss 4   # a detail, really drawn 4x
cargo run --release --example <name> -- --loopcheck                         # does the end meet the start?
cargo run --release --example <name> -- --stats                             # what costs most
```

The first build ever takes a minute or two; run it in the background. **Open every PNG as an image.** The first render is never the one to deliver: expect two or three rounds, fixing the biggest fault first (pose and outline, then face, then colour and details).

Judge the picture, not the code:

- **Clay at first glance.** Matte, lumpy, marked. Only eyes, beads and wet things shine.
- **Joins melt**, with no gaps between pieces that should touch, and no dissolved limbs.
- **No sculpting faults:** flat slices where bounds were too tight, stair-steps on thin parts, floating pieces. Crop into joins, eyes and edges.
- **The face reads** at the delivered size, turned three-quarters to the camera.
- **Contact:** whatever stands has a shadow touching it.
- **Framing:** the subject fills the frame without touching the edges. Check all four edges for empty strips. The sharp band sits on the subject.
- **Depth:** something soft in front and something paler behind, unless it is meant as a plain studio shot.
- **Colour:** five or six soft clay colours at most, the backdrop quieter than the subject.
- **Motion:** strong poses, held; anticipation, squash on landing. `--loopcheck` says the loop closes.

If the same fault survives three tries, stop, deliver, and tell the user what doesn't read yet.

## 4. Deliver

| For | Options |
|---|---|
| A clip | `--mp4` (needs ffmpeg) |
| A README or post | `--webp --width 640`; `--gif` only where WebP is refused |
| A title or logo over a page | `--clear` (see-through WebP) or `--clear --still` |
| A fine still | `--still 1 --size fullhd --ss 3`, or `--size 4k` |
| Blender, a game, AR | `--glb` with camera and motion; `--scale 0.05` for true-size metres |
| A web page or a browser game | `cargo web <name>`: a folder in `out/web/` for any https host |
| A 3D print or slicer | `--obj --at 1` |
| Watching it | `--play` opens a window on the user's screen: only when they ask |

`--size` also takes `square`, `post`, `reel` or `WxH`; add `--out path/name` to choose where. Without `--out`, files go to `out/`. Finger marks and the boil are drawn by the shader, so they don't come along in GLB or OBJ; lumps and dents do. Tell the user what you made, where the files are, and the command that renders it again.

## What this kit cannot do

Say so rather than work round it: sound, browsers without WebGL 2, scenes loaded without compiling, extra lamps (point lights) inside a scene, and clay letters outside A–Z, 0–9 and common punctuation (use `logo()` with an SVG path).

*The craft advice here is adapted from [fournarin/claymation](https://github.com/fournarin/claymation), MIT licence.*
