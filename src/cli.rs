//! The command: stills, contact sheets, MP4, WebP and GIF, a live window, 3D models, and checks.

use crate::export::{Export, to_glb, to_obj};
use crate::gpu::{Gpu, Shot};
use crate::kit::LIGHT_NAMES;
use crate::scene::{Look, ROOT, hex_of};
use crate::stage::{Film, Stage};
use glam::DVec3;
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode, Stdio};
use std::time::Instant;

const HELP: &str = "\
Render a clay scene: stills, a contact sheet of poses, MP4, WebP and GIF, a live window, or a 3D model.

  claymation <scene> [options]
  claymation --list                 the scenes there are

What to make (an MP4 if you name nothing):
  --play                 play it in a window
  --still [1.5|end]      one PNG, at a second or at the last frame of the loop
  --sheet [6]            that many poses on one PNG
  --mp4 --webp --gif     a film; needs ffmpeg on the PATH
  --frames               every frame as a PNG in <out>-frames/
  --glb                  a 3D model with camera and motion, or one pose with --at
  --obj                  one pose as .obj and .mtl, colours baked into the vertices
  --stats                which pieces cost most to sculpt and to draw
  --loopcheck            whether the loop jumps where it wraps

How:
  --out out/name         where to, without an ending
  --size hd              hd, fullhd, 4k, square, post, reel, small or 1280x720
  --width 640            how wide a WebP or GIF is
  --seconds 4 --fps 12
  --light golden         studio, morning, golden, overcast, rainy, night, candle or snow
  --nolens               no blur, vignette or grain
  --grain 0              how much film grain
  --ss 2                 draw this many times larger (1 to 8) and average down
  --crop x,y,w,h         with --still: only that box, drawn --ss times larger, to check a detail
  --clear                nothing behind the clay: see-through stills, frames and WebP
  --fast                 larger PNGs, written sooner
  --at 1.5               the second to export
  --set                  export the backdrop too
  --scale 0.05           scene units to metres";

const OPTS: [&str; 29] = [
    "help", "version", "list", "play", "still", "sheet", "mp4", "webp", "gif", "width", "out", "size", "seconds", "fps", "light", "nolens", "grain", "ss", "frames", "stats", "crop", "loopcheck",
    "clear", "fast", "glb", "obj", "at", "set", "scale",
];
/// These take a value; the ones in [`MAY`] can do without.
const TAKE: [&str; 11] = ["width", "out", "size", "seconds", "fps", "light", "grain", "ss", "crop", "at", "scale"];
const MAY: [&str; 2] = ["still", "sheet"];
const SIZES: [(&str, (u32, u32)); 7] =
    [("hd", (1280, 720)), ("fullhd", (1920, 1080)), ("4k", (3840, 2160)), ("square", (1080, 1080)), ("post", (1080, 1350)), ("reel", (1080, 1920)), ("small", (640, 360))];

/// Run the command over the films you give it. A program of your own can call this with its own films. In a browser
/// there is no command: the first film plays on the page, or the one the address names (`?film=bunny`).
pub fn main(films: &[Film]) -> ExitCode {
    #[cfg(target_arch = "wasm32")]
    return crate::player::on_page(films);
    #[cfg(not(target_arch = "wasm32"))]
    match run(films, std::env::args().skip(1).collect()) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut prev = std::mem::replace(&mut row[0], i + 1);
        for (j, y) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = (cur + 1).min(row[j] + 1).min(prev + (x != *y) as usize);
            prev = cur;
        }
    }
    row[b.len()]
}
fn nearest<'a>(word: &str, all: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    all.map(|k| (distance(word, k), k)).filter(|(d, _)| *d <= 2).min().map(|(_, k)| k)
}

