//! Letters and logos: the font covers what it says, letters stand closed on the floor, SVG paths come out upright.
mod common;
use claymation::prelude::*;
use claymation::text::{GLYPHS, svg_polygons};
use common::{edges, heights};

const STYLES: [Style; 3] = [Style::Coil, Style::Slab, Style::Puffy];

#[test]
fn every_character_the_font_lists_has_a_letter_in_every_style() {
    for style in STYLES {
        let s = text_shape(GLYPHS, &Text { style, wobble: 0.0, ..Text::default() }).unwrap();
        assert_eq!(s.letters.len(), GLYPHS.chars().count());
        for l in &s.letters {
            assert!(l.f.eval(0.0, 0.5, 0.0).is_finite() && l.bounds[4] > l.bounds[1] && l.bounds[3] > l.bounds[0], "{style:?} {}", l.ch);
        }
    }
    let flat = Text { wobble: 0.0, ..Text::default() };
    assert_eq!(text_shape("a", &flat).unwrap().letters[0].bounds, text_shape("A", &flat).unwrap().letters[0].bounds);
}
#[test]
fn a_character_the_font_lacks_is_a_clear_error() {
    let e = text_shape("สวัสดี", &Text::default()).err().unwrap();
    assert!(e.contains("no clay letter") && e.contains("logo()"), "{e}");
    assert!(!can_spell("สวัสดี") && can_spell("Hello, £5!"));
}
#[test]
fn letters_have_no_holes_and_stand_on_the_floor() {
    for style in STYLES {
        for l in text_shape("AB8$€£¥", &Text { style, size: 0.6, ..Text::default() }).unwrap().letters {
            let g = sculpt(&l.f, l.bounds, Sculpt { detail: 80.0, ao: 0.0, ..Sculpt::default() });
            let (lo, hi) = heights(&g);
            assert!(g.idx.len() > 300 && edges(&g).0 == 0, "{style:?} {} is closed", l.ch);
            assert!(lo.abs() < 0.01 && hi > 0.55 && hi < 0.8, "{style:?} {} runs from {lo} to {hi}", l.ch);
        }
    }
}
#[test]
fn words_are_centred_and_take_their_colours_in_turn() {
    let mut s = Scene::empty();
    let w = s.text(ROOT, "HI", &[0xff0000, 0x00ff00], &Text { size: 0.5, ..Text::default() });
    let [h, i] = w.letters[..] else { panic!("two letters") };
    assert!(s[h].pos.x < 0.0 && s[i].pos.x > 0.0);
    assert_ne!(s[h].mesh.as_ref().unwrap().mat.color, s[i].mesh.as_ref().unwrap().mat.color);
}
#[test]
fn letters_run_left_to_right_with_spaces_and_lines() {
    let s = text_shape("AB C\nD", &Text { wobble: 0.0, ..Text::default() }).unwrap();
    let [a, b, c, d] = &s.letters[..] else { panic!("four letters") };
    assert!(a.x < b.x && b.x < c.x && c.x - b.x > b.x - a.x);
    assert!(d.y < 0.0 && a.y == 0.0);
}
#[test]
fn svg_paths_parse() {
    let square = svg_polygons("M0 0 H10 V10 H0 Z").unwrap();
    assert_eq!(square.len(), 1);
    assert_eq!(square[0][..4], [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]]);
    assert_eq!(svg_polygons("m0 0 l10 0 l0 10 l-10 0 z").unwrap()[0][..4], square[0][..4]);
    // Arcs with the flags run together, as icon tools write them.
    for p in &svg_polygons("M0 5a5 5 0 1010 0a5 5 0 10-10 0z").unwrap()[0] {
        assert!(((p[0] - 5.0).hypot(p[1] - 5.0) - 5.0).abs() < 1e-6);
    }
    let curve = &svg_polygons("M0 0 C0 10 10 10 10 0 S20 -10 20 0 Q25 5 30 0 T40 0 Z").unwrap()[0];
    assert!(curve.len() > 16 && *curve.last().unwrap() == [40.0, 0.0]);
    assert!(svg_polygons("M0 0 L1 1 Z 5").unwrap_err().contains("a number after Z"));
    assert!(svg_polygons("0 0 L1 1").unwrap_err().contains("must start with M"));
}
const RING: &str = "M0 0 H40 V40 H0 Z M10 10 H30 V30 H10 Z";
#[test]
fn a_logo_stands_the_right_way_up_with_its_holes() {
    let s = logo_shape(RING, &Logo { size: 1.0, depth: 0.2, ..Logo::default() }).unwrap();
    assert!((s.width - 1.0).abs() < 1e-9 && s.bounds[1] == 0.0);
    assert!(s.f.eval(0.0, 0.5, 0.0) > 0.0 && s.f.eval(-0.4, 0.5, 0.0) < 0.0 && s.f.eval(-0.4, 0.5, 0.3) > 0.0);
    let flag = logo_shape("M0 0 H10 V2 H2 V10 H0 Z", &Logo { size: 1.0, ..Logo::default() }).unwrap();
    assert!(flag.f.eval(0.3, 0.9, 0.0) < 0.0 && flag.f.eval(0.3, 0.2, 0.0) > 0.0);
    let m = logo(RING, 0x5aa9e6, &Logo { size: 0.6, depth: 0.15, ..Logo::default() }).unwrap();
    assert!(edges(&m.geo).0 == 0 && heights(&m.geo).0.abs() < 0.01);
}
#[test]
fn nonzero_fill_keeps_an_inner_path_solid() {
    let middle = |nonzero| logo_shape(RING, &Logo { nonzero, ..Logo::default() }).unwrap().f.eval(0.0, 0.5, 0.0);
    assert!(middle(true) < 0.0 && middle(false) > 0.0);
}
