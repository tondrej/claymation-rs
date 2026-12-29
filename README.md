# claymation, in Rust

![A clay turtle in a party hat waves beside its birthday cake](gallery/turtle-party.webp)

Stop-motion clay as code: shapes are sculpted from soft distance functions, dressed in a plasticine material that keeps
finger marks and trembles from frame to frame, lit like a tabletop set and shot through a macro lens. One program, no
Node.js, no three.js. Scenes can also be small games, for a window or a web page.

This is a port of [fournarin/claymation](https://github.com/fournarin/claymation) (MIT). The look, the shapes and the
eight films are that project's work; this one replaces what they run on.

## Use it

You need Rust and a graphics card or a software driver that speaks Vulkan, Metal, DirectX 12 or OpenGL. Films (MP4,
WebP, GIF) also need `ffmpeg` on the PATH; stills, sheets, frames, models and the live window do not.

```
cargo run --release -- --list                        the films there are
cargo run --release -- lily-pond --play              watch one in a window
cargo run --release -- lily-pond                     out/lily-pond.mp4
cargo run --release -- breakfast --still --size 4k   one picture
cargo run --release -- bunny --clear                 a see-through WebP
cargo run --release -- snail-log --glb               a model for Blender or a game, motion included
cargo run --release -- --help                        everything else
```

In the window, Space pauses, the arrows step a frame, dragging looks round, the wheel comes closer, R goes back, S
saves a picture and Esc closes.

## Make a scene

A scene is a Rust function that puts clay on the table and returns what moves. `examples/my_scene.rs` is a whole one:

```
cargo run --release --example my_scene -- --play
```

`examples/turtle_party.rs`, the film at the top of this page, is a fuller one, with a face, a wave and layers of depth.

A program of your own calls `cli::main(&[MY_FILM])` and has every option above. The films in `src/scenes/` show the
rest: letters and logos, painted pieces, copies, hops, seas and critters are in `kit`, `text` and `critter`.

## Make a game

A scene that calls `Live::play` is a game. It is called for every picture the screen shows, and reads keys, mouse and
fingers from `s.input`. `examples/berry_fox.rs` is a whole one: catch the berries, hop over the stones.

```
cargo run --release --example berry_fox -- --play    in a window
cargo web berry_fox --serve                          in a browser, at http://localhost:8080
```

`cargo web` compiles any example, game or film, to WebAssembly and leaves a folder in `out/web/` with a page and its
files: put it on any static host (GitHub Pages, Netlify, itch.io). `cargo web films` does the same for the built-in
films. It needs one thing more from Rust, once:

```
rustup target add wasm32-unknown-unknown
```

The page draws with WebGPU where it can and falls back to WebGL 2, which nearly every browser has. The two look the
same; each visitor downloads only the one they need, and the fallback is the larger (about 1.2 MB against 0.3 MB once the
host compresses it). Browsers allow WebGPU only on https pages, so a plain http address gets the fallback. Add `?webgl`
to the address to try it. There is no sound yet.

## What is where

| | |
|---|---|
| `sdf.rs` | shapes, and ways to blend, carve and bend them |
| `geometry.rs` | shape to mesh, with shade baked into the creases |
| `kit.rs` | clay, pieces, paint, lights, the set, easing, the sea |
| `text.rs` | clay letters, and logos from SVG paths |
| `critter.rs` | cats, foxes and their kin |
| `scene.rs`, `stage.rs` | the tree of things, and a film's clock |
| `input.rs` | keys, mouse and fingers, and clay numbers for a score |
| `gpu.rs`, `clay.wgsl`, `lens.wgsl` | drawing: `wgpu` and the shaders |
| `cli.rs`, `player.rs`, `export.rs` | the command, the window or page, GLB and OBJ |
| `tools/web/` | `cargo web` |

## What differs from the original

- Scenes are compiled Rust, not `.js` files read at run time. So `--watch`, `--serve` and `--workers` are gone.
- Left out: the website and playground, the drawing tools (doodle, stickers), the Pad Hop game and
  recasting a film's hero (`star`).
- The clay font has the same letters. Other scripts, which the original traces from a browser's fonts, need an SVG path
  and `logo()`.
- Scratches in the clay no longer break into dots along the noise grid, so the finest marks differ a little.

## Tests

`cargo test --release`. The film tests draw every film, so they need a graphics device.
