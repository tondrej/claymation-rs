// Clay, and the few other things on the table. The marks in the clay and the light are the original's GLSL (and the
// parts of three.js r162's physical material it was built on), written out for one key lamp, one rim lamp and a sky.

struct Frame {
  proj: mat4x4f,
  light: mat4x4f,       // world to the key lamp's shadow map, y up
  key_dir: vec4f,       // in view space, as all the directions here; w is the shadow map's size
  key: vec4f,           // w: shadow bias
  rim_dir: vec4f,       // w: shadow normal bias
  rim: vec4f,
  up: vec4f,            // w: the boil's seed
  sky: vec4f,           // w: how fast a shadow spreads per unit of depth
  ground: vec4f,        // w: the widest it gets, both in shadow map widths
  fog: vec4f,           // w: 1 if there is any
  fog_from: vec4f,      // where it begins, where nothing else is left
}
struct Object {
  model: mat4x4f,
  model_view: mat4x4f,
  normal: mat3x3f,
  world_normal: mat3x3f,
  color: vec4f,         // w: opacity
  sheen: vec4f,         // w: roughness of the sheen
  surface: vec4f,       // roughness, clearcoat, clearcoat roughness, receives shadows
  marks: vec4f,         // detail, prints, scale, boil
  body: vec4f,          // tint, wax, grip, hand
  more: vec4f,          // offset, glow strength, glow edge, has a rest shape
}
@group(0) @binding(0) var<uniform> fr: Frame;
@group(0) @binding(1) var shadow_map: texture_2d<f32>;   // depth, but as plain numbers through a sampler: WebGL can neither
@group(0) @binding(2) var nearest: sampler;             // load from a depth texture nor read one that has no nearest-point sampler
@group(1) @binding(0) var<uniform> ob: Object;

override LOOK: u32 = 0u;          // 0 clay, 1 plain, 2 glow, 3 flat, 4 clay worked by hand
override DOUBLE_SIDED: bool = false;

const PI = 3.14159265359;

// ---- Noise.

fn hash(q: vec3f) -> f32 { let p = fract(q * 0.3183099 + vec3f(0.71, 0.113, 0.419)) * 17.0; return fract(p.x * p.y * p.z * (p.x + p.y + p.z)); }
// A corner of a cell. The sum is done in whole numbers: in floating point a compiler may fold the step into the hash,
// round it another way than the cell next door, and leave a dotted seam between the two.
fn corner(c: vec3i, k: i32) -> vec3f { return vec3f(c + vec3i(k & 1, (k >> 1) & 1, k >> 2)); }
fn noise(x: vec3f) -> f32 {
  let c = vec3i(floor(x)); var f = fract(x); f = f * f * (3.0 - 2.0 * f);
  return mix(mix(mix(hash(corner(c, 0)), hash(corner(c, 1)), f.x), mix(hash(corner(c, 2)), hash(corner(c, 3)), f.x), f.y),
             mix(mix(hash(corner(c, 4)), hash(corner(c, 5)), f.x), mix(hash(corner(c, 6)), hash(corner(c, 7)), f.x), f.y), f.z) * 2.0 - 1.0;
}
fn fbm(p: vec3f) -> f32 { return noise(p) * 0.55 + noise(p * 2.03 + 7.1) * 0.28 + noise(p * 4.11 + 3.7) * 0.17; }

// ---- Vertices.