#[derive(Debug, Default)]
struct Args {
    scene: Option<String>,
    given: HashMap<String, Option<String>>,
}
impl Args {
    fn parse(words: Vec<String>) -> Result<Self, String> {
        let (mut a, mut words) = (Args::default(), words.into_iter().peekable());
        while let Some(w) = words.next() {
            let w = match w.as_str() {
                "-h" => "--help".into(),
                "-v" | "-V" => "--version".into(),
                _ => w,
            };
            let Some(name) = w.strip_prefix("--") else {
                if let Some(first) = &a.scene {
                    return Err(format!("One scene at a time: {first} or {w}?"));
                }
                a.scene = Some(w);
                continue;
            };
            let (name, mut value) = name.split_once('=').map_or((name, None), |(n, v)| (n, Some(v.to_string())));
            if !OPTS.contains(&name) {
                let near = nearest(name, OPTS.into_iter()).map_or(String::new(), |k| format!(" Did you mean --{k}?"));
                return Err(format!("Unknown option --{name}.{near}"));
            }
            let (takes, may) = (TAKE.contains(&name), MAY.contains(&name));
            if value.is_some() && !takes && !may {
                return Err(format!("--{name} takes no value"));
            }
            if value.is_none() && takes {
                value = Some(words.next_if(|v| !v.starts_with("--")).ok_or_else(|| format!("--{name} needs a value"))?);
            }
            // `--still breakfast`: the scene, not a time.
            if value.is_none() && may {
                value = words.next_if(|v| v == "end" || v.parse::<f64>().is_ok());
            }
            a.given.insert(name.to_string(), value);
        }
        Ok(a)
    }
    fn has(&self, name: &str) -> bool {
        self.given.contains_key(name)
    }
    fn get(&self, name: &str) -> Option<&str> {
        self.given.get(name)?.as_deref()
    }
    fn number(&self, name: &str, ok: fn(f64) -> bool, want: &str) -> Result<Option<f64>, String> {
        let Some(v) = self.get(name) else { return Ok(None) };
        v.parse::<f64>().ok().filter(|n| n.is_finite() && ok(*n)).map(Some).ok_or_else(|| format!("--{name} must be {want}, not {v}"))
    }
}

fn parse_size(v: &str) -> Option<(u32, u32)> {
    if let Some((_, s)) = SIZES.iter().find(|(n, _)| *n == v) {
        return Some(*s);
    }
    let (w, h) = v.split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?)).filter(|(w, h)| *w > 0 && *h > 0)
}

pub fn write_png(to: &Path, w: u32, h: u32, rgba: &[u8], fast: bool) -> Result<(), String> {
    let fail = |e: &dyn std::fmt::Display| format!("{}: {e}", to.display());
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(to).map_err(|e| fail(&e))?), w, h);
    e.set_color(png::ColorType::Rgba);
    e.set_compression(if fast { png::Compression::NoCompression } else { png::Compression::Fast });
    let mut out = e.write_header().map_err(|e| fail(&e))?;
    out.write_image_data(rgba).map_err(|e| fail(&e))?;
    out.finish().map_err(|e| fail(&e))
}

