# Set, light, lens, framing and motion

## The set

`Set { backdrop, floor, size, sweep, back, shadow_size, lamp_size, pool }`

- `backdrop`: colour of the paper sweep. Take it from the subject's world and mute it: pale sky blue, cream, peach, soft green.
- `size`: 4 for one character, 6 to 8 for a diorama. Light and shadow scale with it.
- `back: Some(z)`: how far back the floor runs. Raise it with `size` so the paper stays behind your last layer.
- `shadow_size: Some(half_width)`: raise it if shadows end in a straight line, lower it for crisper ones.
- `floor: Some(colour)`: a round mat. `s[s.backdrop].visible = false` drops the paper.

## Light

| `light` | For |
|---|---|
| `studio` | characters and products on plain paper |
| `morning` | outdoors, gardens |
| `golden` | low orange evening, long shadows |
| `overcast` | flat and calm, small icons |
| `rainy` | grey days, with a blue-grey backdrop |
| `night` | moonlight with a strong rim |
| `candle` | dim, warm, low |
| `snow` | winter, and anything that must look white: warm lights turn white beige |

A flame is `Material::flat` in yellow or orange on a `drop`, flickered by squashing. A halo or beam is `glow`. Neither lights anything else.

## Lens

`Some(Lens { focus, band, blur, vignette, grain })`, or `None`. `focus` is the height on screen of the sharp band, 0 bottom to 1 top, and `band` how tall it is. Put it on the face, and check that the subject stays in it at the top of a jump. `blur` 2.5 is a believable macro lens.

## Depth

A subject alone on paper is a product shot. Most scenes want three layers:

- **Front:** two or three things low at the corners, just inside the frame, blurred: copies of your tufts or pebbles, two or three times larger.
- **Middle:** the subject, with the ground dressed round it.
- **Back:** big simple shapes, **paler and bluer with distance**. Plain `Geometry` under clay is enough, since it will be blurred.

Ground: `Geometry::sheet(30.0, 17.0, 80, 48).color_by(..)` with `m().vertex_colors(true).color(c)`, at y = 0.012 (lower, and the trembling paper pokes through), casting no shadow. Something small alive at the back (birds, smoke, a dragonfly) helps more than another prop.

## Framing

`s.camera.frame(aspect, Frame { target, dir, width, height, fov, tall_fov, tall_dir, tall_target, tall_width, tall_height })`

It backs off along `dir` until the `width` × `height` window round `target` fits any screen. Never place the camera by hand. `dir: [0.0, 0.35, 1.0]` looks into a diorama at eye level; more y than z feels like a board game. Keep `fov` between 25 and 35: wider breaks the miniature feeling. For 9:16 give the `tall_*` fields (`Some(..)`) and render it separately.

An empty strip of floor in front is the commonest fault of a first render: lower the window or put something there.

`overlap(&s, front, back)` returns how much of one character hides another. Keep it under 0.3.

## Motion

`update(s, t, frame)` runs once per pose, 12 a second. Never interpolate between poses; the boil keeps a held pose alive.

- **Key poses, held** for 3 to 6 frames. Constant drift looks like computer graphics.
- **Anticipate** (crouch before a jump), **overshoot** (`ease::back`), **settle**. Jumps follow arcs.
- `hop(t, period, height) -> (y, squash)` is a whole hop. `s[g].squash(k)` keeps the volume.
- A move between two times:
  ```rust
  let ramp = |t: f64, a: f64, b: f64| ease::in_out(((t - a) / (b - a)).clamp(0.0, 1.0));
  let up = ramp(t, 0.3, 0.6) - ramp(t, 2.8, 3.2); // up, held, down again: closes by itself
  ```
- **Loops:** each period must divide `seconds`. `(t / seconds * TAU).sin()` closes; `(t * 1.7).sin()` doesn't.
- **Blink:** `s[eye].stretch(1.0, 0.1, 1.0)` for one or two frames, then back to 1.
- **Smoke and steam:** the same few puffs, in staggered phases `p = (t / period + i / n) % 1.0`, rising, growing, then shrinking away.
- **Alternate frames** (wings): `if frame % 2 == 0`. The film must then have an even number of frames.
- **A simulation** that keeps state: `looped: false` in `Meta`. Poses then run in order. Start it from a fixed seed.
- **Camera:** still in most shots. If it moves, call `s.camera.frame` from `update`, slowly.
