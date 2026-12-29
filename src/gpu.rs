//! Drawing: the key lamp's shadow map, the set, then the lens. Runs on whatever wgpu finds (Vulkan, Metal, D3D12, GL).

use crate::geometry::Geometry;
use crate::scene::{Look, Material, Scene, hex, look_at};
use bytemuck::{Pod, Zeroable};
use glam::{DMat3, DMat4, DVec3};
use std::collections::HashMap;
use wgpu::util::DeviceExt;

/// Width of the shadow map.
const SHADOW: u32 = 2048;
const SAMPLES: u32 = 4;
const LIGHT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;
/// Bytes from one object's uniforms to the next.
const STRIDE: u64 = 512;

/// A macro lens on a tabletop: a band of sharp focus with the rest going soft, a vignette and film grain.
#[derive(Clone, Copy, Debug)]
pub struct Lens {
    /// Height on screen of the sharp band, 0 at the bottom and 1 at the top.
    pub focus: f64,
    pub band: f64,
    /// 0 switches the blur off, 2.5 is a believable macro lens, 5 a strong toy look.
    pub blur: f64,
    pub vignette: f64,
    pub grain: f64,
}
impl Default for Lens {
    fn default() -> Self {
        Lens { focus: 0.45, band: 0.16, blur: 2.5, vignette: 0.28, grain: 0.03 }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FrameU {
    proj: [[f32; 4]; 4],
    light: [[f32; 4]; 4],
    key_dir: [f32; 4],
    key: [f32; 4],
    rim_dir: [f32; 4],
    rim: [f32; 4],
    up: [f32; 4],
    sky: [f32; 4],
    ground: [f32; 4],
    fog: [f32; 4],
    fog_from: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ObjectU {
    model: [[f32; 4]; 4],
    model_view: [[f32; 4]; 4],
    normal: [[f32; 4]; 3],
    world_normal: [[f32; 4]; 3],
    color: [f32; 4],
    sheen: [f32; 4],
    surface: [f32; 4],
    marks: [f32; 4],
    body: [f32; 4],
    more: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct LensU {
    res: [f32; 2],
    dir: [f32; 2],
    a: [f32; 4],
    b: [f32; 4],
    c: [f32; 4],
}

struct Uploaded {
    pos: wgpu::Buffer,
    nrm: wgpu::Buffer,
    col: wgpu::Buffer,
    rest: Option<wgpu::Buffer>,
    idx: wgpu::Buffer,
    count: u32,
    used: u64,
    /// A ball round all of it.
    middle: DVec3,
    reach: f64,
}
/// The render states a mesh can need.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Pipe {
    Shadow { double: bool, mirrored: bool },
    Draw { look: u32, double: bool, mirrored: bool, blend: u8, offset: bool },
}
struct Targets {
    size: (u32, u32),
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
    /// The resolved light, and somewhere to put the next pass.
    a: wgpu::TextureView,
    b: wgpu::TextureView,
}

pub struct Gpu {
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub name: String,
    clay: wgpu::ShaderModule,
    clay_layout: wgpu::PipelineLayout,
    frame_layout: wgpu::PipelineLayout,
    pipes: HashMap<Pipe, wgpu::RenderPipeline>,
    lens: wgpu::ShaderModule,
    lens_layout: wgpu::PipelineLayout,
    lens_bind: wgpu::BindGroupLayout,
    lens_pipes: HashMap<(&'static str, wgpu::TextureFormat), wgpu::RenderPipeline>,
    sampler: wgpu::Sampler,
    frame_buf: wgpu::Buffer,
    frame_bind: wgpu::BindGroup,
    frame_bind_plain: wgpu::BindGroup,
    shadow: wgpu::TextureView,
    object_layout: wgpu::BindGroupLayout,
    objects: Option<(u64, wgpu::Buffer, wgpu::BindGroup)>,
    uploaded: HashMap<u64, Uploaded>,
    ones: Option<(usize, wgpu::Buffer)>,
    targets: Option<Targets>,
    tick: u64,
}

/// What to draw a scene with.
#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub width: u32,
    pub height: u32,
    pub frame: i64,
    pub lens: Option<Lens>,
    /// Leave the background see-through.
    pub clear: bool,
}

fn f4(v: [f64; 3], w: f64) -> [f32; 4] {
    [v[0] as f32, v[1] as f32, v[2] as f32, w as f32]
}
fn m4(m: DMat4) -> [[f32; 4]; 4] {
    m.as_mat4().to_cols_array_2d()
}
fn normal_matrix(m: DMat4) -> [[f32; 4]; 3] {
    let n = DMat3::from_mat4(m).inverse().transpose();
    [n.x_axis, n.y_axis, n.z_axis].map(|c| f4(c.into(), 0.0))
}
fn uniform(binding: u32, visibility: wgpu::ShaderStages, dynamic: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: dynamic, min_binding_size: None }, count: None }
}
fn texture(binding: u32, sample_type: wgpu::TextureSampleType) -> wgpu::BindGroupLayoutEntry {
    let ty = wgpu::BindingType::Texture { sample_type, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false };
    wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty, count: None }
}
fn sampler(binding: u32, kind: wgpu::SamplerBindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(kind), count: None }
}

