//! The time of day: what lights the pond, and the colours of the haze and the water.
//!
//! There is one lamp that throws shadows. It is the sun by day and the moon by night, and changes from one to the other
//! while it is out, or the shadows would jump.

use claymation::prelude::*;

/// Everything that changes with the hour. Colours are linear, and lights as strong as they shine.
#[derive(Clone, Copy, Debug)]
pub struct Hour {
    /// The sun or the moon, where it stands (seen from the pond), the light of the sky from above and from below, and the
    /// light from behind.
    pub lamp: Rgb,
    pub stands: DVec3,
    pub above: Rgb,
    pub below: Rgb,
    pub behind: Rgb,
    pub fog: Rgb,
    /// What colour of clay the water is. Light alone would leave it grey at sunset.
    pub water: Rgb,
}

/// When, 0 to 1; lamp colour, strength and place; light from above, its strength, and from below; from behind and its
/// strength; fog; water.
struct Key(f64, (u32, f64), [f64; 3], (u32, f64), u32, (u32, f64), u32, u32);
#[rustfmt::skip]
const KEYS: [Key; 11] = [
    Key(0.00, (0xffe2bc, 2.8), [-4.0, 2.6, 2.4], (0xe9f0ff, 1.10), 0xd8b894, (0xfff0d4, 0.9), 0xbfe3d6, 0x5fb3c9), // morning
    Key(0.16, (0xfff4e0, 3.0), [-1.2, 4.6, 2.2], (0xeaf4ff, 1.20), 0xd8c4a0, (0xffffff, 0.8), 0xc4e6ea, 0x5fb3c9), // noon
    Key(0.32, (0xffe0a8, 2.9), [2.8, 3.2, 2.2], (0xe6ecff, 1.10), 0xd8b484, (0xffe6c0, 1.0), 0xd2e2c8, 0x6cb4c0), // afternoon
    Key(0.44, (0xff9c58, 2.8), [4.4, 1.7, 1.8], (0xc8b4e4, 1.00), 0xcc8c60, (0xff9a70, 1.3), 0xf0ac84, 0xaaa2bc), // sunset
    Key(0.52, (0xc87898, 0.0), [4.6, 1.3, 1.8], (0xb0a8e0, 1.75), 0x8c7088, (0xe0a0c0, 1.3), 0x8a78a8, 0x8a92b8), // dusk
    Key(0.60, (0xb4ccff, 1.7), [-3.8, 2.8, 2.0], (0x5870b4, 0.75), 0x343c5c, (0x9fb8ff, 1.0), 0x344878, 0x3a6490), // night
    Key(0.74, (0xb4ccff, 2.0), [0.0, 4.4, 2.0], (0x5870b4, 0.75), 0x343c5c, (0x9fb8ff, 1.0), 0x304474, 0x34608c), // midnight
    Key(0.86, (0xb4ccff, 1.7), [3.8, 2.8, 2.0], (0x5870b4, 0.75), 0x343c5c, (0x9fb8ff, 1.0), 0x344878, 0x3a6490), // small hours
    Key(0.91, (0xa8a0d0, 0.0), [4.4, 1.6, 2.0], (0xa0a8e0, 1.75), 0x807890, (0xc8b0e0, 1.3), 0x7c80ac, 0x7c98b8), // first light
    Key(0.955, (0xffb49c, 1.7), [-4.4, 1.7, 2.2], (0xc4c0ec, 1.05), 0xb08c88, (0xffc4b0, 1.0), 0xdcc4cc, 0xa2b0c2), // dawn
    Key(1.00, (0xffe2bc, 2.8), [-4.0, 2.6, 2.4], (0xe9f0ff, 1.10), 0xd8b894, (0xfff0d4, 0.9), 0xbfe3d6, 0x5fb3c9), // morning again
];

/// The hour at a time counted in days. 0 is the morning, 0.44 sunset, 0.74 midnight, 1 the next morning.
pub fn at(days: f64) -> Hour {
    let t = days.rem_euclid(1.0);
    let k = KEYS.iter().rposition(|k| k.0 <= t).unwrap_or(0).min(KEYS.len() - 2);
    let (a, b) = (&KEYS[k], &KEYS[k + 1]);
    let p = smoothstep((t - a.0) / (b.0 - a.0), 0.0, 1.0);
    let mix = |x: u32, y: u32| lerp(hex(x), hex(y), p);
    let lit = |(x, i): (u32, f64), (y, j): (u32, f64)| lerp(hex(x).map(|v| v * i), hex(y).map(|v| v * j), p);
    // The lamp crosses back to where the next one rises in the moment that it is out.
    let from = if a.1.1 == 0.0 { DVec3::from(b.2) * dvec3(1.1, 0.7, 1.0) } else { a.2.into() };
    Hour {
        lamp: lit(a.1, b.1),
        stands: from.lerp(b.2.into(), p),
        above: lit(a.3, b.3),
        below: lerp(hex(a.4).map(|v| v * a.3.1), hex(b.4).map(|v| v * b.3.1), p),
        behind: lit(a.5, b.5),
        fog: mix(a.6, b.6),
        water: mix(a.7, b.7),
    }
}

impl Hour {
    pub fn light(&self, s: &mut Scene) {
        let l = &mut s.lights;
        l.key = self.lamp;
        l.key_pos = self.stands * 7.0 / 4.0;
        (l.sky, l.ground, l.rim) = (self.above, self.below, self.behind);
    }
}