struct VIn { @location(0) pos: vec3f, @location(1) normal: vec3f, @location(2) color: vec3f, @location(3) rest: vec3f }
struct VOut {
  @builtin(position) at: vec4f,
  @location(0) clay: vec3f,       // where the marks are looked up: the piece's own space
  @location(1) view: vec3f,       // from the surface to the camera
  @location(2) normal: vec3f,
  @location(3) color: vec3f,
  @location(4) shadow: vec3f,
}
@vertex fn vs(v: VIn) -> VOut {
  var p = v.pos;
  if ((LOOK == 0u || LOOK == 4u) && ob.marks.w > 0.0) { p += v.normal * ob.marks.w * noise(v.pos * 9.0 + fr.up.w * vec3f(3.17, 1.91, 2.53)); }
  let mv = ob.model_view * vec4f(p, 1.0);
  var o: VOut;
  o.at = fr.proj * mv;
  o.clay = select(v.pos, v.rest, ob.more.w > 0.5);
  o.view = -mv.xyz;
  o.normal = normalize(ob.normal * v.normal);
  o.color = v.color;
  let world = ob.model * vec4f(p, 1.0);
  let s = fr.light * vec4f(world.xyz + normalize(ob.world_normal * v.normal) * fr.rim_dir.w, 1.0);
  o.shadow = vec3f(s.xy * 0.5 + 0.5, s.z);
  return o;
}
@vertex fn vs_shadow(@location(0) pos: vec3f) -> @builtin(position) vec4f { return fr.light * ob.model * vec4f(pos, 1.0); }

// ---- Shadows.

fn lamp_depth(texel: vec2i) -> f32 {
  let n = i32(fr.key_dir.w); let t = clamp(texel, vec2i(0), vec2i(n - 1));
  return textureSampleLevel(shadow_map, nearest, (vec2f(f32(t.x), f32(n - 1 - t.y)) + 0.5) / fr.key_dir.w, 0.0).x;
}
fn lamp_at(uv: vec2f) -> f32 { return lamp_depth(vec2i(floor(uv * fr.key_dir.w))); }

fn soft_edge(c: vec3f) -> f32 {
  let q = c.xy * fr.key_dir.w + 0.5; let f = fract(q); let b = vec2i(floor(q)) - 1;
  var s: array<vec4f, 4>;   // not an array of arrays, which WebGL lacks
  for (var y = 0; y < 4; y++) { for (var x = 0; x < 4; x++) { s[y][x] = step(c.z, lamp_depth(b + vec2i(x - 1, y - 1))); } }
  return (s[1][1] + s[1][2] + s[2][1] + s[2][2]
    + mix(s[1][0], s[1][3], f.x) + mix(s[2][0], s[2][3], f.x) + mix(s[0][1], s[3][1], f.y) + mix(s[0][2], s[3][2], f.y)
    + mix(mix(s[0][0], s[0][3], f.x), mix(s[3][0], s[3][3], f.x), f.y)) / 9.0;
}
// A lamp with a size: crisp where a foot meets the table, softer the further the shadow falls. `tilt` is how the lit
// surface itself slopes under the samples, or a wide search would find the table shading the table.
fn wide_lamp(c: vec3f, tilt: vec2f, frag: vec2f) -> f32 {
  let spread = vec2f(fr.sky.w, fr.ground.w); let turn = fract(52.9829189 * fract(dot(frag, vec2f(0.06711056, 0.00583715)))) * 6.2831;
  let golden = mat2x2f(-0.73736888, 0.67549029, -0.67549029, -0.73736888); let first = vec2f(cos(turn), sin(turn));
  var dir = first; var depth = 0.0; var n = 0.0;
  for (var i = 0; i < 12; i++) {
    var rad = 3.0 / fr.key_dir.w; if (i >= 4) { rad = sqrt((f32(i) - 3.5) / 8.0) * spread.y; }   // the first four look close by
    let o = dir * rad; dir = golden * dir; let d = lamp_at(c.xy + o);
    if (d < c.z + dot(tilt, o) - rad * 0.12) { depth += d; n += 1.0; }
  }
  if (n < 0.5) { return 1.0; }
  let wide = clamp((c.z - depth / n) * spread.x, 1.2 / fr.key_dir.w, spread.y); var lit = 0.0; dir = first;
  for (var i = 0; i < 20; i++) {
    let rad = sqrt((f32(i) + 0.5) / 20.0) * wide; let o = dir * rad; dir = golden * dir;
    lit += step(c.z + dot(tilt, o) - rad * 0.12, lamp_at(c.xy + o));
  }
  return lit / 20.0;
}
fn shadow(at: vec3f, frag: vec2f) -> f32 {
  let px = dpdx(at); let py = dpdy(at); let det = px.x * py.y - px.y * py.x;
  let c = vec3f(at.xy, at.z + fr.key.w);
  if (ob.surface.w < 0.5 || any(c.xy < vec2f(0.0)) || any(c.xy > vec2f(1.0)) || c.z > 1.0) { return 1.0; }
  if (fr.sky.w <= 0.0) { return soft_edge(c); }
  var tilt = vec2f(0.0);
  if (abs(det) >= 1e-12) { tilt = clamp(vec2f(py.y * px.z - px.y * py.z, px.x * py.z - py.x * px.z) / det, vec2f(-2.5), vec2f(2.5)); }
  return wide_lamp(c, tilt, frag);
}

