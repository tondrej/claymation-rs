//! Plays a film or a game live, in a window or on a web page.

use crate::gpu::Gpu;
use crate::stage::{Film, Meta, Stage};
use glam::{DVec2, DVec3};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use web_time::{Duration, Instant};
use winit::application::ApplicationHandler;
#[cfg(not(target_arch = "wasm32"))]
use winit::dpi::LogicalSize;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};
use winit::window::{Window, WindowId};

pub const KEYS: &str = "Space pauses, the arrows step a frame, drag to look round, scroll to come closer, R to go back, S saves a picture, Esc closes";

/// A picture this size, once the graphics device has answered. A browser only does so later.
type Opened = Result<View, String>;

struct Player {
    film: Film,
    meta: Meta,
    save: PathBuf,
    door: EventLoopProxy<Opened>,
    asked: bool,
    view: Option<View>,
    failed: Option<String>,
}
struct View {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    gpu: Gpu,
    stage: Stage,
    playing: bool,
    last: Instant,
    /// How many pictures the page has shown, up to the few that matter.
    #[cfg(target_arch = "wasm32")]
    shown: u32,
    /// How long pictures take here, and so how large they should be.
    #[cfg(target_arch = "wasm32")]
    timing: page::Timing,
    /// The picture on the screen is out of date, whatever the game says.
    stale: bool,
    /// When to draw again if the screen would not take the last picture.
    again: Option<Instant>,
    pointer: DVec2,
    dragging: bool,
    /// How far the viewer has gone round, up and closer.
    orbit: DVec3,
}

/// Play a film in a window until it is closed. `save` is where pictures go, without an ending.
#[cfg(not(target_arch = "wasm32"))]
pub fn play(film: &Film, meta: Meta, save: &Path) -> Result<(), String> {
    let events = EventLoop::with_user_event().build().map_err(|e| e.to_string())?;
    let mut player = Player::new(film, meta, save, events.create_proxy());
    events.run_app(&mut player).map_err(|e| e.to_string())?;
    player.failed.map_or(Ok(()), Err)
}

/// Play on the web page we are in: the film its address names, or the first.
#[cfg(target_arch = "wasm32")]
pub fn on_page(films: &[Film]) -> std::process::ExitCode {
    use winit::platform::web::EventLoopExtWebSys;
    std::panic::set_hook(Box::new(|p| page::fail(&p.to_string())));
    let wanted = page::film();
    let film = wanted.as_deref().and_then(|w| films.iter().find(|f| f.name == w)).or(films.first());
    match (film, EventLoop::with_user_event().build()) {
        (Some(film), Ok(events)) => {
            let player = Player::new(film, (film.meta)(), Path::new(""), events.create_proxy());
            events.spawn_app(player);
        }
        (None, _) => page::fail("there is no film to play"),
        (_, Err(e)) => page::fail(&e.to_string()),
    }
    std::process::ExitCode::SUCCESS
}
#[cfg(target_arch = "wasm32")]
pub fn play(_: &Film, _: Meta, _: &Path) -> Result<(), String> {
    Err("a page plays by itself".into())
}

/// The page round the canvas. It has a canvas called "clay", and a "note" to read while the clay is being made.
#[cfg(target_arch = "wasm32")]
mod page {
    use crate::gpu::Gpu;
    use crate::pace::Pace;
    use std::sync::{Arc, Mutex};
    use web_sys::wasm_bindgen::JsCast;
    use web_time::Instant;

