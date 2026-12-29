# Shapes: modelling in clay

A piece starts as a distance function (`Sdf`), built from `sd` shapes and `op` operators, then sculpted to a mesh by `s.piece`. A character is about 1 unit tall, a set about 6 wide. x is right, y up, z towards the camera. Angles are radians.

## Shapes: `sd`

| Call | Shape |
|---|---|
| `sphere(cx, cy, cz, r)` | ball |
| `ellipsoid(cx, cy, cz, rx, ry, rz)` | most bodies, heads, leaves, pebbles |
| `capsule([x,y,z], [x,y,z], ra, rb)` | a rolled limb or stem, tapering |
| `cube(cx, cy, cz, hx, hy, hz, r)` | block by half sizes, edges rounded by `r` (keep r > 0) |
| `cylinder(cx, cy, cz, radius, half_height, r)` | puck standing on y |
| `cone(cx, cy, cz, rb, rt, h)` | flat base at `cy`, up to `rt` at `cy + h`; `cone_r` adds an edge radius |
| `drop(cx, cy, cz, rb, rt, h)` | round tapering blob: beaks, buds, grass. Dips `rb / 2` below `cy` |
| `torus(cx, cy, cz, big, r)` | ring lying flat |
| `coil(&[[x,y,z], ..], r0, r1)` | a snake of clay along points: tails, rims, handles, smiles |
| `spiral(cx, cy, cz, r0, r1, tube, gap)` | flat spiral: shells, mats, rolls |
| `Sdf::func(\|x, y, z\| ..)` | your own distance function. Slower; use the above when you can |

## Operators: `op`

Lists take arrays, `Vec`s or iterators. Shapes are taken by value or by reference; `.clone()` is cheap.

| Call | What it does |
|---|---|
| `union([a, b])` | touching, with a seam |
| `blend(k, [a, b])` | melted together over a width `k` |
| `carve(k, a, b)` | `a` with `b` scooped out: mouths, holes, grooves |
| `intersect(a, b)` | only where both are: cut flat, take a slice |
| `skin(base, region, thickness, k)` | a patch pressed onto `base`: bellies, cheeks, icing |
| `inflate(f, r)`, `shift(f, dx, dy, dz)`, `rotate_x/y/z(f, a)` | |
| `scale(f, sx, sy, sz)`, `squash(f, sy, y0)` | about the origin; about height `y0` |
| `folds(f, [ax,ay,az], spacing, depth, seed)` | cloth |
| `noise(f, scale, amount, seed)` | moss, stone, wool |

## Pieces

`s.piece(parent, shape, bounds, colour, how) -> Id`. `how` starts from `seed(n)`; give each piece its own number:

| | Default | |
|---|---|---|
| `.lumps(1.0)` | 1 | uneven pressure: 0.3 careful, 1.5 rough, 0 none |
| `.dents(2)` | 2 | thumb presses |
| `.flats(0)` | 0 | broad facets; 10 to 16 on a big smooth body stop it looking inflated |
| `.detail(48.0)` | 48 | grid cells per unit |
| `.aloft()` | rests on y = 0 | for anything that doesn't stand on the ground; `.floor(y)` for another height |
| `.paint(\|x, y, z, n\| hex(0x..))` | | colour by position (linear `Rgb`), over the baked shade |
| `.clay(m()..)` | `m()` | the surface, below |

`m()` is the usual clay. Change it with `.shine(0.35)` (0 chalky, 1 smooth: water, glaze), `.detail(1.0)` (depth of marks), `.prints(0.6)`, `.scale(4.0)` (marks per unit), `.wax(1.0)` (0 for stone, about 0.4 for large backgrounds), `.boil(0.004)`, `.tint(0.5)`, `.grip(0.0)`, `.hand(0.0)` (1 for a model that fills the frame).

To share one clay between pieces, pass `&Arc::new(m().vertex_colors(true).color(0x..))` as the colour. Without `vertex_colors(true)` the baked shade is lost and it looks flat.

Things that need no sculpting: `s.mesh(parent, solid(geometry, material))`, or `mesh(geometry, material, casts, receives)` to choose shadows. To use one geometry many times, wrap it once in `Arc::new(..)` and pass `.clone()` to `mesh` (`solid` takes no `Arc`). Geometry: `Geometry::sheet(w, d, cols, rows)` (ground), `sphere(r, cols, rows)`, `sphere_part(r, cols, rows, theta)` (domes), `cylinder(top, bottom, h, segs)`, `cone(r, h, segs)`, `lathe(&[[r, y], ..], segs)`, `disc`, `torus`, with `.translate .scale .rotate_x .color_by(|x, y, z| [r, g, b])`. Materials: `m()..color(c)`, `bead(c)` (glossy), `Material::flat(c)` (unlit: flames), `glow(c, strength, edge)` (light you can see), `.see_through(opacity)` on any.

## Placing and moving

