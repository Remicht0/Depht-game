//! Couleurs : on écrit les couleurs en sRGB (comme dans n'importe quel logiciel de dessin).

use glam::Vec3;

/// Couleur depuis un code hexadécimal, ex. `hex(0xd8342c)`.
pub fn hex(code: u32) -> Vec3 {
    rgb((code >> 16) as u8, (code >> 8) as u8, code as u8)
}

/// Couleur depuis des valeurs 0..255.
pub fn rgb(r: u8, g: u8, b: u8) -> Vec3 {
    Vec3::new(r as f32, g as f32, b as f32) / 255.0
}

pub fn srgb_to_linear(c: Vec3) -> Vec3 {
    let f = |x: f32| if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) };
    Vec3::new(f(c.x), f(c.y), f(c.z))
}

pub fn linear_to_srgb(c: Vec3) -> Vec3 {
    let f = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        if x <= 0.003_130_8 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 }
    };
    Vec3::new(f(c.x), f(c.y), f(c.z))
}
