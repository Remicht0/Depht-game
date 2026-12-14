//! # depht3d — modélisation 3D en code
//!
//! - [`sdf`] : formes douces assemblées (organique : personnages, créatures, rochers…)
//! - [`mesh`] : primitives polygonales (low poly, objets durs, architecture…), avec UV
//! - [`texture`] / [`material`] : textures procédurales raccordables, relief, PBR
//! - [`model`] / [`anim`] : pièces articulées, squelettes, animations
//!
//! [`Model::save`] écrit dans `out/` : le `.glb` pour le jeu, une planche PNG 4 vues,
//! une vue fil de fer, et pour chaque animation une planche + un GIF.

pub mod anim;
pub mod color;
pub mod gltf;
pub mod material;
pub mod mesh;
pub mod model;
pub mod noise;
pub mod render;
pub mod sdf;
pub mod texture;

pub use model::Model;

pub mod prelude {
    pub use crate::anim::Clip;
    pub use crate::color::{hex, rgb};
    pub use crate::material::Material;
    pub use crate::mesh::{planar_uv, triangulate, Mesh};
    pub use crate::model::Model;
    pub use crate::noise::{fbm, hash3, value_noise};
    pub use crate::render::{render, render_mesh, sheet, Framing, View};
    pub use crate::sdf::*;
    pub use crate::texture::{
        bricks, checker, cobblestone, grass, metal_plate, mottled, planks, rock, shingles, smoothstep, tile_fbm,
        tile_noise, tile_voronoi, Texture, TextureSet,
    };
    pub use glam::{vec2, vec3, Quat, Vec2, Vec3};
    pub use std::f32::consts::{PI, TAU};
}
