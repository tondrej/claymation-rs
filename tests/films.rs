//! Whole films, start to finish: drawn on the graphics device, looped, and exported.
use claymation::export::{Export, to_glb, to_obj};
use claymation::gpu::Gpu;
use claymation::prelude::*;
use claymation::scenes::FILMS;
use claymation::stage::Stage;
use serde_json::Value;

fn build_ball(s: &mut Scene) -> Live {
    s.piece(ROOT, sd::sphere(0.0, 0.6, 0.0, 0.6), [-0.7, -0.1, -0.7, 0.7, 1.3, 0.7], 0xfafafa, seed(1));
    Live::default().resize(|s, a| {
        s.camera.frame(a, Frame { target: [0.0, 0.6, 0.0], dir: [0.0, 0.0, 1.0], width: 1.4, height: 1.4, ..Frame::default() });
    })
}
#[test]
fn white_clay_in_snow_light_is_white_where_lit_and_blue_in_the_shade() {
    let meta = || Meta { size: (160, 160), light: "snow", set: Set { backdrop: 0xdfe8f2, ..Set::default() }, lens: None, ..Meta::default() };
    let film = Film { name: "ball", about: "", meta, build: build_ball };
    let px = Stage::new(&film, meta(), 1.0).unwrap().shoot(&mut Gpu::new().unwrap(), 0.0, 160, 160, 1).unwrap();
    let mean = |x: usize, y: usize| {
        let sum = (0..144).fold([0.0; 3], |s, i| [0, 1, 2].map(|c| s[c] + px[((y + i / 12) * 160 + x + i % 12) * 4 + c] as f64));
        sum.map(|v| v / 144.0)
    };
    let (lit, shade) = (mean(50, 45), mean(100, 125));
    assert!(lit.iter().all(|v| *v > 220.0) && (lit[0] - lit[2]).abs() < 10.0, "lit {lit:?}");
    assert!(shade[2] - shade[0] > 15.0, "shade {shade:?}");
    assert!(px.chunks(4).all(|p| p[..3].iter().any(|v| *v < 252)), "nothing burns out");
}
#[test]
fn every_film_draws_moves_and_closes_its_loop() {
    let mut gpu = Gpu::new().unwrap();
    for film in &FILMS {
        let meta = (film.meta)();
        let (secs, aspect) = (meta.seconds, meta.size.0 as f64 / meta.size.1 as f64);
        let (w, h) = ((240.0 * aspect.sqrt()) as u32, (240.0 / aspect.sqrt()) as u32);
        let mut stage = Stage::new(film, meta, aspect).unwrap();
        let mut at = |t| stage.shoot(&mut gpu, t, w, h, 1).unwrap();
        let (a, b, c) = (at(0.0), at(secs * 0.4), at(secs));
        assert_eq!(a, c, "{} loops", film.name);
        assert!(a != b, "{} moves", film.name);
        assert!(a.chunks(4).all(|p| p[3] == 255));
        let shades: std::collections::HashSet<_> = a.chunks(4).map(|p| [p[0] / 16, p[1] / 16, p[2] / 16]).collect();
        assert!(shades.len() > 20, "{} is a picture, not a blank", film.name);
        // With the set left out the corners are see-through and something still stands in the middle.
        stage.clear();
        let d = stage.shoot(&mut gpu, 0.0, w, h, 1).unwrap();
        // Breakfast's table is part of the breakfast, not of the set, and fills the picture.
        assert!(film.name == "breakfast" || d.chunks(4).any(|p| p[3] == 0), "{} is cut out", film.name);
        assert!(d.chunks(4).any(|p| p[3] == 255), "{} is still there", film.name);
    }
}