```rust
let g = s.group(ROOT);
s[g].at(x, y, z).turn(rx, ry, rz).size(1.2);      // also .stretch(x, y, z), .squash(k)
s[g].visible = false;                             // and .pos (DVec3), .rot (DQuat)
let twin = s.copy(g, ROOT);                       // free: copies share their sculpt
let eye = s.eye(g, 0.1);                          // looks along +z; eye_in() picks its colours
```

`at`, `turn` and `size` each *replace* what was there. A copy keeps the position of its source until you place it.

## Ready-made

- **Animals:** `let fox = s.critter(ROOT, &Critter { pose: Pose::Sit, ears: Ears::Fox, muzzle: 0.9, tail: Tail::Brush, coat: 0xd2692f, belly: 0xf3e8d6, points: Some(0x3d2c25), ..Critter::default() });` gives `fox.group`, `.head`, `.body`. It is about 1 long and faces **+x**: turn the group about -0.6 for a three-quarter view. Poses `Stand Sit Loaf Curl`; ears `Cat Fox Round Floppy None`; tails `Thin Brush Stub None`; `eyes: Eyes::Closed`; also `iris`, `stripe`, `ear`, `stripes` (0 to 1), `legs`, `plump`. Always use this for four legs rather than blending a head onto a loaf.
- **Words:** `let w = s.text(ROOT, "HELLO", &[0xd8574a, 0x7fae58], &Text { size: 0.8, style: Style::Coil, ..Text::default() });` gives `w.letters` (ids, each with its origin at its foot, so `hop` works on it) and `w.home` (their [x, y]). When a letter moves, start from its home. Styles `Coil Slab Puffy`. `\n` breaks lines.
- **Logos:** `let l = logo("M0 0 H10 ..Z", 0xe8848f, &Logo { size: 0.6, depth: 0.2, ..Logo::default() }).unwrap(); s.mesh(ROOT, l);` takes SVG path data. If a traced font's letters come out with holes, set `nonzero: true`.
- **Sea:** `let sea = Sea { seconds: 4.0, ..Sea::default() }; let water = s.mesh(ROOT, sea.mesh());` then in `update`: `s[water].mesh.as_mut().unwrap().geo = Arc::new(sea.pose(t));`. Never waves from coils.
- **Baked food:** `.paint(baked(Some(cuts), 0.3, 1))`: golden top, pale scoring, a dusting of flour.
- **Banks and roads:** `strip(&rounded_profile(width, height, roll, steps), length, Strip::default())`, along z.

## Mistakes that each cost a round

1. **Blend width.** Keep `k` under the thinnest part being joined, about a quarter of the smaller one. More, and limbs dissolve.
2. **Bounds** must hold the shape after every shift, turn and blend, plus 0.05 of air. Outside them it is sliced flat. That is useful on purpose: start at y = 0 to flatten a foot.
3. **Cells across thin parts.** At least 4, so a part 0.04 thick needs `detail(100.0)`. Sculpt thin parts as their own small piece. Big flat things need only 20 to 30.
4. **Patches are skins,** made from the *same* base shape: `op::skin(torso.clone(), region, 0.035, 0.04)`. Clone the base before blending limbs onto it. Thickness must beat the base's lumps.
5. **One colour, one piece,** unless painted. Stripes are slices of one shape, cut with `op::intersect` (see `balloon_hill.rs`), not thin skins.
6. **`op::scale` works about the origin:** scale first, then `shift`.
7. **Overlap pieces a little** so they press into each other. Eyes sink slightly into the head.
8. **Repeat by copying.** Sculpt two or three, `s.copy` them with other turns and sizes.
9. **Rims are coils,** steam is three to five separate puffs, grass blades are at least 0.04 wide.
10. **Rust:** write floats with a point (`1.0`). If the compiler says a numeric type is ambiguous, annotate it: `|x: f64|`. Ids are `Copy`, so `update(move |s, t, _| ..)` can take them.

## Recipes

- **Face:** ellipsoid head; `s.eye` a little apart, turned out by `±0.15`; mouth `op::carve(0.015, head, sd::coil(&smile, 0.022, 0.022))`. **Compute** each point's z so it lies on the surface; guessed ones float in front and carve nothing. For an ellipsoid at `c` with radii `r`: `z = c[2] + r[2] * (1.0 - ((x - c[0]) / r[0]).powi(2) - ((y - c[1]) / r[1]).powi(2)).max(0.0).sqrt()`. `examples/turtle_party.rs` does this as `front()`; pink `skin` cheeks; a blended nose.
- **Body:** ellipsoid torso, capsule limbs blended at a quarter of their radius, feet as flat ellipsoids in their own colour.
- **Arm that moves:** its own piece in its own group, with the group's origin at the shoulder; turn the group. Start the arm a little inside the body to hide the joint.
- **Plants:** coil stems, flattened ellipsoid leaves with a carved vein, a crown of three blended balls on a capsule trunk.
- **Buildings:** `cube` walls; the roof is a cube turned by PI / 4 and cut flat below; doors and windows are thin blocks pressed on; a bead for the knob.
- **Water:** a shiny slab with pale coils on top; ripples are thin rings that grow, then hide.
- **Logs:** a cylinder turned on its side, grooves carved with coils, pale end skin, noisy green skin for moss.
