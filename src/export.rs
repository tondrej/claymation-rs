//! Take a clay scene into Blender, a game engine, an AR viewer or a slicer.
//!
//! What comes along: every sculpted piece with its lumps, dents and baked shade (vertex colours), its colour and how
//! matte or waxy it is (glTF PBR with sheen and clearcoat), the camera, and the motion as stop-motion keys (STEP, so it
//! plays on twos in any viewer). What stays behind: the marks the clay shader draws (finger marks and the boil), glows,
//! the lens, the lights, and the set unless you ask for it. A scene that makes new geometry every frame exports one pose.

use crate::scene::{Id, Look, Material, ROOT, Rgb, Scene, hex_of, to_srgb};
use crate::stage::Stage;
use glam::{DMat3, DQuat, DVec3, Vec3};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::fmt::Write;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct Export {
    /// Pose the scene at this second and export it still, instead of its whole loop.
    pub at: Option<f64>,
    /// Bring the backdrop and the mat.
    pub set: bool,
    /// World units to metres. The kit's units are about 5 cm on a real set: 0.05 makes a true-size miniature.
    pub scale: f64,
    pub name: String,
}
impl Default for Export {
    fn default() -> Self {
        Export { at: None, set: false, scale: 1.0, name: "clay".into() }
    }
}

fn tops(scene: &Scene, set: bool) -> Vec<Id> {
    scene[ROOT].children.iter().copied().filter(|&c| set || c != scene.set).collect()
}

/// The binary half of a .glb: views into one buffer, and what each holds.
#[derive(Default)]
struct Bin {
    bytes: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}
impl Bin {
    /// Returns the number of the accessor. `target` is 34962 for vertices, 34963 for indices, 0 for anything else.
    fn put<T: bytemuck::NoUninit>(&mut self, data: &[T], target: u32, mut about: Value) -> usize {
        let raw: &[u8] = bytemuck::cast_slice(data);
        let mut view = json!({"buffer": 0, "byteOffset": self.bytes.len(), "byteLength": raw.len()});
        if target != 0 {
            view["target"] = json!(target);
        }
        self.bytes.extend_from_slice(raw); // always whole floats or u32s, so it stays aligned to four bytes
        about["bufferView"] = json!(self.views.len());
        about["count"] = json!(data.len());
        self.views.push(view);
        self.accessors.push(about);
        self.accessors.len() - 1
    }
}
const FLOAT: u32 = 5126;

fn gltf_material(m: &Material) -> Value {
    let [r, g, b] = m.color;
    let mut ext = Map::new();
    if m.look == Look::Flat {
        ext.insert("KHR_materials_unlit".into(), json!({}));
    } else {
        if m.sheen > 0.0 {
            let c = m.sheen_color.map(|v| (v * m.sheen).clamp(0.0, 1.0));
            ext.insert("KHR_materials_sheen".into(), json!({"sheenColorFactor": c, "sheenRoughnessFactor": m.sheen_roughness}));
        }
        if m.clearcoat > 0.0 {
            ext.insert("KHR_materials_clearcoat".into(), json!({"clearcoatFactor": m.clearcoat, "clearcoatRoughnessFactor": m.clearcoat_roughness}));
        }
    }
    let mut v = json!({
        "name": format!("clay #{:06x}", hex_of(m.color)),
        "pbrMetallicRoughness": {"baseColorFactor": [r, g, b, m.opacity], "metallicFactor": 0, "roughnessFactor": m.roughness},
    });
    if !ext.is_empty() {
        v["extensions"] = Value::Object(ext);
    }
    if m.transparent {
        v["alphaMode"] = json!("BLEND");
    }
    if m.double_sided {
        v["doubleSided"] = json!(true);
    }
    v
}

