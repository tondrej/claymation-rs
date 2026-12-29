//! A window that plays a film live.

use crate::gpu::Gpu;
use crate::stage::{Film, Meta, Stage};
use glam::{DVec2, DVec3};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};
use winit::window::{Window, WindowId};

pub const KEYS: &str = "Space pauses, the arrows step a frame, drag to look round, scroll to come closer, R to go back, S saves a picture, Esc closes";

struct Player {
    film: Film,
    meta: Meta,
    save: PathBuf,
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
    pointer: DVec2,
    dragging: bool,
    /// How far the viewer has gone round, up and closer.
    orbit: DVec3,
}

/// Play a film in a window until it is closed. `save` is where pictures go, without an ending.
pub fn play(film: &Film, meta: Meta, save: &Path) -> Result<(), String> {
    let events = EventLoop::new().map_err(|e| e.to_string())?;
    let mut player = Player { film: *film, meta, save: save.into(), view: None, failed: None };
    events.run_app(&mut player).map_err(|e| e.to_string())?;
    player.failed.map_or(Ok(()), Err)
}

impl Player {
    fn open(&self, events: &ActiveEventLoop) -> Result<View, String> {
        // As large as the film, but no larger than most of the screen.
        let (w, h) = (self.meta.size.0 as f64, self.meta.size.1 as f64);
        let screen = events.primary_monitor().or_else(|| events.available_monitors().next()).map(|m| m.size().to_logical::<f64>(m.scale_factor()));
        let k = screen.map_or(1.0, |s| (s.width * 0.85 / w).min(s.height * 0.8 / h)).min(1.0);
        let look = Window::default_attributes().with_title(format!("{} - claymation", self.film.name)).with_inner_size(LogicalSize::new(w * k, h * k));
        let window = Arc::new(events.create_window(look).map_err(|e| e.to_string())?);
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_with_display_handle_from_env(Box::new(events.owned_display_handle())));
        let surface = instance.create_surface(window.clone()).map_err(|e| e.to_string())?;
        let gpu = Gpu::on(&instance, Some(&surface))?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, compatible_surface: Some(&surface), ..Default::default() })).map_err(|e| e.to_string())?;
        let can = surface.get_capabilities(&adapter);
        // The lens writes finished sRGB values itself, so the window must not encode them again.
        let plain = [wgpu::TextureFormat::Bgra8Unorm, wgpu::TextureFormat::Rgba8Unorm];
        let format = *can.formats.iter().find(|f| plain.contains(f)).ok_or("this screen takes no plain 8-bit pictures")?;
        let PhysicalSize { width, height } = window.inner_size();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: width.max(1),
            height: height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: can.alpha_modes.first().copied().unwrap_or(wgpu::CompositeAlphaMode::Auto),
            view_formats: vec![],
        };
        surface.configure(&gpu.device, &config);
        let mut stage = Stage::new(&self.film, self.meta.clone(), config.width as f64 / config.height as f64)?;
        stage.pose(0.0);
        Ok(View { window, surface, config, gpu, stage, playing: true, last: Instant::now(), pointer: DVec2::ZERO, dragging: false, orbit: DVec3::ZERO })
    }
}

impl View {
    fn draw(&mut self) {
        use wgpu::CurrentSurfaceTexture as Now;
        let tex = match self.surface.get_current_texture() {
            Now::Success(t) | Now::Suboptimal(t) => t,
            Now::Timeout | Now::Occluded => return, // the next frame of the film asks again
            Now::Outdated | Now::Lost | Now::Validation => {
                self.surface.configure(&self.gpu.device, &self.config);
                self.window.request_redraw();
                return;
            }
        };
        let still = self.look();
        let shot = self.stage.shot(self.config.width, self.config.height);
        self.gpu.draw(&self.stage.scene, &shot, &tex.texture.create_view(&Default::default()), self.config.format);
        self.stage.scene.camera.pos = still;
        self.window.pre_present_notify();
        self.gpu.queue.present(tex);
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

/// Which key it was. A letter tapped while the window was busy can arrive without its name: then go by its place.
fn known(e: &KeyEvent) -> Key<&str> {
    match (e.logical_key.as_ref(), e.physical_key) {
        (Key::Unidentified(_), PhysicalKey::Code(KeyCode::KeyS)) => Key::Character("s"),
        (Key::Unidentified(_), PhysicalKey::Code(KeyCode::KeyR)) => Key::Character("r"),
        (k, _) => k,
    }
}

impl ApplicationHandler for Player {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.view.is_some() {
            return;
        }
        match self.open(events) {
            Ok(v) => {
                println!("{KEYS}");
                v.window.request_redraw();
                self.view = Some(v);
            }
            Err(e) => {
                self.failed = Some(e);
                events.exit();
            }
        }
    }
    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        let Some(v) = &mut self.view else { return };
        let now = Instant::now();
        // After a nap (a dragged window, a closed lid) carry on from where it was rather than race to catch up.
        let dt = (now - v.last).as_secs_f64().min(0.25);
        v.last = now;
        if !v.playing {
            return events.set_control_flow(ControlFlow::Wait);
        }
        if v.stage.step(dt) {
            v.window.request_redraw();
        }
        events.set_control_flow(ControlFlow::WaitUntil(now + Duration::from_millis(8)));
    }
    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(v) = &mut self.view else { return };
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::RedrawRequested => v.draw(),
            WindowEvent::Resized(s) if s.width > 0 && s.height > 0 => {
                (v.config.width, v.config.height) = (s.width, s.height);
                v.surface.configure(&v.gpu.device, &v.config);
                v.stage.resize(s.width as f64 / s.height as f64);
                v.window.request_redraw();
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => match known(&event) {
                Key::Named(NamedKey::Escape) => events.exit(),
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
                Key::Character("s" | "S") if !event.repeat => {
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
                let lines = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y as f64,
                    MouseScrollDelta::PixelDelta(p) => p.y / 60.0,
                };
                v.orbit.z = (v.orbit.z - lines * 0.08).clamp(-1.2, 0.8);
                v.window.request_redraw();
            }
            _ => {}
        }
    }
}