impl Gpu {
    pub fn new() -> Result<Self, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        pollster::block_on(Self::on(&instance, None))
    }
    /// Pick a device, one that can show on `surface` if there is one.
    pub async fn on(instance: &wgpu::Instance, surface: Option<&wgpu::Surface<'_>>) -> Result<Self, String> {
        let options = wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, compatible_surface: surface, ..Default::default() };
        let adapter = instance.request_adapter(&options).await.map_err(|e| format!("no graphics device to draw with: {e}"))?;
        let info = adapter.get_info();
        // WebGL allows less, and clay needs no more.
        let base = if cfg!(all(target_arch = "wasm32", not(feature = "webgpu"))) { wgpu::Limits::downlevel_webgl2_defaults() } else { wgpu::Limits::default() };
        let limits = wgpu::Limits { max_texture_dimension_2d: adapter.limits().max_texture_dimension_2d, max_buffer_size: adapter.limits().max_buffer_size, ..base };
        let want = wgpu::DeviceDescriptor { required_limits: limits.using_resolution(adapter.limits()), ..Default::default() };
        let (device, queue) = adapter.request_device(&want).await.map_err(|e| format!("{} will not open: {e}", info.name))?;

        use wgpu::ShaderStages as S;
        let group = |entries: &[wgpu::BindGroupLayoutEntry]| device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries });
        let frame_layout = group(&[uniform(0, S::VERTEX_FRAGMENT, false), texture(1, wgpu::TextureSampleType::Float { filterable: false }), sampler(2, wgpu::SamplerBindingType::NonFiltering)]);
        let frame_only = group(&[uniform(0, S::VERTEX_FRAGMENT, false)]);
        let object_layout = group(&[uniform(0, S::VERTEX_FRAGMENT, true)]);
        let filtered = wgpu::TextureSampleType::Float { filterable: true };
        let lens_bind = group(&[texture(0, filtered), sampler(1, wgpu::SamplerBindingType::Filtering), uniform(2, S::FRAGMENT, false)]);
        let layout = |groups: &[Option<&wgpu::BindGroupLayout>]| device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: groups, immediate_size: 0 });

        let frame_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame"),
            size: size_of::<FrameU>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shadow = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("shadow"),
                size: wgpu::Extent3d { width: SHADOW, height: SHADOW, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Depth32Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
            .create_view(&Default::default());
        let whole = wgpu::BindGroupEntry { binding: 0, resource: frame_buf.as_entire_binding() };
        let nearest = device.create_sampler(&wgpu::SamplerDescriptor::default());
        let map = wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&shadow) };
        let bind = |layout, entries: &[wgpu::BindGroupEntry]| device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout, entries });
        Ok(Gpu {
            adapter,
            name: format!("{} ({:?})", info.name, info.backend),
            clay: device.create_shader_module(wgpu::include_wgsl!("clay.wgsl")),
            clay_layout: layout(&[Some(&frame_layout), Some(&object_layout)]),
            frame_layout: layout(&[Some(&frame_only), Some(&object_layout)]),
            pipes: HashMap::new(),
            lens: device.create_shader_module(wgpu::include_wgsl!("lens.wgsl")),
            lens_layout: layout(&[Some(&lens_bind)]),
            lens_pipes: HashMap::new(),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() }),
            frame_bind: bind(&frame_layout, &[whole.clone(), map, wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&nearest) }]),
            frame_bind_plain: bind(&frame_only, &[whole]),
            lens_bind,
            frame_buf,
            shadow,
            object_layout,
            objects: None,
            uploaded: HashMap::new(),
            ones: None,
            targets: None,
            tick: 0,
            device,
            queue,
        })
    }
    /// The largest picture this device can draw.
    pub fn max_size(&self) -> u32 {
        self.device.limits().max_texture_dimension_2d
    }

    fn pipeline(&mut self, p: Pipe) {
        if self.pipes.contains_key(&p) {
            return;
        }
        let attributes: Vec<[wgpu::VertexAttribute; 1]> =
            (0..4).map(|k| [wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 0, shader_location: k }]).collect();
        let buffers: Vec<_> = attributes.iter().map(|a| Some(wgpu::VertexBufferLayout { array_stride: 12, step_mode: wgpu::VertexStepMode::Vertex, attributes: a })).collect();
        let (is_shadow, double, mirrored) = match p {
            Pipe::Shadow { double, mirrored } => (true, double, mirrored),
            Pipe::Draw { double, mirrored, .. } => (false, double, mirrored),
        };
        let (look, blend, offset) = match p {
            Pipe::Draw { look, blend, offset, .. } => (look, blend, offset),
            _ => (0, 0, false),
        };
        let constants = [("LOOK", look as f64), ("DOUBLE_SIDED", double as u32 as f64)];
        let options = wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() };
        let add = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::SrcAlpha, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add };
        let targets = [Some(wgpu::ColorTargetState {
            format: LIGHT,
            blend: match blend {
                0 => None,
                1 => Some(wgpu::BlendState::ALPHA_BLENDING),
                _ => Some(wgpu::BlendState { color: add, alpha: add }),
            },
            write_mask: wgpu::ColorWrites::ALL,
        })];
        // Shadows are cast by the far side of things, which keeps them off the near one.
        let cull = if is_shadow { wgpu::Face::Front } else { wgpu::Face::Back };
        let pipe = self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(if is_shadow { &self.frame_layout } else { &self.clay_layout }),
            vertex: wgpu::VertexState { module: &self.clay, entry_point: Some(if is_shadow { "vs_shadow" } else { "vs" }), compilation_options: options.clone(), buffers: if is_shadow { &buffers[..1] } else { &buffers } },
            primitive: wgpu::PrimitiveState {
                front_face: if mirrored { wgpu::FrontFace::Cw } else { wgpu::FrontFace::Ccw },
                cull_mode: (!double).then_some(cull),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: if is_shadow { wgpu::TextureFormat::Depth32Float } else { DEPTH },
                depth_write_enabled: Some(blend != 2),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: if offset { wgpu::DepthBiasState { constant: -4, slope_scale: -2.0, clamp: 0.0 } } else { Default::default() },
            }),
            multisample: wgpu::MultisampleState { count: if is_shadow { 1 } else { SAMPLES }, ..Default::default() },
            fragment: (!is_shadow).then_some(wgpu::FragmentState { module: &self.clay, entry_point: Some("fs"), compilation_options: options, targets: &targets }),
            multiview_mask: None,
            cache: None,
        });
        self.pipes.insert(p, pipe);
    }
    fn lens_pipeline(&mut self, entry: &'static str, format: wgpu::TextureFormat) {
        let (device, lens, layout) = (&self.device, &self.lens, &self.lens_layout);
        self.lens_pipes.entry((entry, format)).or_insert_with(|| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(layout),
                vertex: wgpu::VertexState { module: lens, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState { module: lens, entry_point: Some(entry), compilation_options: Default::default(), targets: &[Some(format.into())] }),
                multiview_mask: None,
                cache: None,
            })
        });
    }
    fn upload(&mut self, g: &Geometry) {
        let tick = self.tick;
        if let Some(u) = self.uploaded.get_mut(&g.id) {
            u.used = tick;
            return;
        }
        let device = &self.device;
        let vertices = |data: &[[f32; 3]]| device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(data), usage: wgpu::BufferUsages::VERTEX });
        let n = g.pos.len();
        let col = match &g.col {
            Some(c) => vertices(c),
            None => {
                // Everything without colours of its own shares one run of white.
                if self.ones.as_ref().is_none_or(|(len, _)| *len < n) {
                    self.ones = Some((n, vertices(&vec![[1.0; 3]; n])));
                }
                self.ones.as_ref().unwrap().1.clone()
            }
        };
        let idx = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(&g.idx), usage: wgpu::BufferUsages::INDEX });
        let ends = |k: usize| g.pos.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), p| (a.min(p[k]), b.max(p[k])));
        let middle = DVec3::from([0, 1, 2].map(|k| (ends(k).0 as f64 + ends(k).1 as f64) / 2.0));
        let reach = g.pos.iter().map(|p| middle.distance_squared(DVec3::from(p.map(f64::from)))).fold(0.0, f64::max).sqrt();
        self.uploaded.insert(g.id, Uploaded { middle, reach, pos: vertices(&g.pos), nrm: vertices(&g.nrm), col, rest: g.rest.as_ref().map(|r| vertices(r)), idx, count: g.idx.len() as u32, used: tick });
    }
    fn resize(&mut self, (width, height): (u32, u32)) {
        if self.targets.as_ref().is_some_and(|t| t.size == (width, height)) {
            return;
        }
        let make = |format, sample_count, sampled: bool| {
            let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | if sampled { wgpu::TextureUsages::TEXTURE_BINDING } else { wgpu::TextureUsages::empty() };
            let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
            let d = wgpu::TextureDescriptor { label: None, size, mip_level_count: 1, sample_count, dimension: wgpu::TextureDimension::D2, format, usage, view_formats: &[], texture_binding_view_dimension: None };
            self.device.create_texture(&d).create_view(&Default::default())
        };
        self.targets = Some(Targets { size: (width, height), color: make(LIGHT, SAMPLES, false), depth: make(DEPTH, SAMPLES, false), a: make(LIGHT, 1, true), b: make(LIGHT, 1, true) });
    }

    /// Draw the scene into a texture `shot.width` by `shot.height`.
    pub fn draw(&mut self, scene: &Scene, shot: &Shot, target: &wgpu::TextureView, format: wgpu::TextureFormat) {
        self.tick += 1;
        self.resize((shot.width, shot.height));
        let cam = &scene.camera;
        let view = cam.view();
        let l = &scene.lights;
        let toward = |p: DVec3| view.transform_vector3(p.normalize()).into();
        let [ss, near, far] = l.shadow;
        let onto = DMat4::from_cols_array(&[1.0 / ss, 0.0, 0.0, 0.0, 0.0, 1.0 / ss, 0.0, 0.0, 0.0, 0.0, 1.0 / (near - far), 0.0, 0.0, 0.0, near / (near - far), 1.0]);
        let light = onto * look_at(l.key_pos, DVec3::ZERO) * DMat4::from_translation(-l.at);
        // The planes left, right, below and above the picture, facing in.
        let rows = (cam.projection() * view).transpose();
        let sides = [rows.w_axis + rows.x_axis, rows.w_axis - rows.x_axis, rows.w_axis + rows.y_axis, rows.w_axis - rows.y_axis].map(|p| p / p.truncate().length());
        let frame = FrameU {
            proj: m4(cam.projection()),
            light: m4(light),
            key_dir: f4(toward(l.key_pos), SHADOW as f64),
            key: f4(l.key, l.shadow_bias),
            rim_dir: f4(toward(l.rim_pos), l.shadow_normal_bias),
            rim: f4(l.rim, 0.0),
            up: f4(toward(DVec3::Y), shot.frame.rem_euclid(997) as f64),
            sky: f4(l.sky, l.lamp[0]),
            ground: f4(l.ground, l.lamp[1]),
            fog: scene.fog.map_or([0.0; 4], |f| f4(hex(f.color), 1.0)),
            fog_from: scene.fog.map_or([0.0; 4], |f| f4([f.near, f.far, 0.0], 0.0)),
        };
        self.queue.write_buffer(&self.frame_buf, 0, bytemuck::bytes_of(&frame));

        // What there is to draw, and in what order: solid things from the front, as what they hide costs nothing, then see-through ones from the back.
        struct Item {
            geo: u64,
            rest: bool,
            draw: Pipe,
            casts: Option<Pipe>,
            /// Whether any of it can be in the picture.
            seen: bool,
            through: bool,
            depth: f64,
        }
        let (mut items, mut bytes): (Vec<Item>, Vec<u8>) = (vec![], vec![]);
        for (id, world, shows) in scene.walk(crate::scene::ROOT) {
            let Some(mesh) = scene[id].mesh.as_ref().filter(|m| shows && !m.geo.idx.is_empty()) else { continue };
            let det = world.determinant();
            if det == 0.0 || !det.is_finite() {
                continue; // squashed to nothing
            }
            let m: &Material = &mesh.mat;
            self.upload(&mesh.geo);
            let model_view = view * world;
            let mirrored = det < 0.0;
            let look = match m.look {
                Look::Clay if m.clay.hand > 0.0 => 4,
                Look::Clay => 0,
                Look::Plain => 1,
                Look::Glow => 2,
                Look::Flat => 3,
            };
            let blend = if m.look == Look::Glow { 2 } else { m.transparent as u8 };
            let draw = Pipe::Draw { look, double: m.double_sided, mirrored, blend, offset: m.offset_depth };
            // Leave out what lies outside the picture, and out of the shadows what the lamp's map does not reach.
            let ball = &self.uploaded[&mesh.geo.id];
            let widest = world.x_axis.length().max(world.y_axis.length()).max(world.z_axis.length());
            let (at, reach) = (world.transform_point3(ball.middle), (ball.reach + m.clay.boil.abs()) * widest * 1.01 + 0.01);
            let seen = sides.iter().all(|s| s.truncate().dot(at) + s.w > -reach);
            let onto_map = light.transform_point3(at);
            let casts = (mesh.casts && onto_map.x.abs().max(onto_map.y.abs()) < 1.0 + reach / ss).then_some(Pipe::Shadow { double: m.double_sided, mirrored });
            if !seen && casts.is_none() {
                continue;
            }
            self.pipeline(draw);
            casts.into_iter().for_each(|p| self.pipeline(p));
            let c = &m.clay;
            let rest = c.rest && mesh.geo.rest.is_some();
            let object = ObjectU {
                model: m4(world),
                model_view: m4(model_view),
                normal: normal_matrix(model_view),
                world_normal: normal_matrix(world),
                color: f4(m.color, if m.transparent { m.opacity } else { 1.0 }),
                sheen: if m.sheen > 0.0 { f4(m.sheen_color.map(|v| v * m.sheen), m.sheen_roughness) } else { [0.0; 4] },
                surface: [m.roughness, m.clearcoat, m.clearcoat_roughness, mesh.receives as u32 as f64].map(|v| v as f32),
                marks: [c.detail, c.prints, c.scale, c.boil].map(|v| v as f32),
                body: [c.tint, c.wax, c.grip, c.hand].map(|v| v as f32),
                more: [c.offset, m.glow[0], m.glow[1], rest as u32 as f64].map(|v| v as f32),
            };
            bytes.extend_from_slice(bytemuck::bytes_of(&object));
            bytes.resize(bytes.len().next_multiple_of(STRIDE as usize), 0);
            items.push(Item { geo: mesh.geo.id, rest, draw, casts, seen, through: m.transparent, depth: if m.transparent { model_view.w_axis.z } else { view.transform_point3(at).z } });
        }
        if self.objects.as_ref().is_none_or(|o| o.0 < bytes.len() as u64) {
            let size = (bytes.len() as u64).next_power_of_two().max(STRIDE * 16);
            let buffer = self.device.create_buffer(&wgpu::BufferDescriptor { label: Some("objects"), size, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            let one = wgpu::BufferBinding { buffer: &buffer, offset: 0, size: wgpu::BufferSize::new(size_of::<ObjectU>() as u64) };
            let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.object_layout, entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::Buffer(one) }] });
            self.objects = Some((size, buffer, bind));
        }
        let (_, buffer, objects) = self.objects.as_ref().unwrap();
        self.queue.write_buffer(buffer, 0, &bytes);
        let mut order: Vec<usize> = (0..items.len()).filter(|i| items[*i].seen).collect();
        order.sort_by(|&a, &b| {
            let (a, b) = (&items[a], &items[b]);
            a.through.cmp(&b.through).then(if a.through { a.depth.total_cmp(&b.depth) } else { b.depth.total_cmp(&a.depth) })
        });

        let mut enc = self.device.create_command_encoder(&Default::default());
        let clear_depth = |view| wgpu::RenderPassDepthStencilAttachment { view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }), stencil_ops: None };
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("shadow"), color_attachments: &[], depth_stencil_attachment: Some(clear_depth(&self.shadow)), ..Default::default() });
            pass.set_bind_group(0, &self.frame_bind_plain, &[]);
            for (i, it) in items.iter().enumerate() {
                let Some(pipe) = it.casts else { continue };
                let g = &self.uploaded[&it.geo];
                pass.set_pipeline(&self.pipes[&pipe]);
                pass.set_bind_group(1, objects, &[(i as u64 * STRIDE) as u32]);
                pass.set_vertex_buffer(0, g.pos.slice(..));
                pass.set_index_buffer(g.idx.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..g.count, 0, 0..1);
            }
        }
        let t = self.targets.as_ref().unwrap();
        {
            let background = match scene.fog.map(|f| hex(f.color)) {
                _ if shot.clear => wgpu::Color::TRANSPARENT,
                Some([r, g, b]) => wgpu::Color { r, g, b, a: 1.0 },
                None => wgpu::Color::BLACK,
            };
            let color = wgpu::RenderPassColorAttachment { view: &t.color, depth_slice: None, resolve_target: Some(&t.a), ops: wgpu::Operations { load: wgpu::LoadOp::Clear(background), store: wgpu::StoreOp::Discard } };
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("set"), color_attachments: &[Some(color)], depth_stencil_attachment: Some(clear_depth(&t.depth)), ..Default::default() });
            pass.set_bind_group(0, &self.frame_bind, &[]);
            for i in order {
                let it = &items[i];
                let g = &self.uploaded[&it.geo];
                pass.set_pipeline(&self.pipes[&it.draw]);
                pass.set_bind_group(1, objects, &[(i as u64 * STRIDE) as u32]);
                let rest = g.rest.as_ref().filter(|_| it.rest).unwrap_or(&g.pos);
                for (k, b) in [&g.pos, &g.nrm, &g.col, rest].into_iter().enumerate() {
                    pass.set_vertex_buffer(k as u32, b.slice(..));
                }
                pass.set_index_buffer(g.idx.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..g.count, 0, 0..1);
            }
        }

        // The lens.
        let on = shot.lens;
        let lens = on.unwrap_or(Lens { blur: 0.0, vignette: 0.0, grain: 0.0, ..Lens::default() });
        let mut passes: Vec<(&'static str, [f32; 2])> = vec![];
        if lens.blur > 0.0 {
            passes.extend([("tilt", [1.0, 0.0]), ("tilt", [0.0, 1.0])]);
        }
        passes.extend([("tone", [0.0; 2]), ("finish", [0.0; 2])]);
        for (entry, _) in &passes {
            self.lens_pipeline(entry, if *entry == "finish" { format } else { LIGHT });
        }
        let t = self.targets.as_ref().unwrap();
        let (mut from, mut to) = (&t.a, &t.b);
        for (entry, dir) in passes {
            let last = entry == "finish";
            let u = LensU {
                res: [shot.width as f32, shot.height as f32],
                dir,
                a: [lens.focus, lens.band, lens.blur, scene.lights.exposure].map(|v| v as f32),
                b: [if shot.clear { 0.0 } else { lens.vignette }, lens.grain, shot.frame.rem_euclid(101) as f64 * 0.731, shot.clear as u32 as f64].map(|v| v as f32),
                c: [(on.is_some() && !shot.clear) as u32 as f32, 0.0, 0.0, 0.0],
            };
            let u = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::bytes_of(&u), usage: wgpu::BufferUsages::UNIFORM });
            let entries = [
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(from) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                wgpu::BindGroupEntry { binding: 2, resource: u.as_entire_binding() },
            ];
            let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.lens_bind, entries: &entries });
            let color = wgpu::RenderPassColorAttachment { view: if last { target } else { to }, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } };
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some(entry), color_attachments: &[Some(color)], ..Default::default() });
            pass.set_pipeline(&self.lens_pipes[&(entry, if last { format } else { LIGHT })]);
            pass.set_bind_group(0, &bind, &[]);
            pass.draw(0..3, 0..1);
            drop(pass);
            std::mem::swap(&mut from, &mut to);
        }
        self.queue.submit([enc.finish()]);
        // Geometry nobody has drawn for a while (a sea leaves one behind every frame) goes.
        let tick = self.tick;
        self.uploaded.retain(|_, u| tick - u.used < 8);
    }

    /// Draw the scene and bring the picture back: RGBA, 8 bits, from the top row down. See-through pixels keep
    /// their own colour (alpha is not multiplied in).
    pub fn shoot(&mut self, scene: &Scene, shot: &Shot) -> Result<Vec<u8>, String> {
        let (w, h) = (shot.width, shot.height);
        let size = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("picture"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        self.draw(scene, shot, &tex.create_view(&Default::default()), format);
        let row = (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let out = self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: row as u64 * h as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut enc = self.device.create_command_encoder(&Default::default());
        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None };
        enc.copy_texture_to_buffer(tex.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &out, layout }, size);
        self.queue.submit([enc.finish()]);
        let (tx, rx) = std::sync::mpsc::channel();
        out.map_async(wgpu::MapMode::Read, .., move |r| {
            let _ = tx.send(r);
        });
        self.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| e.to_string())?;
        rx.recv().map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;
        let data = out.get_mapped_range(..).map_err(|e| format!("{e:?}"))?;
        let mut px = Vec::with_capacity((w * h * 4) as usize);
        data.chunks(row as usize).for_each(|r| px.extend_from_slice(&r[..w as usize * 4]));
        Ok(px)
    }
}
