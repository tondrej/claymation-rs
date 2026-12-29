use claymation::prelude::*;
use std::collections::HashMap;

/// How many triangles meet at each edge: (edges with only one, edges with any number but two).
pub fn edges(g: &Geometry) -> (usize, usize) {
    let mut count: HashMap<(u32, u32), u32> = HashMap::new();
    for t in g.idx.chunks(3) {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            *count.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    (count.values().filter(|n| **n == 1).count(), count.values().filter(|n| **n != 2).count())
}
pub fn heights(g: &Geometry) -> (f32, f32) {
    let (lo, hi) = g.extent();
    (lo.y, hi.y)
}
