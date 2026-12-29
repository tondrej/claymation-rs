//! `cargo web <example>`: a folder with a page, ready for any static host.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const HELP: &str = "cargo web <name>             build examples/<name>.rs for browsers, into out/web/<name>/
cargo web films              the built-in films; the page plays the one its address names: ?film=bunny

  --serve [8080]             then serve it on this computer, to try it
  --out folder               somewhere else to put it
  --title \"My game\"          what the browser's tab says";
const TARGET: &str = "wasm32-unknown-unknown";

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn run(words: Vec<String>) -> Result<(), String> {
    let (mut name, mut out, mut title, mut port) = (None, None, None, None);
    let mut words = words.into_iter().peekable();
    while let Some(w) = words.next() {
        match w.as_str() {
            "--help" | "-h" => {
                println!("{HELP}");
                return Ok(());
            }
            "--serve" => port = Some(words.next_if(|v| v.parse::<u16>().is_ok()).map_or(8080, |v| v.parse().unwrap())),
            "--out" => out = Some(PathBuf::from(words.next().ok_or("--out needs a folder")?)),
            "--title" => title = Some(words.next().ok_or("--title needs some words")?),
            _ if w.starts_with('-') || name.is_some() => return Err(format!("What is {w}?\n\n{HELP}")),
            _ => name = Some(w),
        }
    }
    let name = name.ok_or(HELP)?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if name != "films" && ![format!("{name}.rs"), format!("{name}/main.rs")].iter().any(|f| root.join("examples").join(f).is_file()) {
        return Err(format!("There is no examples/{name}.rs"));
    }

    let out = out.unwrap_or_else(|| Path::new("out").join("web").join(&name));
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    for (file, draws_with) in [("game", "webgpu"), ("fallback", "webgl")] {
        build(&root, &name, draws_with, &out, file)?;
    }
    let title = title.unwrap_or_else(|| {
        let mut words = name.replace(['_', '-'], " ");
        words[..1].make_ascii_uppercase();
        words
    });
    let title = title.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;");
    std::fs::write(out.join("index.html"), include_str!("page.html").replace("TITLE", &title)).map_err(|e| e.to_string())?;
    let size = |f: &str| std::fs::metadata(out.join(f)).map_or(0.0, |m| m.len() as f64 / 1e6);
    println!("{} ({:.1} MB, or {:.1} MB for browsers without WebGPU, before the host compresses it)", out.display(), size("game_bg.wasm"), size("fallback_bg.wasm"));
    port.map_or(Ok(()), |p| serve(&out, p))
}

/// Compile for one way of drawing, and write `<file>.js` and `<file>_bg.wasm`.
fn build(root: &Path, name: &str, draws_with: &str, out: &Path, file: &str) -> Result<(), String> {
    let films = name == "films";
    let built = Command::new(std::env::var_os("CARGO").unwrap_or("cargo".into()))
        .current_dir(root)
        .args(["build", "--package", "claymation", "--profile", "web", "--target", TARGET, "--target-dir", "target", "--no-default-features", "--features", draws_with])
        .args(if films { ["--bin", "claymation"] } else { ["--example", name] })
        .status()
        .map_err(|e| format!("cargo: {e}"))?;
    if !built.success() {
        return Err(format!("It did not build. If the {TARGET} target is missing: rustup target add {TARGET}"));
    }
    let made = root.join("target").join(TARGET).join("web");
    let wasm = if films { made.join("claymation.wasm") } else { made.join("examples").join(format!("{name}.wasm")) };
    wasm_bindgen_cli_support::Bindgen::new()
        .input_path(&wasm)
        .out_name(file)
        .typescript(false)
        .remove_name_section(true)
        .remove_producers_section(true)
        .web(true)
        .and_then(|b| b.generate(out))
        .map_err(|e| format!("{e:#}"))
}

/// Just enough of a web server to try the folder on this computer.
fn serve(dir: &Path, port: u16) -> Result<(), String> {
    let door = TcpListener::bind(("127.0.0.1", port)).map_err(|e| format!("port {port}: {e}"))?;
    println!("http://localhost:{port}/   (Ctrl+C stops it)");
    for caller in door.incoming().flatten() {
        let dir = dir.to_path_buf();
        std::thread::spawn(move || answer(caller, &dir));
    }
    Ok(())
}
fn answer(mut to: TcpStream, dir: &Path) -> Option<()> {
    let mut lines = BufReader::new(to.try_clone().ok()?).lines();
    let first = lines.next()?.ok()?;
    while lines.next()?.ok().is_some_and(|l| !l.is_empty()) {}
    let path = first.split(' ').nth(1)?.split('?').next()?;
    let (file, kind) = match path {
        "/" | "/index.html" => ("index.html", "text/html; charset=utf-8"),
        "/game.js" => ("game.js", "text/javascript"),
        "/game_bg.wasm" => ("game_bg.wasm", "application/wasm"),
        "/fallback.js" => ("fallback.js", "text/javascript"),
        "/fallback_bg.wasm" => ("fallback_bg.wasm", "application/wasm"),
        _ => ("", ""),
    };
    let body = std::fs::read(dir.join(file)).ok().filter(|_| !file.is_empty());
    let (code, body) = body.map_or(("404 Not Found", b"not here".to_vec()), |b| ("200 OK", b));
    write!(to, "HTTP/1.1 {code}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n", body.len()).ok()?;
    to.write_all(&body).ok()
}