// ---- Marks in the clay.

// Fingerprints: a few loops of fine ridges, stretched and warped like a real print, fading out at their edge.
// Ridges finer than about two pixels would shimmer, so they fade with distance (`per_pixel`).
fn prints(p: vec3f, per_pixel: f32) -> f32 {
  if (ob.marks.y <= 0.0 || per_pixel >= 0.42) { return 0.0; }
  let c = vec3i(floor(p - 0.5)); var best = 9.0; var cell = vec3f(0.0); var off = vec3f(0.0);
  for (var k = 0; k < 8; k++) {
    let g = corner(c, k); let d = g + vec3f(hash(g), hash(g + 31.7), hash(g + 57.3)) - p; let l = dot(d, d);
    if (l < best) { best = l; cell = g; off = d; }
  }
  if (best >= 0.1764 || hash(cell + 11.3) < 0.62) { return 0.0; }
  let a = hash(cell + 5.1) * 6.2831; let ax = vec3f(cos(a), sin(a) * 0.6, sin(a));
  let q = off + ax * dot(off, ax) * 0.8;
  let whorl = length(q) + 0.05 * noise(p * 5.0) + 0.02 * noise(p * 13.0);
  let ridge = (0.5 + 0.5 * sin(whorl * 74.0)) * (1.0 - smoothstep(0.2, 0.42, per_pixel));
  return ridge * smoothstep(-0.25, 0.45, noise(p * 7.0 + 2.0)) * (1.0 - smoothstep(0.16, 0.42, sqrt(best))) * 0.6;
}
fn height(p: vec3f, per_pixel: f32) -> f32 {
  let s = ob.marks.z; let o = p + ob.more.x;
  // Strokes run mostly one way, like fingers do, but wander: dead straight ones read as wood grain.
  let drift = noise(o * s * 0.45 + 41.0);
  let smudge = fbm(vec3f(o.x + 0.22 * drift, (o.y + 0.3 * drift) * 1.9, o.z) * s);
  let press = smoothstep(0.15, 0.75, noise(o * s * 0.9 + 17.0)) * -0.55;
  let pits = smoothstep(0.45, 0.95, noise(o * s * 6.0) + 0.2 * noise(o * s * 19.0)) * -0.14;
  return (smudge + press + pits + prints(o * s * 0.9, per_pixel) * ob.marks.y * 0.9) * ob.marks.x;
}

