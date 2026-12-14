//! # depht3d — modélisation 3D en code
//!
//! Deux façons de construire un modèle, combinables :
//! - [`sdf`] : formes douces assemblées (organique : personnages, créatures, rochers…)
//! - [`mesh`] : primitives polygonales (low poly, objets durs, architecture…)
//!
//! Puis [`Model::save`] écrit dans `out/` : le `.glb` pour le jeu, une planche PNG
//! 4 vues et une vue fil de fer pour vérifier le résultat.

pub mod color;
pub mod gltf;
pub mod mesh;
pub mod noise;
pub mod render;
pub mod sdf;

use mesh::Mesh;
use std::path::PathBuf;

pub mod prelude {
    pub use crate::color::{hex, rgb};
    pub use crate::mesh::{triangulate, Mesh};
    pub use crate::noise::{fbm, hash3, value_noise};
    pub use crate::render::{render, sheet, View};
    pub use crate::sdf::*;
    pub use crate::Model;
    pub use glam::{vec2, vec3, Quat, Vec2, Vec3};
}

/// Un modèle = une ou plusieurs parties nommées (chaque partie devient un nœud du .glb).
pub struct Model {
    pub name: String,
    pub parts: Vec<(String, Mesh)>,
}

impl Model {
    pub fn new(name: &str) -> Self {
        Model { name: name.to_string(), parts: Vec::new() }
    }

    pub fn part(mut self, name: &str, mesh: Mesh) -> Self {
        self.parts.push((name.to_string(), mesh));
        self
    }

    /// Toutes les parties fusionnées en un seul maillage.
    pub fn combined(&self) -> Mesh {
        let mut m = Mesh::new();
        for (_, p) in &self.parts {
            m.merge(p);
        }
        m
    }

    /// Écrit `out/<nom>.glb`, `out/<nom>.png` (planche 4 vues) et `out/<nom>_fil.png`
    /// (fil de fer), puis affiche un rapport.
    pub fn save(&self) -> PathBuf {
        let dir = PathBuf::from(std::env::var("DEPHT_OUT").unwrap_or_else(|_| "out".into()));
        std::fs::create_dir_all(&dir).expect("création du dossier de sortie");
        let all = self.combined();
        let glb = dir.join(format!("{}.glb", self.name));
        let png = dir.join(format!("{}.png", self.name));
        let wire = dir.join(format!("{}_fil.png", self.name));
        gltf::write_glb(&glb, &self.parts).expect("écriture glb");
        render::sheet(&all, 512).save(&png).expect("écriture png");
        render::render(&all, &render::View::THREE_QUARTER, 768, true).save(&wire).expect("écriture png");

        let (mn, mx) = all.bounds();
        let s = mx - mn;
        let bad = all.positions.iter().chain(&all.normals).filter(|v| !v.is_finite()).count();
        println!("== {} ==", self.name);
        for (n, p) in &self.parts {
            println!("  partie {:<14} {:>7} triangles {:>7} sommets", n, p.triangle_count(), p.vertex_count());
        }
        println!("  total : {} triangles, {} sommets", all.triangle_count(), all.vertex_count());
        println!("  taille : {:.2} (larg. X) x {:.2} (haut. Y) x {:.2} (prof. Z) m", s.x, s.y, s.z);
        println!("  base à y = {:.2}, centre X/Z = ({:.2}, {:.2})", mn.y, (mn.x + mx.x) / 2.0, (mn.z + mx.z) / 2.0);
        if bad > 0 {
            println!("  ATTENTION : {bad} valeurs non finies (NaN) dans le maillage");
        }
        println!("  fichiers : {} | {} | {}", glb.display(), png.display(), wire.display());
        glb
    }
}
