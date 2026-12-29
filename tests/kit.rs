//! Shapes, sculpting, the sea, critters and the camera.
mod common;
use claymation::prelude::*;
use common::{edges, heights};

fn cut(f: Sdf, b: Bounds, detail: f64) -> Geometry {
    sculpt(&f, b, Sculpt { detail, ao: 0.0, ..Sculpt::default() })
}

#[test]
fn a_shape_inside_its_bounds_sculpts_to_a_closed_mesh() {
    let g = cut(sd::sphere(0.0, 0.3, 0.0, 0.25), [-0.35, 0.0, -0.35, 0.35, 0.6, 0.35], 40.0);
    assert!(g.idx.len() > 1000);
    assert_eq!(edges(&g).1, 0);
}
#[test]
fn a_shape_cut_by_its_bounds_is_closed_with_a_flat_face() {
    let g = cut(sd::ellipsoid(0.0, 0.07, 0.0, 0.17, 0.09, 0.22), [-0.25, 0.0, -0.3, 0.25, 0.2, 0.3], 60.0);
    assert_eq!(edges(&g).1, 0);
    assert!(heights(&g).0.abs() < 0.01);
}
#[test]
fn a_shape_larger_than_its_bounds_becomes_a_closed_block() {
    let g = cut(sd::cube(0.0, 0.0, 0.0, 0.5, 0.5, 0.5, 0.1), [-0.3, -0.3, -0.3, 0.3, 0.3, 0.3], 30.0);
    assert!(!g.idx.is_empty());
    assert_eq!(edges(&g).1, 0);
}
#[test]
fn faces_point_outward() {
    let g = cut(sd::sphere(0.0, 0.0, 0.0, 0.25), [-0.3, -0.3, -0.3, 0.3, 0.3, 0.3], 40.0);
    let volume: f64 = g.idx.chunks(3).map(|t| { let [a, b, c] = [0, 1, 2].map(|k| glam::Vec3::from(g.pos[t[k] as usize]).as_dvec3()); a.dot(b.cross(c)) / 6.0 }).sum();
    let ball = 4.0 / 3.0 * PI * 0.25f64.powi(3);
    assert!((volume - ball).abs() < ball * 0.02, "{volume} against {ball}");
}
#[test]
fn a_cone_stands_flat_inside_its_base_and_height() {
    let f = sd::cone(0.0, 0.0, 0.0, 0.3, 0.0, 0.6);
    assert!(f.eval(0.0, 0.01, 0.0) < 0.0 && f.eval(0.0, 0.55, 0.0) < 0.0);
    assert!(f.eval(0.0, -0.01, 0.0) > 0.0 && f.eval(0.0, 0.61, 0.0) > 0.0 && f.eval(0.31, 0.02, 0.0) > 0.0);
    for x in [0.0, 0.1, 0.2] {
        assert!(f.eval(x, 0.0, 0.0).abs() < 1e-9);
    }
    // A distance field must never claim more room than there is, or sculpting skips past the surface.
    let r = |i: i64, k: i64| hash3(i, k, 0, 9);
    for i in 0..4000 {
        let p = [r(i, 0) - 0.5, r(i, 1) - 0.2, r(i, 2) - 0.5];
        let q = [0, 1, 2].map(|k| p[k] + (r(i, 3 + k as i64) - 0.5) * 0.1);
        let far = (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f64>().sqrt();
        assert!((f.eval(p[0], p[1], p[2]) - f.eval(q[0], q[1], q[2])).abs() <= far * 1.001);
    }
    let g = cut(f, [-0.35, 0.0, -0.35, 0.35, 0.65, 0.35], 60.0);
    assert_eq!(edges(&g).1, 0);
    assert!(heights(&g).0.abs() < 0.01);
}
#[test]
fn a_drop_dips_below_its_base_and_ends_at_its_height() {
    let f = sd::drop(0.0, 0.0, 0.0, 0.09, 0.02, 0.2);
    assert!(f.eval(0.0, -0.04, 0.0) < 0.0);
    assert!(f.eval(0.0, 0.2, 0.0).abs() < 1e-9);
}
#[test]
fn a_sea_closes_its_loop_and_keeps_its_foam_round_the_rocks() {
    let s = Sea { width: 4.0, depth: 3.0, spacing: 0.1, shores: vec![[0.0, 0.0, 0.5]], ..Sea::default() };
    let (a, b, c) = (s.pose(0.0), s.pose(1.3), s.pose(4.0));
    let far = |p: &Geometry, q: &Geometry| p.pos.iter().zip(&q.pos).flat_map(|(p, q)| (0..3).map(move |k| (p[k] - q[k]).abs())).fold(0.0, f32::max);
    assert!(far(&a, &b) > 0.02, "the waves move");
    assert!(far(&a, &c) < 1e-4, "the loop closes");
    let (mut ring, mut open) = (0f32, 1f32);
    for (p, c) in c.pos.iter().zip(c.col.as_ref().unwrap()) {
        let (d, lum) = (p[0].hypot(p[2]), c.iter().sum::<f32>() / 3.0);
        if (d - 0.52).abs() < 0.06 { ring = ring.max(lum) }
        if d > 1.6 { open = open.min(lum) }
    }
    assert!(ring > 0.8 && open < 0.4, "foam {ring} by the rock, {open} in the troughs");
}
fn looking(aspect: f64, f: Frame) -> Scene {
    let mut s = Scene::empty();
    s.camera.frame(aspect, f);
    s
}
#[test]
fn a_camera_behind_a_runner_sees_further_on_a_phone() {
    let see = |target, dir, width| looking(9.0 / 16.0, Frame { target, dir, width, height: 3.0, ..Frame::default() }).camera;
    let (side, behind) = (see([1.0, 0.5, 0.0], [0.0, 0.4, 1.0], 4.0), see([1.5, 0.3, 0.0], [-1.0, 0.6, 0.4], 3.0));
    let from = dvec3(0.0, 0.2, 0.0);
    let (a, b) = (side.reach(from, DVec3::X, 60.0), behind.reach(from, DVec3::X, 60.0));
    assert!(a > 0.5 && a < 5.0 && b > 2.0 * a, "side-on {a}, behind {b}");
    assert_eq!(side.reach(dvec3(0.0, 50.0, 0.0), DVec3::X, 60.0), 0.0);
}
#[test]
fn overlap_falls_as_the_camera_rises() {
    let view = |up: f64, x: f64| {
        let mut s = looking(16.0 / 9.0, Frame { target: [0.0, 0.2, 0.0], dir: [0.0, up, 1.0], width: 3.0, height: 1.7, ..Frame::default() });
        let block = piece(sd::cube(0.0, 0.0, 0.0, 0.2, 0.2, 0.2, 0.0), [-0.25, -0.25, -0.25, 0.25, 0.25, 0.25], 0xffffff, seed(1).lumps(0.0).dents(0).aloft());
        let (front, back) = (s.mesh(ROOT, block.clone()), s.mesh(ROOT, block));
        s[front].at(0.0, 0.2, 0.4);
        s[back].at(x, 0.2, -0.4);
        overlap(&s, front, back)
    };
    let (low, high) = (view(0.1, 0.0), view(1.2, 0.0));
    assert!(low > 0.6 && high < low / 2.0, "low {low}, high {high}");
    assert_eq!(view(0.1, 3.0), 0.0);
}
#[test]
fn paint_goes_on_top_of_the_baked_shade() {
    let ball = |o: Piece| piece(sd::sphere(0.0, 0.3, 0.0, 0.25), [-0.3, 0.0, -0.3, 0.3, 0.6, 0.3], 0xffffff, o.detail(40.0).lumps(0.0));
    let (plain, two) = (ball(seed(1)), ball(seed(1).paint(|x, _, _, _| hex(if x < 0.0 { 0xff0000 } else { 0x0000ff }))));
    let (ao, col) = (plain.geo.col.as_ref().unwrap(), two.geo.col.as_ref().unwrap());
    for (i, p) in two.geo.pos.iter().enumerate() {
        let (on, off) = if p[0] < 0.0 { (0, 2) } else { (2, 0) };
        assert!(col[i][off] == 0.0 && col[i][on] > 0.0 && (col[i][on] - ao[i][on]).abs() < 1e-5);
    }
}
#[test]
fn a_critter_stands_on_its_paws_in_every_pose() {
    for pose in [Pose::Stand, Pose::Sit, Pose::Loaf, Pose::Curl] {
        let mut s = Scene::empty();
        let c = s.critter(ROOT, &Critter { pose, ears: Ears::Fox, tail: Tail::Brush, detail: 40.0, points: Some(0x222222), ..Critter::default() });
        let (lo, hi) = s.bounds(c.group);
        assert!(lo.y.abs() < 0.02, "{pose:?} rests on the ground ({})", lo.y);
        assert!((0.6..2.0).contains(&(hi.x - lo.x)), "{pose:?} is about a unit long");
        assert!(s[c.body].mesh.as_ref().unwrap().geo.triangles() > 2000 && s[c.head].children.len() >= 3);
    }
    // Four legs: body in every corner of a slice just above the ground, and daylight between.
    let mut s = Scene::empty();
    let c = s.critter(ROOT, &Critter { tail: Tail::None, detail: 60.0, ..Critter::default() });
    let feet: Vec<[f32; 3]> = s[c.body].mesh.as_ref().unwrap().geo.pos.iter().copied().filter(|p| (p[1] - 0.15).abs() < 0.01).collect();
    let corners: std::collections::HashSet<_> = feet.iter().map(|p| (p[0] > 0.0, p[2] > 0.0)).collect();
    assert_eq!(corners.len(), 4);
    assert!(feet.iter().all(|p| p[0].abs() >= 0.1 && p[2].abs() >= 0.02));
}
#[test]
fn baked_bread_is_brown_on_top_and_pale_in_its_cuts() {
    let paint = baked(Some(sd::capsule([-0.2, 0.3, 0.0], [0.2, 0.3, 0.0], 0.05, 0.05)), 0.0, 1);
    let lum = |c: Rgb| c.iter().sum::<f64>();
    let (top, side, slash) = (lum(paint(0.0, 0.2, 0.25, DVec3::Y)), lum(paint(0.3, 0.05, 0.0, DVec3::X)), lum(paint(0.0, 0.26, 0.0, DVec3::Y)));
    assert!(top < side && slash > side, "top {top}, side {side}, cut {slash}");
}