// A thumbed surface close up: each press leaves a shallow cup, the cups meet in soft ridges, and the drag of the skin
// leaves fine lines. `slope` is how the cups change along p; `fine` is what matters only to the light.
struct Dabs { h: f32, slope: vec3f, fine: f32 }
fn dabs(p: vec3f, pixel: f32) -> Dabs {
  let c = vec3i(floor(p - 0.5)); var sum = 0.0; var best = 9.0; var next = 9.0; var id = vec3f(0.0); var q = vec3f(0.0); var o: Dabs;
  for (var k = 0; k < 8; k++) {
    let g = corner(c, k);
    let d = p - g - (vec3f(hash(g + 3.1), hash(g + 31.7), hash(g + 57.3)) * 0.6 + 0.2); let l = dot(d, d);
    let w = max(0.0, 1.0 - l / 0.49); let kw = w * w * (0.25 + 1.5 * hash(g + 77.1));
    sum += w * kw; o.slope -= d * kw;
    if (l < best) { next = best; best = l; id = g; q = d; } else { next = min(next, l); }
  }
  o.slope *= -1.5 * 6.0 / 0.49 / 8.0 / (sum + 0.2);
  let mid = smoothstep(0.0, 0.25, next - best);
  if (pixel * 17.0 < 0.4 && mid > 0.0) {
    let drag = smoothstep(0.35, 0.8, hash(id + 17.9)); let printed = best < 0.2 && pixel * 95.0 / 6.2831 < 0.42 && hash(id + 11.3) >= 0.86;
    let a = hash(id + 5.1) * 6.2831; let b = hash(id + 9.7) * 2.0 - 1.0;
    let along = normalize(vec3f(cos(a), b * 0.7, sin(a))); let over = normalize(cross(along, vec3f(0.31, 0.9, 0.17)));
    let u = dot(q, over); let v = dot(q, along);
    if (drag > 0.0) { o.fine += mid * drag * noise(vec3f(u * 17.0, v * 1.6, id.x + id.y * 3.0 + id.z * 7.0)) * (1.0 - smoothstep(0.12, 0.4, pixel * 17.0)) * 0.03; }
    if (printed) {
      let whorl = length(vec2f(u, v * 0.55 + 0.35)) + 0.03 * noise(p * 4.0);
      o.fine += sin(whorl * 95.0) * (1.0 - smoothstep(0.12, 0.42, pixel * 95.0 / 6.2831)) * smoothstep(-0.1, 0.5, noise(p * 2.3 + 8.0)) * (1.0 - smoothstep(0.08, 0.2, best)) * mid * 0.045;
    }
  }
  o.h = -log(sum + 0.2) / 8.0 * 1.5;
  return o;
}
fn hand(p: vec3f, per_pixel: f32) -> Dabs {
  let turn = mat3x3f(0.73, 0.42, -0.54, -0.61, 0.75, -0.24, 0.31, 0.51, 0.8);   // off the axes, or a flat side shows the rows the dabs come in
  let s = ob.marks.z; let pixel = per_pixel * s; let squash = vec3f(1.3, 0.85, 1.15);
  var o = turn * ((p + ob.more.x) * s);
  o += 0.34 * vec3f(noise(o * 0.8), noise(o * 0.8 + 9.0), noise(o * 0.8 + 21.0));
  let nick = smoothstep(0.55, 0.8, noise(o * 5.3)) * smoothstep(0.1, 0.5, noise(o * 0.9 + 33.0));
  let worked = smoothstep(-0.55, 0.5, noise(o * 0.55 + 71.0)); let big = mix(0.25, 1.0, worked); let small = 0.22 * mix(1.0, 0.3, worked); let k = ob.marks.x * 6.0;
  let a = dabs(o * squash, pixel); let b = dabs(o * 2.7 + 5.0, pixel * 2.7);
  var r: Dabs;
  r.slope = ((big * squash * a.slope + small * 2.7 * b.slope) * turn) * s * k;
  r.fine = (big * a.fine + small * b.fine - 0.10 * nick) * k;
  r.h = (big * a.h + small * b.h) * k + r.fine;
  return r;
}
// Traces of other clay left on the fingers, dragged out thin.
fn smear(color: vec3f, p: vec3f) -> vec3f {
  let q = (p + ob.more.x) * ob.marks.z;
  let much = smoothstep(0.42, 0.75, noise(vec3f(q.x * 0.5 + noise(q * 0.7) * 0.9, q.y * 1.5 + q.x * 0.8 + noise(q * 0.6 + 5.0), q.z * 0.5) + 60.0)) * smoothstep(0.0, 0.5, noise(q * 0.5 + 80.0));
  return mix(color, mix(vec3f(0.95, 0.9, 0.82), color, 0.45), much * 0.2 * ob.body.w * (0.6 + 0.4 * noise(q * vec3f(9.0, 3.0, 3.0))));
}