    /// How long pictures take, from handing one over until the device has drawn it.
    pub struct Timing {
        pub pace: Pace,
        /// The next picture should have another size.
        pub resize: bool,
        waiting: u32,
        last_wanted: Instant,
        done: Arc<Mutex<Vec<f64>>>,
        /// `?fps` in the address: show the numbers in a corner. For each picture: when it was sent.
        meter: Option<Vec<Instant>>,
    }
    impl Timing {
        pub fn new() -> Self {
            // A phone starts small, and gets larger pictures once it has shown that it can draw them.
            let phone = web_sys::window().and_then(|w| w.match_media("(pointer: coarse)").ok()?).is_some_and(|m| m.matches());
            let search = web_sys::window().and_then(|w| w.location().search().ok()).unwrap_or_default();
            let meter = search.trim_start_matches('?').split('&').any(|p| p == "fps").then(Vec::new);
            Timing { pace: Pace::new(if phone { 0.6e6 } else { f64::INFINITY }), resize: false, waiting: 0, last_wanted: Instant::now(), done: Default::default(), meter }
        }
        /// The game has something new to show.
        pub fn wanted(&mut self) {
            let now = Instant::now();
            self.pace.wanted((now - std::mem::replace(&mut self.last_wanted, now)).as_secs_f64() * 1e3);
        }
        /// A picture has been handed over.
        pub fn sent(&mut self, gpu: &Gpu, (w, h): (u32, u32)) {
            self.waiting += 1;
            let (now, done) = (Instant::now(), self.done.clone());
            gpu.queue.on_submitted_work_done(move || done.lock().unwrap().push(now.elapsed().as_secs_f64() * 1e3));
            if let Some(sent) = &mut self.meter {
                sent.push(now);
                sent.retain(|t| t.elapsed().as_secs_f64() < 2.0);
                if let Some(m) = find("meter") {
                    m.set_text_content(Some(&format!("{w} x {h}, {:.0} ms, {:.0} a second, {}", self.pace.usual, sent.len() as f64 / 2.0, gpu.name)));
                    let _ = m.remove_attribute("hidden");
                }
            }
        }
        /// See what has been drawn.
        pub fn look(&mut self, gpu: &Gpu, (w, h): (u32, u32)) {
            let _ = gpu.device.poll(wgpu::PollType::Poll); // WebGL only tells when asked
            let done = std::mem::take(&mut *self.done.lock().unwrap());
            self.waiting -= done.len() as u32;
            for ms in done {
                self.resize |= self.pace.took(ms, w as f64 * h as f64);
            }
        }
        pub fn behind(&self) -> bool {
            self.waiting >= 2
        }
    }
    fn find(id: &str) -> Option<web_sys::Element> {
        web_sys::window()?.document()?.get_element_by_id(id)
    }
    pub fn canvas() -> Option<web_sys::HtmlCanvasElement> {
        find("clay")?.dyn_into().ok()
    }
    pub fn film() -> Option<String> {
        let search = web_sys::window()?.location().search().ok()?;
        search.trim_start_matches('?').split('&').find_map(|p| p.strip_prefix("film=")).map(String::from)
    }
    pub fn ready() {
        if let Some(n) = find("note") {
            let _ = n.set_attribute("hidden", ""); // still there to say what went wrong later
        }
    }
    pub fn focus() {
        if let Some(c) = canvas() {
            let _ = c.focus(); // so that keys work before the first click
        }
    }
    pub fn fail(why: &str) {
        web_sys::console::error_1(&why.into());
        if let Some(n) = find("note") {
            n.set_text_content(Some(&format!("This stopped working: {why}")));
            let _ = n.remove_attribute("hidden");
        }
    }
}

/// How large to draw for a window of this size, with no more pixels than this.
fn drawn(s: PhysicalSize<u32>, limit: u32, pixels: f64) -> (u32, u32) {
    let (w, h) = (s.width.max(1) as f64, s.height.max(1) as f64);
    let k = (pixels / (w * h)).sqrt().min(limit as f64 / w.max(h)).min(1.0);
    (((w * k) as u32).max(1), ((h * k) as u32).max(1))
}

impl Player {
    fn new(film: &Film, meta: Meta, save: &Path, door: EventLoopProxy<Opened>) -> Self {
        Player { film: *film, meta, save: save.into(), door, asked: false, view: None, failed: None }
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn window(&self, events: &ActiveEventLoop) -> Result<(Arc<Window>, wgpu::Instance), String> {
        // As large as the film, but no larger than most of the screen.
        let (w, h) = (self.meta.size.0 as f64, self.meta.size.1 as f64);
        let screen = events.primary_monitor().or_else(|| events.available_monitors().next()).map(|m| m.size().to_logical::<f64>(m.scale_factor()));
        let k = screen.map_or(1.0, |s| (s.width * 0.85 / w).min(s.height * 0.8 / h)).min(1.0);
        let look = Window::default_attributes().with_title(format!("{} - claymation", self.film.name)).with_inner_size(LogicalSize::new(w * k, h * k));
        let window = Arc::new(events.create_window(look).map_err(|e| e.to_string())?);
        Ok((window, wgpu::Instance::new(wgpu::InstanceDescriptor::new_with_display_handle_from_env(Box::new(events.owned_display_handle())))))
    }
    #[cfg(target_arch = "wasm32")]
    fn window(&self, events: &ActiveEventLoop) -> Result<(Arc<Window>, wgpu::Instance), String> {
        use winit::platform::web::WindowAttributesExtWebSys;
        let canvas = page::canvas();
        // A page without the canvas gets one at its end.
        let look = Window::default_attributes().with_append(canvas.is_none()).with_canvas(canvas);
        let window = Arc::new(events.create_window(look).map_err(|e| e.to_string())?);
        Ok((window, wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle())))
    }
    fn start(&mut self, opened: Opened, events: &ActiveEventLoop) {
        match opened {
            Ok(v) => {
                #[cfg(target_arch = "wasm32")]
                page::focus();
                #[cfg(not(target_arch = "wasm32"))]
                println!("{}", if v.stage.is_game() { "Esc closes" } else { KEYS });
                v.window.request_redraw();
                self.view = Some(v);
            }
            Err(e) => {
                #[cfg(target_arch = "wasm32")]
                page::fail(&e);
                self.failed = Some(e);
                events.exit();
            }
        }
    }
}

