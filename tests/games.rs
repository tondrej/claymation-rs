//! Games, played without a window.
use claymation::prelude::*;
use claymation::stage::Stage;

const DT: f64 = 1.0 / 60.0;

/// A ball that runs with the arrows and counts how often it was told to go.
fn build(s: &mut Scene) -> Live {
    let ball = s.piece(ROOT, sd::sphere(0.0, 0.3, 0.0, 0.3), [-0.4, 0.0, -0.4, 0.4, 0.7, 0.4], 0xd8434e, seed(1));
    s[ball].name = "ball".into();
    Live::default()
        .resize(|s, a| {
            s.camera.frame(a, Frame { target: [0.0, 0.5, 0.0], dir: [0.0, 0.3, 1.0], width: 4.0, height: 2.0, ..Frame::default() });
        })
        .play(move |s, dt| {
            let step = s.input.arrows().x * 2.0 * dt;
            s[ball].pos.x += step;
            if s.input.go() {
                s[ball].pos.y += 1.0;
            }
        })
}
fn stage() -> (Stage, Id) {
    let film = Film { name: "game", about: "", meta: Meta::default, build };
    let s = Stage::new(&film, Meta::default(), 1.5).unwrap();
    let ball = (0..s.scene.nodes.len()).map(Id).find(|i| s.scene[*i].name == "ball").unwrap();
    (s, ball)
}