// ---- Light.

fn schlick(f0: f32, dot_vh: f32) -> f32 { let f = exp2((-5.55473 * dot_vh - 6.98316) * dot_vh); return f0 * (1.0 - f) + f; }
fn ggx(l: vec3f, v: vec3f, n: vec3f, roughness: f32) -> f32 {
  let a = roughness * roughness; let a2 = a * a; let h = normalize(l + v);
  let nl = saturate(dot(n, l)); let nv = saturate(dot(n, v)); let nh = saturate(dot(n, h));
  let vis = 0.5 / max(nl * sqrt(a2 + (1.0 - a2) * nv * nv) + nv * sqrt(a2 + (1.0 - a2) * nl * nl), 1e-6);
  let d = nh * nh * (a2 - 1.0) + 1.0;
  return schlick(0.04, saturate(dot(v, h))) * vis * a2 / (PI * d * d);
}
fn fuzz(l: vec3f, v: vec3f, n: vec3f, roughness: f32) -> f32 {
  let nl = saturate(dot(n, l)); let nv = saturate(dot(n, v)); let nh = saturate(dot(n, normalize(l + v)));
  let inv = 1.0 / (roughness * roughness);
  let d = (2.0 + inv) * pow(max(1.0 - nh * nh, 0.0078125), inv * 0.5) / (2.0 * PI);
  return d * saturate(1.0 / (4.0 * (nl + nv - nl * nv)));
}
// How much of the fog's colour lies over something this far off.
fn fogged(depth: f32) -> f32 {
  if (fr.fog.w < 0.5) { return 0.0; }
  return smoothstep(fr.fog_from.x, fr.fog_from.y, depth);
}
struct Lit { diffuse: vec3f, specular: vec3f, sheen: vec3f, coat: vec3f }