/// Read a .glb the way a viewer would, checking every number that points somewhere.
fn check(glb: &[u8]) -> Value {
    let word = |i: usize| u32::from_le_bytes(glb[i..i + 4].try_into().unwrap()) as usize;
    assert_eq!((&glb[..4], word(4), word(8)), (&b"glTF"[..], 2, glb.len()));
    let text = word(12);
    assert!(text % 4 == 0 && &glb[16..20] == b"JSON");
    let doc: Value = serde_json::from_slice(&glb[20..20 + text]).unwrap();
    let bin = &glb[28 + text..];
    assert_eq!((word(20 + text), &glb[24 + text..28 + text]), (bin.len(), &b"BIN\0"[..]));
    assert_eq!(doc["buffers"][0]["byteLength"], bin.len());
    let n = |v: &Value| v.as_u64().unwrap() as usize;
    let list = |k: &str| doc[k].as_array().unwrap();
    let floats = |i: usize| -> Vec<f32> {
        let v = &doc["bufferViews"][n(&doc["accessors"][i]["bufferView"])];
        let from = n(&v["byteOffset"]);
        bin[from..from + n(&v["byteLength"])].chunks(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect()
    };
    for (i, a) in list("accessors").iter().enumerate() {
        let wide = match a["type"].as_str().unwrap() { "SCALAR" => 1, "VEC3" => 3, "VEC4" => 4, t => panic!("{t}") };
        let v = &doc["bufferViews"][n(&a["bufferView"])];
        assert_eq!(n(&v["byteLength"]), n(&a["count"]) * wide * 4);
        if n(&a["componentType"]) == 5126 { assert!(floats(i).iter().all(|v| v.is_finite())) }
    }
    for m in list("meshes") {
        let p = &m["primitives"][0];
        let count = n(&doc["accessors"][n(&p["attributes"]["POSITION"])]["count"]);
        for a in p["attributes"].as_object().unwrap().values() { assert_eq!(n(&doc["accessors"][n(a)]["count"]), count) }
        let v = &doc["bufferViews"][n(&doc["accessors"][n(&p["indices"])]["bufferView"])];
        let from = n(&v["byteOffset"]);
        assert!(bin[from..from + n(&v["byteLength"])].chunks(4).all(|b| (u32::from_le_bytes(b.try_into().unwrap()) as usize) < count));
        assert!(n(&p["material"]) < list("materials").len());
        if let Some(c) = p["attributes"].get("COLOR_0") { assert!(floats(n(c)).iter().all(|v| (0.0..=1.0).contains(v))) }
    }
    // Every node hangs in one place only.
    let mut parents = vec![0; list("nodes").len()];
    for k in list("nodes") {
        k["children"].as_array().into_iter().flatten().for_each(|c| parents[n(c)] += 1);
        if let Some(m) = k.get("mesh") { assert!(n(m) < list("meshes").len()) }
    }
    assert!(parents[0] == 0 && parents[1..].iter().all(|p| *p == 1));
    doc
}
#[test]
fn every_film_exports_as_a_sound_model_with_its_motion() {
    for film in &FILMS {
        let mut stage = Stage::new(film, (film.meta)(), 16.0 / 9.0).unwrap();
        let doc = check(&to_glb(&mut stage, &Export { scale: 0.05, name: film.name.into(), ..Export::default() }));
        let anim = &doc["animations"][0];
        assert!(!anim["channels"].as_array().unwrap().is_empty(), "{} moves", film.name);
        assert!(anim["samplers"].as_array().unwrap().iter().all(|s| s["interpolation"] == "STEP"));
        let last = doc["accessors"][anim["samplers"][0]["input"].as_u64().unwrap() as usize]["max"][0].as_f64().unwrap();
        assert!((last - stage.meta.seconds).abs() < 1e-6, "{} lasts its whole loop", film.name);
        let still = check(&to_glb(&mut stage, &Export { at: Some(0.5), ..Export::default() }));
        assert!(still.get("animations").is_none());
    }
}
#[test]
fn an_obj_has_colours_and_turns_mirrored_pieces_the_right_way_out() {
    let mut s = Scene::empty();
    let ball = piece(sd::sphere(0.0, 0.0, 0.0, 0.2), [-0.3, -0.3, -0.3, 0.3, 0.3, 0.3], 0xd9654b, seed(1).detail(30.0).aloft());
    s.mesh(ROOT, ball.clone());
    let twin = s.mesh(ROOT, ball);
    s[twin].at(1.0, 0.0, 0.0).stretch(-1.0, 1.0, 1.0);
    let (obj, mtl) = to_obj(&s, &Export { set: true, scale: 2.0, ..Export::default() });
    assert_eq!(mtl.matches("newmtl").count(), 1);
    let (mut pos, mut volumes) = (vec![], vec![]);
    for l in obj.lines() {
        let w: Vec<&str> = l.split_whitespace().collect();
        match w[0] {
            "o" => volumes.push(0.0),
            "v" => { let v: Vec<f64> = w[1..].iter().map(|n| n.parse().unwrap()).collect(); assert!(v.len() == 6 && v[3..].iter().all(|c| (0.0..=1.0).contains(c))); pos.push(DVec3::new(v[0], v[1], v[2])) }
            "f" => { let p = [1, 2, 3].map(|k| pos[w[k].split('/').next().unwrap().parse::<usize>().unwrap() - 1]); *volumes.last_mut().unwrap() += p[0].dot(p[1].cross(p[2])) / 6.0 }
            _ => {}
        }
    }
    assert_eq!(volumes.len(), 2);
    assert!(volumes.iter().all(|v| (0.2..0.35).contains(v)), "{volumes:?}"); // a ball of radius 0.4 is 0.268
}
