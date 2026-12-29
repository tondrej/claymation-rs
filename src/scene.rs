//! The scene: a tree of groups and meshes, the clay they are made of, a camera and the lights.

use crate::geometry::Geometry;
use glam::{DMat4, DQuat, DVec3, Vec3};
use std::ops::{Index, IndexMut};
use std::sync::Arc;

/// A linear colour.
pub type Rgb = [f64; 3];

/// 0xRRGGBB (sRGB, as in a paint program) to linear light.
pub fn hex(c: u32) -> Rgb {
    [16, 8, 0].map(|s| {
        let v = (c >> s & 255) as f64 / 255.0;
        if v < 0.04045 { v * 0.0773993808 } else { (v * 0.9478672986 + 0.0521327014).powf(2.4) }
    })
}
/// Linear light back to sRGB, 0..1.
pub fn to_srgb(c: Rgb) -> Rgb {
    c.map(|v| if v < 0.0031308 { v * 12.92 } else { 1.055 * v.powf(0.41666) - 0.055 })
}
pub fn hex_of(c: Rgb) -> u32 {
    to_srgb(c).iter().fold(0, |a, v| a << 8 | (v.clamp(0.0, 1.0) * 255.0).round() as u32)
}
pub fn lerp(a: Rgb, b: Rgb, t: f64) -> Rgb {
    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Look {
    /// Plasticine: finger marks, wax and the boil.
    Clay,
    /// A plain lit surface: glossy beads, coffee, yolk.
    Plain,
    /// Light added on top of what is behind it.
    Glow,
    /// Its own colour, unlit.
    Flat,
}

#[derive(Clone, Debug)]
pub struct Material {
    pub look: Look,
    pub color: Rgb,
    pub roughness: f64,
    pub sheen: f64,
    pub sheen_roughness: f64,
    pub sheen_color: Rgb,
    pub clearcoat: f64,
    pub clearcoat_roughness: f64,
    pub opacity: f64,
    pub transparent: bool,
    pub vertex_colors: bool,
    pub double_sided: bool,
    /// Drawn as if a hair closer, for a mat lying on the table.
    pub offset_depth: bool,
    pub clay: ClayMarks,
    /// Strength and edge of a [`Look::Glow`].
    pub glow: [f64; 2],
}

/// The numbers the clay shader reads. See [`crate::kit::Clay`] for what they mean.
#[derive(Clone, Copy, Debug, Default)]
pub struct ClayMarks {
    pub detail: f64,
    pub prints: f64,
    pub scale: f64,
    pub boil: f64,
    pub tint: f64,
    pub wax: f64,
    pub grip: f64,
    pub offset: f64,
    pub hand: f64,
    pub rest: bool,
}

impl Material {
    pub fn plain(color: u32, roughness: f64, clearcoat: f64, clearcoat_roughness: f64) -> Self {
        Material {
            look: Look::Plain,
            color: hex(color),
            roughness,
            sheen: 0.0,
            sheen_roughness: 1.0,
            sheen_color: [0.0; 3],
            clearcoat,
            clearcoat_roughness,
            opacity: 1.0,
            transparent: false,
            vertex_colors: false,
            double_sided: false,
            offset_depth: false,
            clay: ClayMarks::default(),
            glow: [1.0, 1.5],
        }
    }
    /// Unlit, for a flame.
    pub fn flat(color: u32) -> Self {
        Material { look: Look::Flat, ..Self::plain(color, 1.0, 0.0, 0.0) }
    }
    pub fn see_through(mut self, opacity: f64) -> Self {
        self.opacity = opacity;
        self.transparent = true;
        self
    }
}

#[derive(Clone)]
pub struct Mesh {
    pub geo: Arc<Geometry>,
    pub mat: Arc<Material>,
    pub casts: bool,
    pub receives: bool,
}

/// A handle to something in the scene.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Id(pub usize);

#[derive(Clone)]
pub struct Node {
    pub name: String,
    pub pos: DVec3,
    pub rot: DQuat,
    pub scale: DVec3,
    pub visible: bool,
    pub mesh: Option<Mesh>,
    pub parent: Option<Id>,
    pub children: Vec<Id>,
}

/// Turn about x, then y, then z of the turned object (the order three.js calls XYZ).
pub fn euler(x: f64, y: f64, z: f64) -> DQuat {
    DQuat::from_rotation_x(x) * DQuat::from_rotation_y(y) * DQuat::from_rotation_z(z)
}

impl Node {
    pub fn at(&mut self, x: f64, y: f64, z: f64) -> &mut Self {
        self.pos = DVec3::new(x, y, z);
        self
    }
    pub fn turn(&mut self, x: f64, y: f64, z: f64) -> &mut Self {
        self.rot = euler(x, y, z);
        self
    }
    pub fn size(&mut self, s: f64) -> &mut Self {
        self.scale = DVec3::splat(s);
        self
    }
    pub fn stretch(&mut self, x: f64, y: f64, z: f64) -> &mut Self {
        self.scale = DVec3::new(x, y, z);
        self
    }
    /// Squash and stretch that keeps the volume: s < 1 squashes, s > 1 stretches, about the object's foot.
    pub fn squash(&mut self, s: f64) -> &mut Self {
        let w = 1.0 / s.sqrt();
        self.stretch(w, s, w)
    }
    pub fn matrix(&self) -> DMat4 {
        DMat4::from_scale_rotation_translation(self.scale, self.rot, self.pos)
    }
}

#[derive(Clone, Debug)]
pub struct Camera {
    pub pos: DVec3,
    pub target: DVec3,
    /// Vertical, in degrees.
    pub fov: f64,
    pub aspect: f64,
    pub near: f64,
    pub far: f64,
}
impl Camera {
    pub fn view(&self) -> DMat4 {
        look_at(self.pos, self.target)
    }
    /// Depth runs 0 to 1.
    pub fn projection(&self) -> DMat4 {
        perspective(self.fov.to_radians(), self.aspect, self.near, self.far)
    }
}
/// World to view, looking from `eye` to `target` with y up.
pub fn look_at(eye: DVec3, target: DVec3) -> DMat4 {
    let z = (eye - target).normalize();
    let mut x = DVec3::Y.cross(z);
    if x.length_squared() < 1e-12 {
        x = DVec3::X;
    }
    let x = x.normalize();
    let y = z.cross(x);
    DMat4::from_cols(x.extend(0.0), y.extend(0.0), z.extend(0.0), eye.extend(1.0)).inverse()
}
fn perspective(fov: f64, aspect: f64, near: f64, far: f64) -> DMat4 {
    let f = 1.0 / (fov / 2.0).tan();
    let r = far / (near - far);
    DMat4::from_cols_array(&[f / aspect, 0.0, 0.0, 0.0, 0.0, f, 0.0, 0.0, 0.0, 0.0, r, -1.0, 0.0, 0.0, r * near, 0.0])
}

#[derive(Clone, Debug)]
pub struct Lights {
    pub key: Rgb,
    pub key_pos: DVec3,
    /// What the lamps stand round and the shadows are sharpest at. Move it along with a camera that travels.
    pub at: DVec3,
    pub sky: Rgb,
    pub ground: Rgb,
    pub rim: Rgb,
    pub rim_pos: DVec3,
    pub exposure: f64,
    /// Half the width of the square the key lamp's shadows cover, and its near and far.
    pub shadow: [f64; 3],
    pub shadow_bias: f64,
    pub shadow_normal_bias: f64,
    /// Spread of the shadow per unit of depth, and the widest blur, in shadow map widths. Zero keeps one softness.
    pub lamp: [f64; 2],
}

/// Distance that swallows things: nothing of it before `near`, nothing but it past `far`, both measured from the camera.
/// Its colour also fills the picture where there is nothing at all.
#[derive(Clone, Copy, Debug)]
pub struct Fog {
    pub color: u32,
    pub near: f64,
    pub far: f64,
}

pub struct Scene {
    pub nodes: Vec<Node>,
    pub camera: Camera,
    pub lights: Lights,
    pub fog: Option<Fog>,
    /// The backdrop and the mat: everything that is the set and not the subject.
    pub set: Id,
    pub backdrop: Id,
    /// A game sets this when nothing has moved since its last call. The picture then stays, which spares phones most of
    /// their work. It is false again at every call.
    pub unchanged: bool,
    /// Keys, mouse and fingers, for games.
    pub input: crate::input::Input,
    pub(crate) speaker: crate::sound::Speaker,
    /// Places in `nodes` that removed things have left.
    free: Vec<Id>,
}

impl Index<Id> for Scene {
    type Output = Node;
    fn index(&self, i: Id) -> &Node {
        &self.nodes[i.0]
    }
}
impl IndexMut<Id> for Scene {
    fn index_mut(&mut self, i: Id) -> &mut Node {
        &mut self.nodes[i.0]
    }
}

/// The top of the tree.
pub const ROOT: Id = Id(0);

impl Scene {
    pub fn empty() -> Self {
        let mut s = Scene {
            nodes: vec![],
            camera: Camera { pos: DVec3::new(0.0, 0.0, 5.0), target: DVec3::ZERO, fov: 30.0, aspect: 1.0, near: 0.25, far: 80.0 },
            lights: Lights {
                key: [1.0; 3],
                key_pos: DVec3::ONE,
                at: DVec3::ZERO,
                sky: [1.0; 3],
                ground: [1.0; 3],
                rim: [0.0; 3],
                rim_pos: DVec3::ONE,
                exposure: 1.0,
                shadow: [4.0, 0.1, 40.0],
                shadow_bias: -0.0004,
                shadow_normal_bias: 0.02,
                lamp: [0.0; 2],
            },
            fog: None,
            set: ROOT,
            backdrop: ROOT,
            unchanged: false,
            input: Default::default(),
            speaker: Default::default(),
            free: vec![],
        };
        s.push(None, None);
        s
    }
    fn push(&mut self, mesh: Option<Mesh>, parent: Option<Id>) -> Id {
        let node = Node { name: String::new(), pos: DVec3::ZERO, rot: DQuat::IDENTITY, scale: DVec3::ONE, visible: true, mesh, parent, children: vec![] };
        let id = self.free.pop().unwrap_or(Id(self.nodes.len()));
        if id.0 < self.nodes.len() {
            self[id] = node;
        } else {
            self.nodes.push(node);
        }
        if let Some(p) = parent {
            self[p].children.push(id);
        }
        id
    }
    /// An empty group under `parent`.
    pub fn group(&mut self, parent: Id) -> Id {
        self.push(None, Some(parent))
    }
    pub fn mesh(&mut self, parent: Id, mesh: Mesh) -> Id {
        self.push(Some(mesh), Some(parent))
    }
    /// A copy of something and all that hangs from it. Copies share their geometry, so they cost nothing to sculpt.
    pub fn copy(&mut self, of: Id, parent: Id) -> Id {
        let src = self[of].clone();
        let id = self.push(src.mesh, Some(parent));
        let n = &mut self[id];
        (n.name, n.pos, n.rot, n.scale, n.visible) = (src.name, src.pos, src.rot, src.scale, src.visible);
        for c in src.children {
            self.copy(c, id);
        }
        id
    }
    /// Take something out for good, and all that hangs from it, for worlds that go on and on. Its `Id`s are used again
    /// for what is made next, so keep none of them.
    pub fn remove(&mut self, id: Id) {
        // Whoever has no parent is the top of the tree, or gone already.
        let Some(p) = self[id].parent.take() else { return };
        self[p].children.retain(|c| *c != id);
        let mut todo = vec![id];
        while let Some(i) = todo.pop() {
            let n = &mut self[i];
            (n.parent, n.mesh) = (None, None);
            todo.append(&mut n.children);
            self.free.push(i);
        }
    }
    /// Everything from `top` down, parents first, with its place in the world and whether it shows.
    pub fn walk(&self, top: Id) -> Vec<(Id, DMat4, bool)> {
        let mut at = DMat4::IDENTITY;
        let mut shows = true;
        let mut p = self[top].parent;
        while let Some(i) = p {
            at = self[i].matrix() * at;
            shows &= self[i].visible;
            p = self[i].parent;
        }
        let (mut out, mut todo) = (vec![], vec![(top, at, shows)]);
        while let Some((id, m, v)) = todo.pop() {
            let n = &self[id];
            let (m, v) = (m * n.matrix(), v && n.visible);
            out.push((id, m, v));
            todo.extend(n.children.iter().rev().map(|c| (*c, m, v)));
        }
        out
    }
    /// The box round something, in the world.
    pub fn bounds(&self, top: Id) -> (DVec3, DVec3) {
        let mut b = (DVec3::INFINITY, DVec3::NEG_INFINITY);
        for (id, m, _) in self.walk(top) {
            if let Some(mesh) = &self[id].mesh {
                for p in &mesh.geo.pos {
                    let q = m.transform_point3(Vec3::from(*p).as_dvec3());
                    b = (b.0.min(q), b.1.max(q));
                }
            }
        }
        b
    }
}
