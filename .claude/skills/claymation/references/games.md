# Games: clay that answers

Start from `examples/berry_fox.rs`. A game is a scene whose `Live` has a `play` closure. It runs in a window and in the browser from the same file.

```rust
let (mut x, mut points) = (0.0f64, 0u32); // the state of the game lives in the closure
Live::default()
    .resize(|s, aspect| { s.camera.frame(aspect, Frame { /* .. */ ..Frame::default() }); })
    .play(move |s, dt| {
        x = (x + s.input.arrows().x * 3.5 * dt).clamp(-2.0, 2.0);
        s[hero].pos.x = x;
        score.show(s, points);
    })
```

`play` is called for every picture the screen shows, with the seconds since the last one (at most 0.1). **Multiply every speed by `dt`**: screens run at 60, 120 or 144. `update` may be there too and is still called 12 times a second. A game never loops, so `seconds` means nothing.

## Controls: `s.input`

| | |
|---|---|
| `held(k)`, `pressed(k)`, `released(k)` | a key now; since the last call. `KeyCode::Space`, `KeyCode::KeyA`, `KeyCode::ArrowUp`, .. by place on the keyboard |
| `arrows()` | arrow keys or WASD as a direction |
| `go()` | Space, Enter, a click or a tap |
| `pointer`, `moved`, `down`, `clicked`, `wheel` | the mouse or the first finger; `pointer` runs -1 to 1, y up |
| `fingers` | every finger: `(id, place)` |
| `time` | seconds since opening; a seed for `hash3` so no two games are alike |

`s.pointer_on(y)` is where the pointer touches the ground at height y, `s.pointer_at(z)` where it touches an upright plane (side view), and `s.pick(&ids)` is the thing under it. `pick` measures every vertex: call it on a click, not for every picture.

Esc closes the window; every other key belongs to the game. Make a game playable by keys **and** by one finger.

## Clay that stays clay

- Move what the player steers at full speed, but hold squashes, wobbles and turns on twos: `let beat = (clock * 12.0).floor() / 12.0;`.
- **Sculpt everything in `build`.** Sculpting in `play` stalls the game. Make a pool of copies and switch `.visible`.
- Score: `let score = s.digits(ROOT, 3, 0xf6f0e4, &Text { size: 0.6, ..Text::default() });`, place `score.group`, then `score.show(s, points)`.
- Signs ("PLAY") are `s.text` groups shown and hidden.
- Hit tests are distances between centres. Be generous with good things and strict with bad ones.
- A game that ends must ignore the press that ended it for about half a second.

## Browser

```bash
rustup target add wasm32-unknown-unknown   # once
cargo web <example>                        # out/web/<example>/: index.html, game.* (WebGPU) and fallback.* (WebGL 2)
cargo web <example> --serve 8123           # and serve it here; run in the background, stop it when done
```

The page picks WebGPU or, failing that, WebGL 2. `?webgl` in the address forces the second: look at both before delivering. The first build takes a few minutes, later ones about one.

Upload the whole folder to any static https host; for itch.io, zip the files with `index.html` at the top and tick "played in the browser". Publishing is the user's step, or yours only when they ask.

A browser sculpts on one thread. Keep the scene light: `detail` near 50 for things that move, few unique pieces, many copies. `--stats` shows what costs most.

## Check it

1. `--still 1` shows the opening screen. With nobody playing, the game gets no input.
2. Play it with the browser tools: press keys, take screenshots, read the console. Try 375x812 as well: on a tall screen the hero must stay in view at both ends of its run (`tall_width`, `tall_target`) and the ground must reach the bottom edge.
3. Rules worth trusting get a test like those in `tests/games.rs`, which feeds `input.key(..)` and calls `stage.step(dt)`.
