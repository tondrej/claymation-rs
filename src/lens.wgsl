// The camera, after the light: a macro lens with a band of sharp focus, the tone curve, vignette and film grain.
// Coordinates are y up, as the lens settings are.

struct Lens {
  res: vec2f, dir: vec2f,
  focus: f32, band: f32, blur: f32, exposure: f32,
  vignette: f32, grain: f32, seed: f32, clear: f32,
  smoothing: f32, pad0: f32, pad1: f32, pad2: f32,
}
@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var smp: sampler;
@group(0) @binding(2) var<uniform> u: Lens;

struct V { @builtin(position) at: vec4f, @location(0) uv: vec2f }
@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
  let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
  return V(vec4f(p * 2.0 - 1.0, 0.0, 1.0), p);
}
fn tap(uv: vec2f) -> vec4f { return textureSampleLevel(src, smp, vec2f(uv.x, 1.0 - uv.y), 0.0); }

// Tilt-shift, one way at a time. A Gaussian in 17 taps: with fewer, a small bright spot such as the highlight on a
// bead eye breaks up into a grid of dots.
@fragment fn tilt(v: V) -> @location(0) vec4f {
  const WEIGHTS = array(0.1263530, 0.1069555, 0.0810150, 0.0549128, 0.0333063, 0.0180769, 0.0087794, 0.0038155);
  var weights = WEIGHTS;
  let r = clamp(max(abs(v.uv.y - u.focus) - u.band, 0.0) * 4.0, 0.0, 1.0) * u.blur;
  let stp = u.dir / u.res * r * (u.res.y / 720.0) * 0.75;
  var sum = tap(v.uv);
  if (r > 0.0) {
    sum *= 0.1335712;
    for (var i = 0; i < 8; i++) { let o = stp * 0.65 * f32(i + 1); sum += (tap(v.uv + o) + tap(v.uv - o)) * weights[i]; }
  }
  return sum;
}

@fragment fn tone(v: V) -> @location(0) vec4f {
  var c = tap(v.uv);
  if (u.clear > 0.5) { c = vec4f(c.rgb / max(c.a, 0.001), c.a); }   // a see-through edge keeps its own colour through the tone curve
  // Khronos neutral.
  var x = max(c.rgb, vec3f(0.0)) * u.exposure; let start = 0.76;
  let low = min(x.r, min(x.g, x.b)); x -= select(0.04, low - 6.25 * low * low, low < 0.08);
  let peak = max(x.r, max(x.g, x.b));
  if (peak >= start) {
    let d = 1.0 - start; let top = 1.0 - d * d / (peak + d - start);
    x = mix(x * top / peak, vec3f(1.0), 1.0 - 1.0 / (0.15 * (peak - top) + 1.0));
  }
  return vec4f(select(1.055 * pow(max(x, vec3f(0.0)), vec3f(0.41666)) - 0.055, x * 12.92, x <= vec3f(0.0031308)), c.a);
}

fn luma(c: vec4f) -> f32 { return dot(c.rgb, vec3f(0.299, 0.587, 0.114)); }
// Dark clay in front of bright paper keeps steps along its edge, because the samples are averaged before the tone curve.
// So look which way an edge runs and average along it (the short form of FXAA, by Timothy Lottes).
fn smoothed(uv: vec2f) -> vec4f {
  let px = 1.0 / u.res; let m = tap(uv);
  if (u.smoothing < 0.5) { return m; }
  let a = luma(tap(uv + px * vec2f(-0.5, -0.5))); let b = luma(tap(uv + px * vec2f(0.5, -0.5)));
  let c = luma(tap(uv + px * vec2f(-0.5, 0.5))); let d = luma(tap(uv + px * vec2f(0.5, 0.5))); let l = luma(m);
  let lo = min(l, min(min(a, b), min(c, d))); let hi = max(l, max(max(a, b), max(c, d)));
  if (hi - lo < max(0.04, hi * 0.1)) { return m; }
  var dir = vec2f((c + d) - (a + b), (a + c) - (b + d));
  dir = clamp(dir / (min(abs(dir.x), abs(dir.y)) + max((a + b + c + d) * 0.03, 0.008)), vec2f(-4.0), vec2f(4.0)) * px;
  let near = 0.5 * (tap(uv - dir * 0.1667) + tap(uv + dir * 0.1667));
  let far = 0.5 * near + 0.25 * (tap(uv - dir * 0.5) + tap(uv + dir * 0.5));
  let f = luma(far);
  return select(far, near, f < lo || f > hi);
}
fn speck(p: vec2f) -> f32 { return fract(sin(dot(p, vec2f(12.9898, 78.233)) + u.seed) * 43758.5453); }
@fragment fn finish(v: V) -> @location(0) vec4f {
  let c = smoothed(v.uv);
  var q = v.uv - 0.5; q.x *= u.res.x / u.res.y;
  let rgb = c.rgb * (1.0 - u.vignette * smoothstep(0.35, 1.05, length(q))) + (speck(floor(v.uv * u.res)) - 0.5) * u.grain;
  return vec4f(rgb, select(1.0, c.a, u.clear > 0.5));
}
