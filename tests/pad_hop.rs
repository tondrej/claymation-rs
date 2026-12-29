//! The rules of Pad Hop, without drawing any of it.
#[path = "../examples/pad_hop/rules.rs"]
#[allow(dead_code)]
mod rules;

use rules::*;
use std::f64::consts::PI;

const FRAME: f64 = 1.0 / 12.0;

fn run(g: &mut Game, from: f64, to: f64) {
    let mut t = from;
    while t <= to + 1e-9 {
        g.step(t);
        t += FRAME;
    }
}
/// The first moment a hop forward from the middle of the shore lands on a pad, or does not.
fn when(row: &Row, lands: bool, grace: f64) -> f64 {
    (0..).map(|k| k as f64 * FRAME).find(|t| row.pad_at(0.0, t + HOP_TIME, grace).is_some() == lands).unwrap()
}

#[test]
fn a_seed_always_builds_the_same_pond_and_the_same_as_the_original() {
    assert_eq!(Row::new(5, 42), Row::new(5, 42));
    assert_ne!(Row::new(5, 42), Row::new(5, 43));
    // From logic.js of the original, makeRow(1, 1) and makeRow(50, 123456).
    let same = |r: Row, dir: f64, speed: f64, x0: f64, radius: f64, kind: usize| {
        let p = r.pads[0];
        assert!(r.dir == dir && p.kind == kind, "{r:?}");
        assert!((r.speed - speed).abs() < 1e-12 && (p.x0 - x0).abs() < 1e-12 && (p.radius - radius).abs() < 1e-12, "{r:?}");
    };
    same(Row::new(1, 1), -1.0, 0.6877232027597106, -4.7232345731277015, 0.49918147872636714, 0);
    same(Row::new(50, 123456), -1.0, 1.3816037230348837, 2.1306375876534744, 0.5575870032173893, 2);
}
#[test]
fn water_rows_have_pads_that_fit_the_loop() {
    assert!(is_bank(0) && is_bank(REST) && is_bank(REST * 3) && !is_bank(1));
    for i in (1..200).filter(|i| !is_bank(*i)) {
        let r = Row::new(i, 7);
        assert!((3..=5).contains(&r.pads.len()));
        assert!(r.speed > 0.4 && r.speed < 1.9, "row {i} speed {}", r.speed);
        assert!(r.pads.iter().all(|p| p.radius > 0.37 && p.radius < 0.67 && p.x0.abs() <= LOOP / 2.0));
    }
}
#[test]
fn pads_drift_and_come_back_after_a_full_loop() {
    let r = Row::new(3, 9);
    let x = |t| r.pad_x(&r.pads[0], t);
    assert!(wrap(x(LOOP / r.speed) - x(0.0)).abs() < 1e-9);
    assert!((x(1.0) - x(0.0)).abs() > 0.1);
}
#[test]
fn a_landing_scores_and_rides_the_pad() {
    let mut g = Game::new(3);
    let row = g.row(1).clone();
    let t = when(&row, true, 0.5);
    assert!(g.input(Hop::Up, t));
    run(&mut g, t, t + HOP_TIME + 0.1);
    assert!(g.state == State::Playing && g.score == 1 && g.at.pad.is_some());
    let moved = g.stand_x(t + HOP_TIME + 0.7) - g.stand_x(t + HOP_TIME + 0.2);
    assert!((moved - row.dir * row.speed * 0.5).abs() < 1e-6, "the frog moves with its pad");
}
#[test]
fn a_miss_is_a_splash() {
    let mut g = Game::new(3);
    let t = when(&g.row(1).clone(), false, 1.6);
    g.input(Hop::Up, t);
    run(&mut g, t, t + HOP_TIME + 0.1);
    assert!(matches!(g.state, State::Over(End::Splash, _)) && g.score == 0);
    assert_eq!(g.pose(t + HOP_TIME + 2.0).sink, 1.0);
    assert!(!g.input(Hop::Up, t + 3.0), "it is over");
}
#[test]
fn a_pad_carries_a_waiting_frog_into_the_reeds() {
    let mut g = Game::new(3);
    let row = g.row(1).clone();
    let t = when(&row, true, 0.5);
    g.input(Hop::Up, t);
    run(&mut g, t, t + LOOP / row.speed);
    let State::Over(End::Reeds, at) = g.state else { panic!("{:?}", g.state) };
    assert!(g.pose(at).x.abs() > EDGE - 0.2);
}
#[test]
fn banks_are_safe_anywhere_and_keep_the_frog_on_screen() {
    let mut g = Game::new(1);
    assert!(!g.input(Hop::Down, 0.0) && g.state == State::Ready, "no hopping back off the first bank");
    for i in 0..9 {
        g.input(Hop::Left, i as f64);
        run(&mut g, i as f64, i as f64 + 0.5);
    }
    assert!(g.state == State::Playing && g.at.x.abs() <= EDGE - 0.4 + 1e-9);
}
#[test]
fn a_press_during_a_hop_is_used_on_landing() {
    let mut g = Game::new(1);
    g.input(Hop::Left, 0.0);
    g.input(Hop::Left, 0.1);
    run(&mut g, 0.0, 1.0);
    assert_eq!(g.at.x, -2.0);
}
#[test]
fn the_pose_follows_the_hop() {
    let mut g = Game::new(1);
    g.input(Hop::Right, 0.0);
    let mid = g.pose(HOP_TIME / 2.0);
    assert!(mid.y > 0.5 && mid.x > 0.4 && mid.x < 0.6);
    run(&mut g, 0.0, HOP_TIME + 0.1);
    let rest = g.pose(1.0);
    assert_eq!((rest.x, rest.y, rest.z, rest.yaw), (1.0, 0.0, 0.0, PI / 2.0));
}
#[test]
fn a_skilled_player_can_always_go_on() {
    for i in (1..120).filter(|i| !is_bank(*i)) {
        let (r, next) = (Row::new(i, 11), Row::new(i + 1, 11));
        assert!(next.bank || next.dir != r.dir, "neighbours drift opposite ways");
        for x in [-3.0, 0.0, 3.0] {
            let wait = (0..).map(|k| k as f64 * FRAME).find(|t| r.pad_at(x, *t, 0.6).is_some()).unwrap();
            assert!(wait < 9.0, "row {i} at {x}: waited {wait:.1} s");
        }
    }
}
#[test]
fn the_autopilot_gets_well_out_into_the_pond() {
    for seed in 1..=5 {
        let mut g = Game::new(seed);
        for t in (0..90 * 12).map(|k| k as f64 * FRAME) {
            if let Some(hop) = autopilot(&mut g, t) {
                g.input(hop, t);
            }
            g.step(t);
        }
        assert!(g.score >= 40, "seed {seed}: {}", g.score);
    }
}