/// Where a node was on every frame.
#[derive(Default)]
struct Track {
    pos: Vec<[f32; 3]>,
    rot: Vec<[f32; 4]>,
    scale: Vec<[f32; 3]>,
    shown: bool,
}
fn moves<const N: usize>(keys: &[[f32; N]]) -> bool {
    keys.iter().any(|k| k.iter().zip(&keys[0]).any(|(a, b)| (a - b).abs() > 1e-6))
}
/// glTF has no way to hide a node, so a hidden one has no size.
fn size(shown: bool, s: DVec3) -> [f32; 3] {
    if shown { s.as_vec3().into() } else { [0.0; 3] }
}
fn turn(q: DQuat) -> [f32; 4] {
    q.normalize().as_quat().into()
}

/// The scene as binary glTF, with its camera and, unless `at` is given, its motion over the loop.
pub fn to_glb(stage: &mut Stage, o: &Export) -> Vec<u8> {
    let (fps, looped) = (stage.clock.fps, stage.meta.looped);
    let frames = ((stage.meta.seconds * fps).round() as usize).max(1);
    let mut tracks: Vec<Track> = vec![];
    if o.at.is_none() {
        for f in 0..frames {
            stage.pose(f as f64 / fps);
            tracks.resize_with(stage.scene.nodes.len(), Track::default);
            for (n, t) in stage.scene.nodes.iter().zip(&mut tracks) {
                t.pos.push(n.pos.as_vec3().into());
                // The same turn has two names, q and -q: keep to the one nearer the last.
                let (mut q, last) = (turn(n.rot), t.rot.last().copied().unwrap_or([0.0; 4]));
                if q.iter().zip(&last).map(|(a, b)| a * b).sum::<f32>() < 0.0 {
                    q = q.map(|v| -v);
                }
                t.rot.push(q);
                t.scale.push(size(n.visible, n.scale));
                t.shown |= n.visible;
            }
        }
        // A loop ends where it began: one more key, so the clip lasts all of it.
        if looped {
            for t in &mut tracks {
                t.pos.push(t.pos[0]);
                t.rot.push(t.rot[0]);
                t.scale.push(t.scale[0]);
            }
        }
    }
    stage.pose(o.at.unwrap_or(stage.meta.still));
    let scene = &stage.scene;

    let mut bin = Bin::default();
    let (mut nodes, mut meshes, mut materials) = (vec![], vec![], vec![]);
    let (mut mesh_at, mut material_at, mut parts) = (HashMap::new(), HashMap::new(), HashMap::new());
    let (mut channels, mut samplers, mut times) = (vec![], vec![], None);
    nodes.push(json!({"name": o.name, "scale": [o.scale, o.scale, o.scale], "children": []}));
    let mut todo: Vec<(Id, usize)> = tops(scene, o.set).into_iter().rev().map(|i| (i, 0)).collect();
    while let Some((id, parent)) = todo.pop() {
        let n = &scene[id];
        let track = tracks.get(id.0);
        if !track.map_or(n.visible, |t| t.shown) {
            continue;
        }
        let me = nodes.len();
        nodes[parent]["children"].as_array_mut().expect("made with children").push(json!(me));
        let mut node = json!({"translation": n.pos.as_vec3().to_array(), "rotation": turn(n.rot), "scale": size(n.visible, n.scale), "children": []});
        if !n.name.is_empty() {
            node["name"] = json!(n.name);
        }
        if let Some(mesh) = n.mesh.as_ref().filter(|m| m.mat.look != Look::Glow && !m.geo.idx.is_empty()) {
            let colored = mesh.mat.vertex_colors && mesh.geo.col.is_some();
            let key = (mesh.geo.id, Arc::as_ptr(&mesh.mat));
            let at = *mesh_at.entry(key).or_insert_with(|| {
                let material = *material_at.entry(Arc::as_ptr(&mesh.mat)).or_insert_with(|| {
                    materials.push(gltf_material(&mesh.mat));
                    materials.len() - 1
                });
                let (attributes, indices) = parts
                    .entry((mesh.geo.id, colored))
                    .or_insert_with(|| {
                        let g = &mesh.geo;
                        let (lo, hi) = g.extent();
                        let of = |kind| json!({"componentType": FLOAT, "type": kind});
                        let place = json!({"componentType": FLOAT, "type": "VEC3", "min": lo.to_array(), "max": hi.to_array()});
                        let nrm: Vec<[f32; 3]> = g.nrm.iter().map(|n| Vec3::from(*n).normalize_or(Vec3::Y).into()).collect();
                        let mut a = json!({"POSITION": bin.put(&g.pos, 34962, place), "NORMAL": bin.put(&nrm, 34962, of("VEC3"))});
                        if let Some(col) = g.col.as_ref().filter(|_| colored) {
                            // A few pieces brighten themselves with colours above 1; glTF allows none.
                            let col: Vec<[f32; 3]> = col.iter().map(|c| c.map(|v| v.clamp(0.0, 1.0))).collect();
                            a["COLOR_0"] = json!(bin.put(&col, 34962, of("VEC3")));
                        }
                        (a, bin.put(&g.idx, 34963, json!({"componentType": 5125, "type": "SCALAR"})))
                    })
                    .clone();
                meshes.push(json!({"primitives": [{"attributes": attributes, "indices": indices, "material": material}]}));
                meshes.len() - 1
            });
            node["mesh"] = json!(at);
        }
        nodes.push(node);
        if let Some(t) = track {
            let mut key = |bin: &mut Bin, path: &str, out: usize| {
                let input = *times.get_or_insert_with(|| {
                    let s: Vec<f32> = (0..t.pos.len()).map(|f| (f as f64 / fps) as f32).collect();
                    bin.put(&s, 0, json!({"componentType": FLOAT, "type": "SCALAR", "min": [0.0], "max": [s[s.len() - 1]]}))
                });
                channels.push(json!({"sampler": samplers.len(), "target": {"node": me, "path": path}}));
                samplers.push(json!({"input": input, "output": out, "interpolation": "STEP"}));
            };
            let of = |kind| json!({"componentType": FLOAT, "type": kind});
            if moves(&t.pos) {
                let out = bin.put(&t.pos, 0, of("VEC3"));
                key(&mut bin, "translation", out);
            }
            if moves(&t.rot) {
                let out = bin.put(&t.rot, 0, of("VEC4"));
                key(&mut bin, "rotation", out);
            }
            if moves(&t.scale) {
                let out = bin.put(&t.scale, 0, of("VEC3"));
                key(&mut bin, "scale", out);
            }
        }
        todo.extend(n.children.iter().rev().map(|c| (*c, me)));
    }
    let cam = &scene.camera;
    let (_, rot, pos) = cam.view().inverse().to_scale_rotation_translation();
    let me = nodes.len();
    nodes[0]["children"].as_array_mut().expect("made with children").push(json!(me));
    nodes.push(json!({"name": "camera", "camera": 0, "translation": pos.as_vec3().to_array(), "rotation": turn(rot)}));
    // An empty list of children is not allowed.
    for n in &mut nodes {
        if n["children"].as_array().is_some_and(Vec::is_empty) {
            n.as_object_mut().expect("an object").remove("children");
        }
    }

    let used: Vec<&str> = ["KHR_materials_sheen", "KHR_materials_clearcoat", "KHR_materials_unlit"].into_iter().filter(|e| materials.iter().any(|m| m["extensions"].get(e).is_some())).collect();
    let mut doc = json!({
        "asset": {"version": "2.0", "generator": "claymation"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": nodes,
        "cameras": [{"type": "perspective", "perspective": {"yfov": cam.fov.to_radians(), "aspectRatio": cam.aspect, "znear": cam.near, "zfar": cam.far}}],
        "buffers": [{"byteLength": bin.bytes.len()}],
    });
    for (name, list) in [("meshes", meshes), ("materials", materials), ("accessors", bin.accessors), ("bufferViews", bin.views)] {
        if !list.is_empty() {
            doc[name] = Value::Array(list);
        }
    }
    if !used.is_empty() {
        doc["extensionsUsed"] = json!(used);
    }
    if !channels.is_empty() {
        doc["animations"] = json!([{"name": "loop", "channels": channels, "samplers": samplers}]);
    }
    let mut text = doc.to_string().into_bytes();
    text.resize(text.len().next_multiple_of(4), b' ');
    let total = 12 + 8 + text.len() + 8 + bin.bytes.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend([2, total as u32, text.len() as u32].into_iter().flat_map(u32::to_le_bytes));
    out.extend_from_slice(b"JSON");
    out.extend(text);
    out.extend((bin.bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.extend(bin.bytes);
    out
}

/// The scene as it stands, as Wavefront OBJ and its material file. Colours are baked into the vertices with their
/// shade, for the viewers and slicers that read them there; the .mtl holds the flat colours for those that do not.
pub fn to_obj(scene: &Scene, o: &Export) -> (String, String) {
    let file = o.name.replace(char::is_whitespace, "_");
    let mut obj = format!("# {}: exported from claymation. Units: scene units x {}.\nmtllib {file}.mtl\n", o.name, o.scale);
    let mut mtl = format!("# {}: flat colours of the clay pieces\n", o.name);
    let mut known: HashMap<*const Material, usize> = HashMap::new();
    let (mut base, mut count) = (1, 0);
    for (id, at, shows) in tops(scene, o.set).into_iter().flat_map(|t| scene.walk(t)) {
        let Some(mesh) = scene[id].mesh.as_ref().filter(|m| shows && m.mat.look != Look::Glow) else { continue };
        let (g, m, next) = (&mesh.geo, &mesh.mat, known.len());
        let mat = *known.entry(Arc::as_ptr(m)).or_insert_with(|| {
            let [r, g, b] = to_srgb(m.color);
            let shine = ((1.0 - m.roughness) * 200.0).round();
            let _ = write!(mtl, "\nnewmtl clay_{next}\nKd {r:.4} {g:.4} {b:.4}\nKa 0 0 0\nKs 0.04 0.04 0.04\nNs {shine}\nd {}\nillum 2\n", m.opacity);
            next
        });
        let name = if scene[id].name.is_empty() { "piece".into() } else { scene[id].name.replace(char::is_whitespace, "_") };
        let _ = write!(obj, "o {name}_{count}\nusemtl clay_{mat}\n");
        count += 1;
        let shade: Option<&Vec<[f32; 3]>> = g.col.as_ref().filter(|_| m.vertex_colors);
        for (i, p) in g.pos.iter().enumerate() {
            let p = at.transform_point3(Vec3::from(*p).as_dvec3()) * o.scale;
            let c: Rgb = shade.map_or(m.color, |s| [0, 1, 2].map(|k| m.color[k] * s[i][k] as f64));
            let [r, g, b] = to_srgb(c).map(|v| v.clamp(0.0, 1.0));
            let _ = writeln!(obj, "v {:.5} {:.5} {:.5} {r:.4} {g:.4} {b:.4}", p.x, p.y, p.z);
        }
        let upright = DMat3::from_mat4(at).inverse().transpose();
        for n in &g.nrm {
            let n = (upright * Vec3::from(*n).as_dvec3()).normalize_or(DVec3::Y);
            let _ = writeln!(obj, "vn {:.4} {:.4} {:.4}", n.x, n.y, n.z);
        }
        let mirrored = at.determinant() < 0.0; // turns its faces inside out
        for t in g.idx.as_chunks::<3>().0 {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| i as usize + base);
            let (b, c) = if mirrored { (c, b) } else { (b, c) };
            let _ = writeln!(obj, "f {a}//{a} {b}//{b} {c}//{c}");
        }
        base += g.pos.len();
    }
    (obj, mtl)
}