@fragment fn fs(v: VOut, @builtin(front_facing) front: bool) -> @location(0) vec4f {
  let to_eye = normalize(v.view);
  let fog = fogged(v.view.z);
  if (LOOK == 3u) { return vec4f(mix(ob.color.rgb * v.color, fr.fog.rgb, fog), ob.color.a); }
  if (LOOK == 2u) { return vec4f(ob.color.rgb * v.color * pow(abs(dot(normalize(v.normal), to_eye)), ob.more.z) * ob.more.y * (1.0 - fog), 1.0); }

  let is_clay = LOOK != 1u;
  var smooth_n = normalize(v.normal);
  if (DOUBLE_SIDED && !front) { smooth_n = -smooth_n; }
  let turn = max(abs(dpdx(smooth_n)), abs(dpdy(smooth_n))); let geometry_rough = max(turn.x, max(turn.y, turn.z));
  var n = smooth_n; var color = ob.color.rgb * v.color; var rough = ob.surface.x;

  if (is_clay) {
    let s = ob.marks.z; let detail = ob.marks.x;
    let cx = dpdx(v.clay); let cy = dpdy(v.clay);
    if (ob.body.x > 0.0) { color *= 1.0 + ob.body.x * (0.10 * fbm(v.clay * s * 0.6 + 4.0) - 0.03 * smoothstep(0.3, 0.9, noise(v.clay * s * 3.0))); }
    var h: f32; var dh: vec2f;
    if (LOOK == 4u) {
      let d = hand(v.clay, length(cx) + length(cy));
      h = d.h;
      // The cap is for a sliver of surface seen edge on, which is not a cliff.
      dh = (vec2f(dot(d.slope, cx), dot(d.slope, cy)) + vec2f(dpdx(d.fine), dpdy(d.fine))) * min(1.0, 0.03 / (length(cx) + length(cy)));
      color = smear(color, v.clay);
    } else {
      h = height(v.clay, length(abs(cx) + abs(cy)) * s * 0.9 * 1.8 * 74.0 / 6.2831);
      dh = vec2f(dpdx(h), dpdy(h));
    }
    if (ob.body.z > 0.0) { color *= 1.0 - ob.body.z * 0.42 * (1.0 - smoothstep(-0.9, 1.1, h / max(detail, 1e-5))); }
    rough = clamp(rough + 0.14 * fbm(v.clay * s * 0.7 + 1.3), 0.08, 1.0);
    // The marks turn the light, not the surface.
    let sx = dpdx(-v.view); let sy = dpdy(-v.view); let r1 = cross(sy, n); let r2 = cross(n, sx); let det = dot(sx, r1);
    if (abs(det) >= 1e-10) {
      var grad = sign(det) * (dh.x * r1 + dh.y * r2);
      if (LOOK == 4u) {
        grad *= smoothstep(0.12, 0.6, dot(n, to_eye));   // marks on a surface that turns away would flash
        grad /= max(1.0, length(grad) / (abs(det) * 0.55 + 1e-12));
      }
      n = normalize(abs(det) * n - grad);
    }
  }
  rough = min(max(rough, 0.0525) + geometry_rough, 1.0);
  let coat = ob.surface.y; let coat_rough = min(max(ob.surface.z, 0.0525) + geometry_rough, 1.0);

  var lit: Lit;
  let lamp = shadow(v.shadow, v.at.xy);
  for (var i = 0; i < 2; i++) {
    var l = fr.key_dir.xyz; var c = fr.key.rgb * lamp;
    if (i == 1) { l = fr.rim_dir.xyz; c = fr.rim.rgb; }
    var into = vec3f(0.0);
    // Light goes a little way into clay and comes out coloured, so the edge of its shadow is a warm turn, not a line.
    if (LOOK == 4u) { into = 0.05 + 0.3 * color; }
    let irradiance = saturate((dot(n, l) + into) / (1.0 + into)) * c;
    lit.diffuse += irradiance * color / PI;
    lit.specular += irradiance * ggx(l, to_eye, n, rough);
    if (ob.sheen.w > 0.0) { lit.sheen += irradiance * ob.sheen.rgb * fuzz(l, to_eye, n, clamp(ob.sheen.w, 0.07, 1.0)); }
    if (coat > 0.0) { lit.coat += saturate(dot(smooth_n, l)) * c * ggx(l, to_eye, smooth_n, coat_rough); }
  }
  lit.diffuse += mix(fr.ground.rgb, fr.sky.rgb, 0.5 * dot(n, fr.up.xyz) + 0.5) * color / PI;
  let facing = dot(n, to_eye);
  if (is_clay) {
    // At the very edge of a shape the highlights run away, and one white pixel becomes a glowing bead in the lens.
    let rim = smoothstep(0.0, 0.3, facing);
    lit.specular = min(lit.specular, vec3f(1.5)) * rim;
    lit.coat = min(lit.coat, vec3f(3.0)) * rim;
    lit.sheen = min(lit.sheen, vec3f(1.0));
  }
  var out = lit.diffuse + lit.specular;
  if (ob.sheen.w > 0.0) { out = out * (1.0 - 0.157 * max(ob.sheen.r, max(ob.sheen.g, ob.sheen.b))) + lit.sheen; }
  if (coat > 0.0) { out = out * (1.0 - coat * schlick(0.04, saturate(dot(smooth_n, to_eye)))) + lit.coat * coat; }
  if (is_clay) {
    // Wax: light soaks a little way into clay, so its shade is a deeper colour rather than grey, and its edges glow.
    let wax = ob.body.y; let lum = dot(out, vec3f(0.2126, 0.7152, 0.0722));
    out = max(mix(vec3f(lum), out, 1.0 + 0.3 * wax * (1.0 - smoothstep(0.02, 0.55, lum))), vec3f(0.0));
    let away = 1.0 - saturate(facing);
    out += wax * 0.10 * color * color * away * away * (0.4 + lum);
  }
  return vec4f(mix(out, fr.fog.rgb, fog), ob.color.a);
}
