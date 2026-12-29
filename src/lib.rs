//! Stop-motion clay: shapes are sculpted from soft distance functions, dressed in a plasticine material that keeps
//! finger marks and boils from frame to frame, set on a tabletop under a lamp, and shot through a macro lens.

pub mod cli;
pub mod critter;
pub mod export;
pub mod geometry;
pub mod gpu;
pub mod kit;
pub mod player;
pub mod scene;
pub mod scenes;
pub mod sdf;
pub mod stage;
pub mod text;

/// Everything a scene needs.
pub mod prelude {
    pub use crate::cli;
    pub use crate::critter::{Animal, Critter, Ears, Eyes, Pose, Tail};
    pub use crate::geometry::{Geometry, Sculpt, sculpt};
    pub use crate::gpu::Lens;
    pub use crate::kit::*;
    pub use crate::scene::*;
    pub use crate::sdf::{Bounds, Hand, Sdf, handmade, hash3, noise3, op, sd};
    pub use crate::stage::{Film, Live, Meta};
    pub use crate::text::{Align, Logo, Style, Text, can_spell, logo, logo_shape, text_shape};
    pub use glam::{DMat4, DQuat, DVec3, dvec3};
    pub use std::f64::consts::{PI, TAU};
    pub use std::sync::Arc;
}