fn run(films: &[Film], words: Vec<String>) -> Result<ExitCode, String> {
    let a = Args::parse(words)?;
    if a.has("version") {
        println!("{}", env!("CARGO_PKG_VERSION"));
        return Ok(ExitCode::SUCCESS);
    }
    if a.has("list") {
        films.iter().for_each(|f| println!("{:<14} {}", f.name, f.about));
        return Ok(ExitCode::SUCCESS);
    }
    let film = match &a.scene {
        _ if a.has("help") => None,
        // A program with one film of its own needs no name for it.
        None if films.len() == 1 => films.first(),
        None => None,
        Some(name) => {
            let base = Path::new(name).file_stem().map_or(name.clone(), |s| s.to_string_lossy().replace('_', "-"));
            let near = || nearest(&base, films.iter().map(|f| f.name)).map_or(String::new(), |k| format!(" Did you mean {k}?"));
            let all = || films.iter().map(|f| f.name).collect::<Vec<_>>().join(", ");
            Some(films.iter().find(|f| f.name == base).ok_or_else(|| format!("No scene called {name}.{} There are {}.", near(), all()))?)
        }
    };
    let Some(film) = film else {
        println!("{HELP}");
        return Ok(ExitCode::SUCCESS);
    };

    let positive = |v: f64| v > 0.0;
    let mut meta = (film.meta)();
    if let Some(s) = a.get("size") {
        let names = SIZES.map(|(n, _)| n).join(", ");
        meta.size = parse_size(s).ok_or_else(|| format!("Unknown --size {s}. Use {names} or WxH."))?;
    }
    meta.fps = a.number("fps", positive, "a positive number")?.unwrap_or(meta.fps);
    let own = meta.seconds;
    let seconds = a.number("seconds", positive, "a positive number")?.unwrap_or(own);
    if let Some(l) = a.get("light") {
        meta.light = LIGHT_NAMES.into_iter().find(|n| *n == l).ok_or_else(|| format!("Unknown --light {l}. Use {}.", LIGHT_NAMES.join(", ")))?;
    }
    let grain = a.number("grain", |v| v >= 0.0, "zero or more")?;
    if a.has("nolens") {
        meta.lens = None;
    }
    if let (Some(l), Some(g)) = (&mut meta.lens, grain) {
        l.grain = g;
    }
    let clear = a.has("clear");
    if clear && ["mp4", "gif", "crop", "sheet", "play"].iter().any(|k| a.has(k)) {
        return Err("--clear works with --still and --webp (or --frames)".into());
    }
    if a.has("crop") && !a.has("still") {
        return Err("--crop goes with --still".into());
    }
    let sheet = a.number("sheet", |v| v.fract() == 0.0 && (1.0..=600.0).contains(&v), "a whole number from 1 to 600")?.unwrap_or(6.0) as usize;
    let soft = meta.lens.is_none() || a.has("crop");
    let ss = a.number("ss", |v| v.fract() == 0.0 && (1.0..=8.0).contains(&v), "a whole number from 1 to 8")?.unwrap_or(if soft { 2.0 } else { 1.0 }) as u32;
    let small = a.number("width", |v| v.fract() == 0.0 && (2.0..=16384.0).contains(&v), "a whole number of pixels, 2 or more")?.unwrap_or(meta.size.0.min(640) as f64) as u32;
    let at = a.number("at", |v| v >= 0.0, "zero or more")?;
    let scale = a.number("scale", positive, "a positive number")?.unwrap_or(1.0);
    let end = (seconds * meta.fps).round().max(1.0) as usize;
    let still = match a.get("still") {
        _ if !a.has("still") => None,
        None => Some(meta.still),
        Some("end") => Some((end - 1) as f64 / meta.fps),
        Some(_) => a.number("still", |v| v >= 0.0, "seconds or \"end\"")?,
    };

    let out = a.get("out").map_or_else(|| Path::new("out").join(film.name), PathBuf::from);
    if let Some(dir) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    if a.has("play") {
        return crate::player::play(film, meta, &out).map(|()| ExitCode::SUCCESS);
    }

    let (w, h) = meta.size;
    let started = Instant::now();
    let mut stage = Stage::new(film, meta, w as f64 / h as f64)?;
    let built = started.elapsed().as_secs_f64();
    if clear {
        stage.clear();
    }
    let ending = |e: &str| PathBuf::from(format!("{}{e}", out.display()));

    if a.has("glb") || a.has("obj") {
        let name = out.file_name().map_or("clay".into(), |n| n.to_string_lossy().into_owned());
        let o = Export { at, set: a.has("set"), scale, name };
        let put = |to: &Path, data: &[u8]| std::fs::write(to, data).map_err(|e| format!("{}: {e}", to.display()));
        let posed = at.unwrap_or(stage.meta.still);
        if a.has("glb") {
            let (data, to) = (to_glb(&mut stage, &o), ending(".glb"));
            put(&to, &data)?;
            let what = if at.is_none() { format!("{own} s of motion at {} fps", stage.meta.fps) } else { format!("posed at {posed} s") };
            println!("glb {} ({:.1} MB, {what})", to.display(), data.len() as f64 / 1e6);
        }
        if a.has("obj") {
            stage.pose(posed);
            let (obj, mtl) = to_obj(&stage.scene, &Export { name: o.name.replace(char::is_whitespace, "_"), ..o.clone() });
            // The .obj names its .mtl, which must therefore have no spaces.
            let beside = out.with_file_name(format!("{}.mtl", o.name.replace(char::is_whitespace, "_")));
            put(&ending(".obj"), obj.as_bytes())?;
            put(&beside, mtl.as_bytes())?;
            println!("obj {} + {} ({:.1} MB, posed at {posed} s)", ending(".obj").display(), beside.display(), obj.len() as f64 / 1e6);
        }
        return Ok(ExitCode::SUCCESS);
    }
    if a.has("stats") {
        stats(&mut stage, built, seconds);
        return Ok(ExitCode::SUCCESS);
    }

    let mut gpu = Gpu::new()?;
    let big = w.max(h) as u64 * ss as u64;
    if big > gpu.max_size() as u64 {
        return Err(format!("{w}x{h} at --ss {ss} is {big} pixels across, and {} draws {} at most. Use a smaller --size or --ss.", gpu.name, gpu.max_size()));
    }
    if a.has("loopcheck") {
        return loopcheck(&mut stage, &mut gpu, end);
    }
    let fast = a.has("fast");
    if let Some(t) = still {
        if let Some(c) = a.get("crop") {
            let n: Vec<u32> = c.split(',').filter_map(|v| v.trim().parse().ok()).collect();
            let inside = |n: &[u32]| n.len() == 4 && c.split(',').count() == 4 && n[2] > 0 && n[3] > 0 && n[0] as u64 + n[2] as u64 <= w as u64 && n[1] as u64 + n[3] as u64 <= h as u64;
            if !inside(&n) {
                return Err(format!("--crop takes x,y,w,h inside the {w}x{h} picture, like --crop 600,200,320,180"));
            }
            let [x, y, cw, ch] = [n[0] * ss, n[1] * ss, n[2] * ss, n[3] * ss];
            stage.pose(t);
            let px = gpu.shoot(&stage.scene, &stage.shot(w * ss, h * ss))?;
            let row = |j: u32| ((j * w * ss + x) * 4) as usize;
            let cut: Vec<u8> = (y..y + ch).flat_map(|j| &px[row(j)..row(j) + cw as usize * 4]).copied().collect();
            write_png(&ending("-crop.png"), cw, ch, &cut, fast)?;
            println!("crop {} ({c}, drawn {ss}x: {cw}x{ch}) at {t:.3} s", ending("-crop.png").display());
        } else {
            let px = stage.shoot(&mut gpu, t, w, h, ss)?;
            write_png(&ending(".png"), w, h, &px, fast)?;
            println!("still {} ({w}x{h}) at {t:.3} s in {:.1} s", ending(".png").display(), started.elapsed().as_secs_f64());
        }
        return Ok(ExitCode::SUCCESS);
    }
    if a.has("sheet") {
        let cols = sheet.min(3);
        let (tw, th) = ((w as usize / cols).max(1), (h as usize / cols).max(1));
        let (bw, bh) = (tw * cols, th * sheet.div_ceil(cols));
        let mut page = vec![0u8; bw * bh * 4];
        for i in 0..sheet {
            // Drawn small rather than thinned out, so nothing sparkles.
            let px = stage.shoot(&mut gpu, seconds * i as f64 / sheet as f64, tw as u32, th as u32, ss.max(2))?;
            for (y, row) in px.chunks(tw * 4).enumerate() {
                let to = (((i / cols) * th + y) * bw + (i % cols) * tw) * 4;
                page[to..to + tw * 4].copy_from_slice(row);
            }
        }
        write_png(&ending("-sheet.png"), bw as u32, bh as u32, &page, fast)?;
        println!("sheet {} ({sheet} poses over {seconds} s)", ending("-sheet.png").display());
        return Ok(ExitCode::SUCCESS);
    }

    let (frames, webp, gif) = (a.has("frames"), a.has("webp") || clear && !a.has("frames"), a.has("gif"));
    let mp4 = a.has("mp4") || !(clear || webp || gif || frames);
    if mp4 && (w % 2 == 1 || h % 2 == 1) {
        return Err(format!("An MP4 needs an even width and height, not {w}x{h}"));
    }
    let mut encoders = vec![];
    let input = [w, h].map(|v| v.to_string()).join("x");
    let mut encode = |kind: &'static str, args: &[&str]| -> Result<(), String> {
        let to = ending(&format!(".{kind}"));
        let mut c = Command::new("ffmpeg");
        c.args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &input, "-r", &stage.meta.fps.to_string(), "-i", "pipe:0"]).args(args).arg(&to);
        let child = c.stdin(Stdio::piped()).stdout(Stdio::null()).spawn().map_err(|e| format!("ffmpeg would not start ({e}). It makes the {kind}: install it, or use --frames or --still."))?;
        encoders.push(Encoder { kind, to, child: Some(child) });
        Ok(())
    };
    let shrink = format!("scale={small}:-2:flags=lanczos");
    if mp4 {
        // 24 fps, each pose held, so players and sites that dislike 12 take it.
        encode("mp4", &["-vf", "fps=24", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "17", "-movflags", "+faststart"])?;
    }
    if webp {
        let vf = if clear { format!("premultiply=inplace=1,{shrink},unpremultiply=inplace=1") } else { shrink.clone() };
        encode("webp", &["-vf", &vf, "-pix_fmt", if clear { "bgra" } else { "yuv420p" }, "-c:v", "libwebp_anim", "-quality", "75", "-loop", "0"])?;
    }
    if gif {
        let vf = format!("{shrink},split[a][b];[a]palettegen=max_colors=192:stats_mode=full[p];[b][p]paletteuse=dither=sierra2_4a");
        encode("gif", &["-vf", &vf, "-loop", "0"])?;
    }
    let dir = ending("-frames");
    if frames {
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        // Only frames of an earlier, longer film are cleared away.
        for f in std::fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            if name.strip_prefix('f').and_then(|n| n.strip_suffix(".png")).is_some_and(|n| n.len() >= 4 && n.bytes().all(|b| b.is_ascii_digit())) {
                std::fs::remove_file(f.path()).map_err(|e| format!("{name}: {e}"))?;
            }
        }
    }
    let filming = Instant::now();
    for i in 0..end {
        let px = stage.shoot(&mut gpu, i as f64 / stage.meta.fps, w, h, ss)?;
        if frames {
            write_png(&dir.join(format!("f{i:04}.png")), w, h, &px, fast)?;
        }
        for e in &mut encoders {
            e.feed(&px)?;
        }
    }
    let kinds: Vec<String> = encoders.iter_mut().map(Encoder::finish).collect::<Result<_, _>>()?;
    println!("{end} frames{} ({:.2} s)", if frames { format!(" in {}", dir.display()) } else { String::new() }, filming.elapsed().as_secs_f64());
    kinds.iter().for_each(|k| println!("{k}"));
    Ok(ExitCode::SUCCESS)
}