impl View {
    async fn open(window: Arc<Window>, instance: wgpu::Instance, film: Film, meta: Meta) -> Opened {
        let surface = instance.create_surface(window.clone()).map_err(|e| e.to_string())?;
        let gpu = Gpu::on(&instance, Some(&surface)).await?;
        let can = surface.get_capabilities(&gpu.adapter);
        // The lens writes finished sRGB values itself, so the window must not encode them again.
        let plain = [wgpu::TextureFormat::Bgra8Unorm, wgpu::TextureFormat::Rgba8Unorm];
        let format = *can.formats.iter().find(|f| plain.contains(f)).ok_or("this screen takes no plain 8-bit pictures")?;
        #[cfg(target_arch = "wasm32")]
        let timing = page::Timing::new();
        #[cfg(target_arch = "wasm32")]
        let pixels = timing.pace.pixels;
        #[cfg(not(target_arch = "wasm32"))]
        let pixels = f64::INFINITY;
        let (width, height) = drawn(window.inner_size(), gpu.max_size(), pixels);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width,
            height,
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: can.alpha_modes.first().copied().unwrap_or(wgpu::CompositeAlphaMode::Auto),
            view_formats: vec![],
        };
        surface.configure(&gpu.device, &config);
        let mut stage = Stage::new(&film, meta, width as f64 / height as f64)?;
        stage.scene.input.live = true;
        stage.pose(0.0);
        Ok(View { window, surface, config, gpu, stage, playing: true, last: Instant::now(), #[cfg(target_arch = "wasm32")] shown: 0, #[cfg(target_arch = "wasm32")] timing, stale: true, again: None, pointer: DVec2::ZERO, dragging: false, orbit: DVec3::ZERO })
    }
    /// A place in the window as the game sees it.
    fn place(&self, p: PhysicalPosition<f64>) -> DVec2 {
        let s = self.window.inner_size();
        DVec2::new(p.x / s.width.max(1) as f64 * 2.0 - 1.0, 1.0 - p.y / s.height.max(1) as f64 * 2.0)
    }
    /// Seconds since this was last asked.
    fn passed(&mut self) -> f64 {
        let now = Instant::now();
        // After a nap (a dragged window, a closed lid) carry on from where it was rather than race to catch up.
        (now - std::mem::replace(&mut self.last, now)).as_secs_f64().min(0.25)
    }
    /// A game moves with every picture the screen shows, so each one asks for the next.
    fn play(&mut self) {
        let dt = self.passed();
        let new = self.stage.step(dt);
        self.stale |= new;
        #[cfg(target_arch = "wasm32")]
        {
            if new {
                self.timing.wanted();
            }
            self.stale |= self.shown < 6; // still under the note
            self.timing.look(&self.gpu, (self.config.width, self.config.height));
            if self.timing.behind() {
                return self.window.request_redraw(); // more pictures would only wait in line
            }
            // A new size wipes the page, so take it only when a picture follows at once.
            if std::mem::take(&mut self.timing.resize) {
                self.fit(self.window.inner_size());
            }
        }
        if !self.stale {
            // Nothing moved. A page is called again when the screen is next due; a window would be at once.
            #[cfg(target_arch = "wasm32")]
            self.window.request_redraw();
            #[cfg(not(target_arch = "wasm32"))]
            (self.again = Some(self.last + Duration::from_millis(8)));
        } else if self.draw() {
            self.stale = false;
            self.window.request_redraw();
        } else {
            self.again = Some(self.last + Duration::from_millis(50)); // hidden, perhaps: no hurry
        }
    }
    /// Draw for a window of this size from now on.
    fn fit(&mut self, s: PhysicalSize<u32>) {
        #[cfg(target_arch = "wasm32")]
        let pixels = self.timing.pace.pixels;
        #[cfg(not(target_arch = "wasm32"))]
        let pixels = f64::INFINITY;
        (self.config.width, self.config.height) = drawn(s, self.gpu.max_size(), pixels);
        self.surface.configure(&self.gpu.device, &self.config);
        self.stale = true;
    }
    /// What a game is told of. The rest is for the window.
    fn control(&mut self, event: &WindowEvent) {
        let at = match event {
            WindowEvent::CursorMoved { position, .. } => self.place(*position),
            WindowEvent::Touch(t) => self.place(t.location),
            _ => DVec2::ZERO,
        };
        let input = &mut self.stage.scene.input;
        match event {
            WindowEvent::KeyboardInput { event: KeyEvent { physical_key: PhysicalKey::Code(k), state, repeat: false, .. }, .. } => input.key(*k, *state == ElementState::Pressed),
            WindowEvent::CursorMoved { .. } => input.point(at),
            WindowEvent::MouseInput { button: MouseButton::Left, state, .. } => input.button(*state == ElementState::Pressed),
            WindowEvent::MouseWheel { delta, .. } => input.wheel += lines(delta),
            WindowEvent::Touch(t) => input.finger(t.id, matches!(t.phase, TouchPhase::Started | TouchPhase::Moved).then_some(at)),
            WindowEvent::Focused(false) => input.let_go(),
            _ => {}
        }
    }
    /// False if the screen would not take it.
    fn draw(&mut self) -> bool {
        use wgpu::CurrentSurfaceTexture as Now;
        let tex = match self.surface.get_current_texture() {
            Now::Success(t) | Now::Suboptimal(t) => t,
            Now::Timeout | Now::Occluded => return false, // the next frame of the film asks again
            Now::Outdated | Now::Lost | Now::Validation => {
                self.surface.configure(&self.gpu.device, &self.config);
                self.window.request_redraw();
                return false;
            }
        };
        let still = self.look();
        let shot = self.stage.shot(self.config.width, self.config.height);
        self.gpu.draw(&self.stage.scene, &shot, &tex.texture.create_view(&Default::default()), self.config.format);
        self.stage.scene.camera.pos = still;
        self.window.pre_present_notify();
        self.gpu.queue.present(tex);
        #[cfg(target_arch = "wasm32")]
        self.timing.sent(&self.gpu, (self.config.width, self.config.height));
        // On a first visit the browser takes a while over the shaders, and shows nothing until it is through them.
        #[cfg(target_arch = "wasm32")]
        if self.shown < 6 {
            self.shown += 1;
            if self.shown == 6 {
                page::ready();
            }
        }
        true
    }
    /// Move the camera to where the viewer has gone. Returns where the scene had put it.
    fn look(&mut self) -> DVec3 {
        let cam = &mut self.stage.scene.camera;
        let from = cam.pos;
        if self.orbit != DVec3::ZERO {
            let d = from - cam.target;
            let r = d.length();
            let up = (d.y / r).clamp(-1.0, 1.0).asin();
            let up = (up + self.orbit.y).clamp(0.02f64.min(up), 1.5f64.max(up));
            let round = d.x.atan2(d.z) + self.orbit.x;
            cam.pos = cam.target + DVec3::new(up.cos() * round.sin(), up.sin(), up.cos() * round.cos()) * r * self.orbit.z.exp();
        }
        from
    }
    fn step(&mut self, by: i64) {
        self.playing = false;
        let c = &self.stage.clock;
        let n = ((self.stage.meta.seconds * c.fps).round() as i64).max(1);
        let to = if self.stage.meta.looped { (c.frame + by).rem_euclid(n) } else { c.frame + by.max(0) };
        self.stage.pose(to as f64 / c.fps);
        self.window.request_redraw();
    }
    fn save(&mut self, to: &Path) -> Result<(), String> {
        let still = self.look();
        let shot = self.stage.shot(self.config.width, self.config.height);
        let px = self.gpu.shoot(&self.stage.scene, &shot);
        self.stage.scene.camera.pos = still;
        crate::cli::write_png(to, shot.width, shot.height, &px?, false)
    }
}

/// How far the wheel turned.
fn lines(delta: &MouseScrollDelta) -> f64 {
    match delta {
        MouseScrollDelta::LineDelta(_, y) => *y as f64,
        MouseScrollDelta::PixelDelta(p) => p.y / 60.0,
    }
}

/// Which key it was. A letter tapped while the window was busy can arrive without its name: then go by its place.
fn known(e: &KeyEvent) -> Key<&str> {
    match (e.logical_key.as_ref(), e.physical_key) {
        (Key::Unidentified(_), PhysicalKey::Code(KeyCode::KeyS)) => Key::Character("s"),
        (Key::Unidentified(_), PhysicalKey::Code(KeyCode::KeyR)) => Key::Character("r"),
        (k, _) => k,
    }
}

impl ApplicationHandler<Opened> for Player {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if std::mem::replace(&mut self.asked, true) {
            return;
        }
        let (film, meta, door) = (self.film, self.meta.clone(), self.door.clone());
        match self.window(events) {
            Ok((window, instance)) => {
                let open = async move { drop(door.send_event(View::open(window, instance, film, meta).await)) };
                #[cfg(target_arch = "wasm32")]
                wasm_bindgen_futures::spawn_local(open);
                #[cfg(not(target_arch = "wasm32"))]
                pollster::block_on(open);
            }
            Err(e) => self.start(Err(e), events),
        }
    }
    fn user_event(&mut self, events: &ActiveEventLoop, opened: Opened) {
        self.start(opened, events);
    }
    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        let Some(v) = &mut self.view else { return };
        if v.stage.is_game() {
            if v.again.is_some_and(|t| Instant::now() >= t) {
                v.again = None;
                v.window.request_redraw();
            }
            return events.set_control_flow(v.again.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
        }
        let dt = v.passed();
        if !v.playing {
            return events.set_control_flow(ControlFlow::Wait);
        }
        if v.stage.step(dt) {
            v.window.request_redraw();
        }
        events.set_control_flow(ControlFlow::WaitUntil(v.last + Duration::from_millis(8)));
    }
    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(v) = &mut self.view else { return };
        let game = v.stage.is_game();
        if game {
            v.control(&event);
        }
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::RedrawRequested if game => v.play(),
            WindowEvent::RedrawRequested => drop(v.draw()),
            WindowEvent::Resized(s) if s.width > 0 && s.height > 0 => {
                v.fit(s);
                v.stage.resize(s.width as f64 / s.height as f64);
                v.window.request_redraw();
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => match known(&event) {
                Key::Named(NamedKey::Escape) if cfg!(not(target_arch = "wasm32")) => events.exit(),
                _ if game => {}
                Key::Named(NamedKey::Space) if !event.repeat => {
                    v.playing = !v.playing;
                    v.last = Instant::now();
                }
                Key::Named(NamedKey::ArrowRight) => v.step(1),
                Key::Named(NamedKey::ArrowLeft) => v.step(-1),
                Key::Character("r" | "R") => {
                    v.orbit = DVec3::ZERO;
                    v.window.request_redraw();
                }
                Key::Character("s" | "S") if !event.repeat && cfg!(not(target_arch = "wasm32")) => {
                    // Never over an earlier one.
                    let name = |k: usize| self.save.with_file_name(format!("{}-{k}.png", self.save.file_name().unwrap_or_default().to_string_lossy()));
                    let to = (1..).map(name).find(|p| !p.exists()).expect("there is always another number");
                    match v.save(&to) {
                        Ok(()) => println!("saved {}", to.display()),
                        Err(e) => eprintln!("{e}"),
                    }
                }
                _ => {}
            },
            _ if game => {}
            WindowEvent::MouseInput { button: MouseButton::Left, state, .. } => v.dragging = state == ElementState::Pressed,
            WindowEvent::CursorMoved { position, .. } => {
                let p = DVec2::new(position.x, position.y);
                if v.dragging {
                    let d = (p - v.pointer) / v.config.height as f64 * 3.0;
                    v.orbit += DVec3::new(-d.x, d.y, 0.0);
                    v.orbit.y = v.orbit.y.clamp(-1.6, 1.6);
                    v.window.request_redraw();
                }
                v.pointer = p;
            }
            WindowEvent::MouseWheel { delta, .. } => {
                v.orbit.z = (v.orbit.z - lines(&delta) * 0.08).clamp(-1.2, 0.8);
                v.window.request_redraw();
            }
            _ => {}
        }
    }
}