#[path = "../examples/pad_hop/day.rs"]
#[allow(dead_code)]
mod day;

#[test]
fn a_day_passes_without_a_jump() {
    // Steps of one frame in a day of two minutes, over the midnight of the counter as well.
    let step = 1.0 / (120.0 * 12.0);
    let near = |a: [f64; 3], b: [f64; 3], most: f64| a.iter().zip(b).all(|(a, b)| (a - b).abs() < most);
    let lit = |c: [f64; 3]| c.iter().cloned().fold(0.0, f64::max);
    for n in 0..2 * 1440 {
        let (a, b) = (day::at(n as f64 * step), day::at((n + 1) as f64 * step));
        assert!(near(a.lamp, b.lamp, 0.08) && near(a.above, b.above, 0.08) && near(a.behind, b.behind, 0.08), "the light jumps at {n}");
        assert!(near(a.fog, b.fog, 0.03) && near(a.water, b.water, 0.03), "the haze or the water jumps at {n}");
        let moved = a.stands.distance(b.stands);
        assert!(moved < 0.12 || lit(a.lamp) < 0.05, "the shadows jump by {moved} at {n}");
    }
}

#[test]
fn it_is_never_too_dark_to_hop() {
    for n in 0..1000 {
        let h = day::at(n as f64 / 1000.0);
        let light: f64 = (0..3).map(|k| h.lamp[k] * 0.5 + h.above[k] + h.behind[k] * 0.3).sum();
        assert!(light > 1.2, "{light} at {n}");
    }
}
