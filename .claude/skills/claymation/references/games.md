# Games: clay that answers

Learn from `examples/pad_hop/`. A game is a scene whose `Live` has a `play` closure. It runs in a window and in the browser from the same file. Pad Hop keeps its rules in a file of their own (`rules.rs`), which `tests/pad_hop.rs` plays without drawing. It moves everything 12 times a second, as a film would, which suits a game of single hops. Where the player steers all the time (running, aiming, catching), move things on every call, as below.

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

`play` is called for every picture the screen shows, with the seconds since the last one (at most 0.1). **Multiply every speed by `dt`**: screens run at 60, 120 or 144. If the game moves in steps, set `s.unchanged = true` in every call in which nothing moved: that picture is not drawn again, which matters most on phones. `update` may be there too and is still called 12 times a second. A game never loops, so `seconds` means nothing.

## Controls: `s.input`

| | |
|---|---|
| `held(k)`, `pressed(k)`, `released(k)` | a key now; since the last call. `KeyCode::Space`, `KeyCode::KeyA`, `KeyCode::ArrowUp`, .. by place on the keyboard |
| `arrows()` | arrow keys or WASD as a direction |
| `go()` | Space, Enter, a click or a tap |
| `pointer`, `moved`, `down`, `clicked`, `wheel` | the mouse or the first finger; `pointer` runs -1 to 1, y up |
| `fingers` | every finger: `(id, place)` |
| `time` | seconds since opening; a seed for `hash3` so no two games are alike |
| `away` | the player went to another window or tab since the last call: pause |
| `live` | somebody can play; false for `--still`, `--mp4` and tests. Let the game play itself then, and it can be filmed |

`s.pointer_on(y)` is where the pointer touches the ground at height y, `s.pointer_at(z)` where it touches an upright plane (side view), and `s.pick(&ids)` is the thing under it. `pick` measures every vertex: call it on a click, not for every picture.

Esc closes the window; every other key belongs to the game. Make a game playable by keys **and** by one finger.

## Clay that stays clay

- Move what the player steers at full speed, but hold squashes, wobbles and turns on twos: `let beat = (clock * 12.0).floor() / 12.0;`.
- **Sculpt everything in `build`.** Sculpting in `play` stalls the game. Make a pool of copies and switch `.visible`.
- Score: `let score = s.digits(ROOT, 3, 0xf6f0e4, &Text { size: 0.6, ..Text::default() });`, place `score.group`, then `score.show(s, points)`.
- Signs ("PLAY") are `s.text` groups shown and hidden.
- Hit tests are distances between centres. Be generous with good things and strict with bad ones.
- A game that ends must ignore the press that ended it for about half a second.

## Sound and memory

```rust
let plop = Sound::tone(360.0, 140.0, 0.13, 0.18);               // hertz from, to, seconds, volume
let splash = Sound::hiss(1400.0, 350.0, 0.32, 0.22).and(0.0, Sound::tone(280.0, 80.0, 0.25, 0.12)); // both at once
s.play(&plop);                                                  // from `play`; make the sounds in `build`
keep::save("my-game-best", "12"); keep::load("my-game-best");   // Option<String>; stays between visits
```

`rumble` is a duller `hiss`, for thuds. Browsers play nothing before the first key or tap. Offer a key that mutes (M). A window on Linux is silent.

## Worlds that go on

- Make what comes into view and `s.remove(group)` what is left behind. Keep no `Id` of what was removed. Copies of sculpted things are cheap, and so is a short `strip`; its `start` lets strips laid end to end join with no seam.
- `s.fog = Some(Fog { color, near, far })` hides the edge where things appear, and fills the background. Hide `s.backdrop`.
- The time of day: change `s.lights` and `s.fog` as you go, and the colour of large things such as water, which light alone turns grey. There is one lamp with shadows, so let it go dark before it turns from sun to moon, and keep `sky` bright enough to play by. `examples/pad_hop/day.rs` does all this from one table of hours.
- Move the light with the camera: `s.lights.at = dvec3(0.0, 0.0, camera_z);`, or the shadows end where the world began.
- Signs can hang in front of the lens: a group with the camera's place and turn, its meshes with `casts` and `receives` off. Keep them out of the blurred top of the picture.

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
2. Mind phones: pages shrink the picture by themselves on a slow device, but cannot spare it triangles or `play`'s own work. `?fps` in the address shows size, time and pictures a second.
3. Play it with the browser tools: press keys, take screenshots, read the console. Try 375x812 as well: on a tall screen the hero must stay in view at both ends of its run (`tall_width`, `tall_target`) and the ground must reach the bottom edge.
4. Rules worth trusting get a test like those in `tests/games.rs`, which feeds `input.key(..)` and calls `stage.step(dt)`.