/// An ffmpeg being fed frames. If anything goes wrong it is stopped and its half a film removed.
struct Encoder {
    kind: &'static str,
    to: PathBuf,
    child: Option<Child>,
}
impl Encoder {
    fn feed(&mut self, px: &[u8]) -> Result<(), String> {
        let pipe = self.child.as_mut().and_then(|c| c.stdin.as_mut()).expect("open until finished");
        pipe.write_all(px).map_err(|e| format!("ffmpeg stopped while making the {}: {e}", self.kind))
    }
    fn finish(&mut self) -> Result<String, String> {
        let child = self.child.as_mut().expect("finished once");
        drop(child.stdin.take());
        let how = child.wait().map_err(|e| e.to_string())?;
        if !how.success() {
            return Err(format!("ffmpeg could not make the {} ({how})", self.kind));
        }
        self.child = None;
        Ok(format!("{} {}", self.kind, self.to.display()))
    }
}
impl Drop for Encoder {
    fn drop(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
            let _ = std::fs::remove_file(&self.to);
        }
    }
}

/// How far the last frame is from the first, against an ordinary step between two frames.
fn loopcheck(stage: &mut Stage, gpu: &mut Gpu, n: usize) -> Result<ExitCode, String> {
    if !stage.meta.looped || n < 4 {
        println!("not a loop (it does not wrap, or is under 4 frames): nothing to check");
        return Ok(ExitCode::SUCCESS);
    }
    // Boil and grain held still, so the numbers measure the poses and not the shimmer every frame has.
    if let Some(l) = &mut stage.meta.lens {
        l.grain = 0.0;
    }
    let (w, h) = stage.meta.size;
    let fps = stage.meta.fps;
    let mut shoot = |f: usize| {
        stage.pose(f as f64 / fps);
        gpu.shoot(&stage.scene, &Shot { frame: 0, ..stage.shot(w, h) })
    };
    let mut change = |a: usize, b: usize| -> Result<f64, String> {
        let (a, b) = (shoot(a)?, shoot(b)?);
        Ok(a.iter().zip(&b).map(|(a, b)| a.abs_diff(*b) as u64).sum::<u64>() as f64 / (a.len() / 4 * 3) as f64)
    };
    let mut steps = (0..6)
        .map(|k| {
            let f = ((k as f64 + 0.5) * (n - 1) as f64 / 6.0) as usize;
            change(f, f + 1)
        })
        .collect::<Result<Vec<_>, _>>()?;
    steps.sort_by(f64::total_cmp);
    let (step, wrap) = ((steps[2] + steps[3]) / 2.0, change(n - 1, 0)?);
    let ratio = wrap / step.max(0.05);
    println!("wrap {wrap:.2} vs a typical step {step:.2} (mean change per pixel, 0-255): {ratio:.1}x");
    if ratio > 2.0 {
        println!("  ! the loop jumps where it wraps: something does not go round a whole number of times. Compare --still end with --still 0");
        return Ok(ExitCode::from(2));
    }
    println!("  loop closes");
    Ok(ExitCode::SUCCESS)
}

