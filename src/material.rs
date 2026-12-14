//! Matériaux PBR (comme dans les moteurs de jeu) : couleur, texture, relief,
//! rugosité, métal, émission de lumière.

use crate::texture::{Texture, TextureSet};
use glam::Vec3;
use std::sync::Arc;

#[derive(Clone)]
pub struct Material {
    /// Nom unique : deux matériaux de même nom sont considérés identiques à l'export.
    pub name: String,
    /// Couleur multipliée avec la texture et les couleurs de sommets (sRGB).
    pub color: Vec3,
    pub texture: Option<Arc<Texture>>,
    pub normal_map: Option<Arc<Texture>>,
    pub normal_strength: f32,
    /// 0 = miroir, 1 = mat.
    pub roughness: f32,
    /// 0 = non métallique (bois, pierre, peau), 1 = métal.
    pub metallic: f32,
    /// Lumière émise (sRGB), ex. lave, cristal, écran. Noir = rien.
    pub emissive: Vec3,
    /// Visible des deux côtés (feuilles, tissus, plans fins).
    pub double_sided: bool,
}

impl Default for Material {
    fn default() -> Self {
        Material {
            name: "couleurs_sommets".into(),
            color: Vec3::ONE,
            texture: None,
            normal_map: None,
            normal_strength: 1.0,
            roughness: 0.85,
            metallic: 0.0,
            emissive: Vec3::ZERO,
            double_sided: false,
        }
    }
}

impl Material {
    pub fn new(name: &str) -> Material {
        Material { name: name.to_string(), ..Default::default() }
    }

    pub fn color(mut self, c: Vec3) -> Self {
        self.color = c;
        self
    }

    /// Applique une texture et son relief (sortie d'un préréglage comme `bricks(...)`).
    pub fn textures(mut self, set: &TextureSet) -> Self {
        self.texture = Some(set.color.clone());
        self.normal_map = set.normal.clone();
        self
    }

    pub fn texture(mut self, t: Texture) -> Self {
        self.texture = Some(Arc::new(t));
        self
    }

    pub fn normal_strength(mut self, s: f32) -> Self {
        self.normal_strength = s;
        self
    }

    pub fn roughness(mut self, r: f32) -> Self {
        self.roughness = r.clamp(0.02, 1.0);
        self
    }

    pub fn metallic(mut self, m: f32) -> Self {
        self.metallic = m.clamp(0.0, 1.0);
        self
    }

    pub fn emissive(mut self, c: Vec3) -> Self {
        self.emissive = c;
        self
    }

    pub fn double_sided(mut self, b: bool) -> Self {
        self.double_sided = b;
        self
    }
}