#[test]
fn a_held_key_moves_by_time_and_not_by_picture() {
    for pictures in [30, 60, 144] {
        let (mut s, ball) = stage();
        assert!(s.is_game() && !s.meta.looped);
        s.scene.input.key(KeyCode::ArrowRight, true);
        (0..pictures).for_each(|_| assert!(s.step(1.0 / pictures as f64), "a game draws every picture"));
        s.scene.input.key(KeyCode::ArrowRight, false);
        s.step(DT);
        assert!((s.scene[ball].pos.x - 2.0).abs() < 1e-9, "{} at {pictures}", s.scene[ball].pos.x);
    }
}
#[test]
fn a_press_counts_once_however_short_or_long() {
    let (mut s, ball) = stage();
    let input = |s: &mut Stage, down| s.scene.input.key(KeyCode::Space, down);
    // Down and up again between two pictures.
    input(&mut s, true);
    input(&mut s, false);
    s.step(DT);
    assert_eq!(s.scene[ball].pos.y, 1.0);
    // Held, with the repeats a keyboard sends.
    for _ in 0..20 {
        input(&mut s, true);
        s.step(DT);
    }
    assert_eq!(s.scene[ball].pos.y, 2.0);
    s.scene.input.finger(7, Some(DVec2::ZERO));
    s.step(DT);
    s.step(DT);
    assert_eq!(s.scene[ball].pos.y, 3.0, "a tap goes too");
}
#[test]
fn losing_the_window_lets_go_of_everything() {
    let mut i = Input::default();
    i.key(KeyCode::KeyA, true);
    i.finger(1, Some(DVec2::ONE));
    assert!(i.arrows().x == -1.0 && i.down);
    i.let_go();
    assert!(i.arrows() == DVec2::ZERO && !i.down && i.fingers.is_empty() && i.released(KeyCode::KeyA));
}
#[test]
fn fingers_come_and_go() {
    let mut i = Input::default();
    i.finger(1, Some(dvec2(-0.5, 0.0)));
    i.finger(2, Some(dvec2(0.5, 0.0)));
    assert_eq!((i.fingers.len(), i.pointer.x), (2, -0.5));
    i.finger(1, None);
    assert!(i.down && i.pointer.x == 0.5, "the other one leads now");
    i.finger(2, None);
    assert!(!i.down);
}
#[test]
fn the_pointer_finds_things_and_places() {
    let (mut s, ball) = stage();
    // Where a point of the world is on the screen, and back.
    let at = dvec3(0.8, 0.0, 0.4);
    let cam = &s.scene.camera;
    let on = (cam.projection() * cam.view()).project_point3(at);
    s.scene.input.point(dvec2(on.x, on.y));
    assert!(s.scene.pointer_on(0.0).unwrap().distance(at) < 1e-9);
    assert!(s.scene.pointer_at(0.4).unwrap().distance(at) < 1e-9);
    assert_eq!(s.scene.pick(&[ball]), None);
    let on = (cam_matrix(&s.scene)).project_point3(dvec3(0.0, 0.3, 0.0));
    s.scene.input.point(dvec2(on.x, on.y));
    assert_eq!(s.scene.pick(&[ball]), Some(ball));
    s.scene[ball].visible = false;
    assert_eq!(s.scene.pick(&[ball]), None, "hidden things cannot be picked");
}
fn cam_matrix(s: &Scene) -> DMat4 {
    s.camera.projection() * s.camera.view()
}
#[test]
fn digits_show_a_number_centred_and_stop_at_nines() {
    let mut s = Scene::empty();
    let d = s.digits(ROOT, 3, 0xffffff, &Text::default());
    let shown = |s: &Scene| s[d.group].children.iter().filter(|c| s[**c].visible && s[**c].mesh.is_some()).count();
    assert_eq!(shown(&s), 1, "a nought to begin with");
    d.show(&mut s, 42);
    assert_eq!(shown(&s), 2);
    let xs: f64 = s[d.group].children.iter().filter(|c| s[**c].visible).map(|c| s[*c].pos.x).sum();
    assert!(xs.abs() < 1e-9);
    d.show(&mut s, 5000);
    assert_eq!(shown(&s), 3);
}
#[test]
fn removed_things_make_room_for_new_ones() {
    let mut s = Scene::empty();
    let keep = s.group(ROOT);
    let row = s.group(ROOT);
    let on_it = s.group(row);
    s.copy(on_it, on_it);
    let n = s.nodes.len();
    s.remove(row);
    s.remove(row); // gone already: nothing happens
    assert_eq!(s[ROOT].children, [keep]);
    let new: Vec<Id> = (0..3).map(|_| s.group(keep)).collect();
    assert_eq!((s.nodes.len(), s.walk(ROOT).len()), (n, n), "their places are used again");
    assert!(new.iter().all(|id| s[*id].children.is_empty() && s[*id].parent == Some(keep)));
    s.remove(ROOT);
    assert_eq!(s.walk(ROOT).len(), n, "the top of the tree stays");
}
#[test]
fn sounds_are_as_long_and_as_loud_as_asked() {
    let peak = |s: &Sound| s.samples().iter().fold(0.0f32, |a, v| a.max(v.abs()));
    let tone = Sound::tone(400.0, 200.0, 0.1, 0.2);
    assert!((tone.seconds() - 0.1).abs() < 1e-3 && peak(&tone) > 0.15 && peak(&tone) <= 0.2);
    let end = &tone.samples()[tone.samples().len() - 50..];
    assert!(end.iter().all(|v| v.abs() < 0.002), "it dies away, or it would click");
    for s in [Sound::hiss(1400.0, 350.0, 0.3, 0.2), Sound::rumble(600.0, 200.0, 0.1, 0.2)] {
        assert!(peak(&s) > 0.01 && peak(&s) <= 0.25, "{}", peak(&s));
    }
    let two = tone.clone().and(0.5, tone);
    assert!((two.seconds() - 0.6).abs() < 1e-3 && two.samples()[12_000] == 0.0);
}
#[test]
fn looking_away_is_told_once() {
    let (mut s, _) = stage();
    assert!(!s.scene.input.live, "nobody plays while it is filmed");
    s.scene.input.let_go();
    assert!(s.scene.input.away);
    s.step(DT);
    assert!(!s.scene.input.away);
}

#[test]
fn a_game_can_say_that_nothing_moved() {
    fn build(_: &mut Scene) -> Live {
        let mut clock = Clock::new(12.0);
        Live::default().play(move |s, dt| s.unchanged = !clock.tick(dt))
    }
    let film = Film { name: "calm", about: "", meta: Meta::default, build };
    let mut s = Stage::new(&film, Meta::default(), 1.5).unwrap();
    let drawn = (0..120).filter(|_| s.step(DT)).count();
    assert!((23..=25).contains(&drawn), "{drawn} pictures in two seconds of twelve");
}