struct Row {
    ms: f64,
    triangles: usize,
    copies: usize,
    cell: f64,
    /// How large one sculpting cell is on screen. Under about half a pixel nobody sees the triangles.
    px: f64,
    what: String,
}
fn stats(stage: &mut Stage, built: f64, seconds: f64) {
    stage.pose(seconds.min(1.0));
    let (w, h) = stage.meta.size;
    let s = &stage.scene;
    let (mut draws, mut total) = (0, 0);
    let mut rows: HashMap<u64, Row> = HashMap::new();
    for (id, at, shows) in s.walk(ROOT) {
        let Some(m) = &s[id].mesh else { continue };
        let triangles = m.geo.triangles();
        let (lo, hi) = m.geo.extent();
        let (ax, _, _) = at.to_scale_rotation_translation();
        let size = ax.abs().max_element();
        let centre = at.transform_point3(((lo + hi) / 2.0).as_dvec3());
        let near = (centre.distance(s.camera.pos) - (hi - lo).as_dvec3().length() / 2.0 * size).max(0.05);
        let cell = m.geo.cost.as_ref().map_or(0.0, |c| c.cell);
        let px = cell * size * h as f64 / (2.0 * near * (s.camera.fov.to_radians() / 2.0).tan());
        if shows {
            draws += 1;
            total += triangles;
        }
        let p = at.transform_point3(DVec3::ZERO);
        let r = rows.entry(m.geo.id).or_insert_with(|| {
            let look = if m.mat.look == Look::Glow { " glow" } else { "" };
            let what = format!("{} #{:06x}{look} at {:.2}, {:.2}, {:.2}", s[id].name, hex_of(m.mat.color), p.x, p.y, p.z);
            Row { ms: m.geo.cost.as_ref().map_or(0.0, |c| c.ms), triangles: 0, copies: 0, cell, px: 0.0, what: what.trim().into() }
        });
        r.copies += 1;
        r.triangles += triangles;
        r.px = r.px.max(px);
    }
    let mut rows: Vec<Row> = rows.into_values().collect();
    println!("build {built:.2} s, {draws} meshes, {:.2} M triangles", total as f64 / 1e6);
    let line = |first: String, r: &Row| {
        let copies = if r.copies > 1 { format!(" (x{})", r.copies) } else { String::new() };
        let cell = if r.cell > 0.0 { format!(", cell {:.3} ({:.1} px)", r.cell, r.px) } else { String::new() };
        println!("  {first:<12} {}{copies}{cell}", r.what);
    };
    rows.sort_by(|a, b| b.ms.total_cmp(&a.ms));
    println!("slowest to sculpt (several are made at once):");
    rows.iter().take(6).filter(|r| r.ms > 0.0).for_each(|r| line(format!("{:.0} ms", r.ms), r));
    rows.sort_by_key(|r| std::cmp::Reverse(r.triangles));
    println!("most triangles:");
    rows.iter().take(6).for_each(|r| line(format!("{:.0} k", r.triangles as f64 / 1e3), r));
    let fine: Vec<&Row> = rows.iter().filter(|r| r.cell > 0.0 && r.px < 0.5 && r.triangles > 20_000).take(6).collect();
    if !fine.is_empty() {
        println!("finer than the screen shows at {w}x{h}:");
        for r in fine {
            println!("  {:<12} {}: detail {:.0} -> {:.0} looks the same", format!("{:.2} px", r.px), r.what, 1.0 / r.cell, (r.px / 0.75 / r.cell).max(20.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse(s: &str) -> Result<Args, String> {
        Args::parse(s.split_whitespace().map(String::from).collect())
    }

    #[test]
    fn options_are_read_in_any_order_and_a_scene_is_not_taken_for_a_time() {
        let a = parse("--still breakfast --size=4k --ss 2").unwrap();
        assert_eq!((a.scene.as_deref(), a.get("still"), a.get("size"), a.get("ss")), (Some("breakfast"), None, Some("4k"), Some("2")));
        assert_eq!(parse("ball --still 1.5").unwrap().get("still"), Some("1.5"));
    }
    #[test]
    fn a_misspelt_option_stops_and_suggests_the_right_one() {
        assert_eq!(parse("ball --szie 4k").unwrap_err(), "Unknown option --szie. Did you mean --size?");
        assert!(parse("ball --light").unwrap_err().contains("needs a value"));
        assert!(parse("ball --clear=1").unwrap_err().contains("takes no value"));
    }
    #[test]
    fn bad_values_stop_before_rendering() {
        let run = |s: &str| run(&crate::scenes::FILMS, s.split_whitespace().map(String::from).collect()).unwrap_err();
        assert!(run("ball --light godlen").contains("golden"));
        assert!(run("ball --size 0x4").contains("Unknown --size"));
        assert!(run("ball --fps 0").contains("positive"));
        assert!(run("ball --ss 9").contains("1 to 8"));
        assert!(run("ball --clear --mp4").contains("--clear works with"));
        assert!(run("bal").contains("Did you mean ball?"));
        for f in &crate::scenes::FILMS {
            assert!(LIGHT_NAMES.contains(&(f.meta)().light), "{}", f.name);
        }
    }
    #[test]
    fn sizes() {
        assert_eq!(parse_size("reel"), Some((1080, 1920)));
        assert_eq!(parse_size("300x200"), Some((300, 200)));
        assert_eq!(parse_size("300"), None);
    }
}
