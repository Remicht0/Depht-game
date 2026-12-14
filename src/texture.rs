//! Textures : images (procédurales ou chargées depuis un PNG) appliquées via les UV.
//!
//! Convention : les UV sont « à l'échelle du monde », 1 unité UV = 1 mètre. Une texture
//! procédurale couvre donc 1 m × 1 m et se répète sans couture (toutes les textures
//! fournies ici sont raccordables). `Mesh::uv_scale(s)` change la densité.

use crate::color::{linear_to_srgb, srgb_to_linear};
use crate::noise::hash3;
use glam::{Vec2, Vec3};
use std::sync::Arc;

#[derive(Clone)]
struct Level {
    w: u32,
    h: u32,
    data: Vec<Vec3>,
}

/// Une image avec ses niveaux de mipmap. Les textures de couleur sont stockées en
/// linéaire (converties depuis le sRGB) ; les textures de données (normal maps) telles quelles.
#[derive(Clone)]
pub struct Texture {
    pub name: String,
    pub is_color: bool,
    levels: Vec<Level>,
}

fn par_fill<T: Send + Clone + Default>(w: u32, h: u32, f: &(impl Fn(u32, u32) -> T + Sync)) -> Vec<T> {
    let mut data = vec![T::default(); (w * h) as usize];
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let rows = (h as usize).div_ceil(threads).max(1);
    std::thread::scope(|s| {
        for (ci, chunk) in data.chunks_mut(rows * w as usize).enumerate() {
            s.spawn(move || {
                for (k, px) in chunk.iter_mut().enumerate() {
                    let g = ci * rows * w as usize + k;
                    *px = f(g as u32 % w, g as u32 / w);
                }
            });
        }
    });
    data
}

impl Texture {
    fn from_levels0(name: &str, is_color: bool, w: u32, h: u32, data: Vec<Vec3>) -> Texture {
        let mut levels = vec![Level { w, h, data }];
        while levels.last().map(|l| l.w > 1 || l.h > 1).unwrap_or(false) {
            let p = levels.last().unwrap();
            let (nw, nh) = ((p.w / 2).max(1), (p.h / 2).max(1));
            let mut d = Vec::with_capacity((nw * nh) as usize);
            for y in 0..nh {
                for x in 0..nw {
                    let mut acc = Vec3::ZERO;
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let sx = (x * 2 + dx).min(p.w - 1);
                        let sy = (y * 2 + dy).min(p.h - 1);
                        acc += p.data[(sy * p.w + sx) as usize];
                    }
                    d.push(acc * 0.25);
                }
            }
            levels.push(Level { w: nw, h: nh, data: d });
        }
        Texture { name: name.to_string(), is_color, levels }
    }

    /// Texture de couleur calculée pixel par pixel : `f(u, v)` renvoie une couleur sRGB, u et v dans [0, 1).
    pub fn color_fn(name: &str, w: u32, h: u32, f: impl Fn(f32, f32) -> Vec3 + Sync) -> Texture {
        let data = par_fill(w, h, &|x, y| {
            srgb_to_linear(f((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32).clamp(Vec3::ZERO, Vec3::ONE))
        });
        Self::from_levels0(name, true, w, h, data)
    }

    /// Texture de données (pas de conversion sRGB), ex. normal map.
    pub fn data_fn(name: &str, w: u32, h: u32, f: impl Fn(f32, f32) -> Vec3 + Sync) -> Texture {
        let data = par_fill(w, h, &|x, y| f((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32));
        Self::from_levels0(name, false, w, h, data)
    }

    /// Charge une image PNG/JPEG (couleur) : pour utiliser tes propres textures.
    pub fn load(path: &str) -> image::ImageResult<Texture> {
        let img = image::open(path)?.to_rgb8();
        let (w, h) = img.dimensions();
        let data = img.pixels().map(|p| srgb_to_linear(Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32) / 255.0)).collect();
        let name = std::path::Path::new(path).file_stem().and_then(|s| s.to_str()).unwrap_or("image");
        Ok(Self::from_levels0(name, true, w, h, data))
    }

    pub fn width(&self) -> u32 {
        self.levels[0].w
    }

    pub fn height(&self) -> u32 {
        self.levels[0].h
    }

    fn bilinear(l: &Level, uv: Vec2) -> Vec3 {
        let x = uv.x * l.w as f32 - 0.5;
        let y = uv.y * l.h as f32 - 0.5;
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let wrap = |v: i64, m: u32| v.rem_euclid(m as i64) as u32;
        let px = |dx: i64, dy: i64| {
            let xx = wrap(x0 as i64 + dx, l.w);
            let yy = wrap(y0 as i64 + dy, l.h);
            l.data[(yy * l.w + xx) as usize]
        };
        let a = px(0, 0).lerp(px(1, 0), fx);
        let b = px(0, 1).lerp(px(1, 1), fx);
        a.lerp(b, fy)
    }

    /// Échantillonne (filtrage trilinéaire, répétition). Couleur renvoyée en linéaire.
    pub fn sample(&self, uv: Vec2, lod: f32) -> Vec3 {
        let max = (self.levels.len() - 1) as f32;
        let lod = lod.clamp(0.0, max);
        let l0 = lod.floor() as usize;
        let l1 = (l0 + 1).min(self.levels.len() - 1);
        let f = lod - l0 as f32;
        let a = Self::bilinear(&self.levels[l0], uv);
        if f < 1e-3 || l0 == l1 {
            a
        } else {
            a.lerp(Self::bilinear(&self.levels[l1], uv), f)
        }
    }

    /// Image du niveau 0 (sRGB 8 bits pour la couleur).
    pub fn to_image(&self) -> image::RgbImage {
        let l = &self.levels[0];
        let mut img = image::RgbImage::new(l.w, l.h);
        for (i, px) in img.pixels_mut().enumerate() {
            let c = if self.is_color { linear_to_srgb(l.data[i]) } else { l.data[i].clamp(Vec3::ZERO, Vec3::ONE) };
            let c = c * 255.0 + Vec3::splat(0.5);
            *px = image::Rgb([c.x as u8, c.y as u8, c.z as u8]);
        }
        img
    }

    pub fn to_png_bytes(&self) -> Vec<u8> {
        let mut out = std::io::Cursor::new(Vec::new());
        self.to_image().write_to(&mut out, image::ImageFormat::Png).expect("encodage png");
        out.into_inner()
    }
}

/// Couleur + normal map (relief) qui vont ensemble.
#[derive(Clone)]
pub struct TextureSet {
    pub color: Arc<Texture>,
    pub normal: Option<Arc<Texture>>,
}

impl TextureSet {
    /// Fabrique une couleur et un relief en une passe : `f(u, v)` renvoie (couleur sRGB, hauteur 0..1).
    /// La normal map est déduite de la hauteur ; `bump` règle la force du relief (≈ 1 à 10).
    pub fn from_fn(name: &str, size: u32, bump: f32, f: impl Fn(f32, f32) -> (Vec3, f32) + Sync) -> TextureSet {
        let n = size;
        let both: Vec<(Vec3, f32)> = par_fill(n, n, &|x, y| {
            let (c, h) = f((x as f32 + 0.5) / n as f32, (y as f32 + 0.5) / n as f32);
            (srgb_to_linear(c.clamp(Vec3::ZERO, Vec3::ONE)), h)
        });
        let colors: Vec<Vec3> = both.iter().map(|b| b.0).collect();
        let heights: Vec<f32> = both.iter().map(|b| b.1).collect();
        let k = bump * n as f32 / 256.0;
        let h = |x: i64, y: i64| heights[(y.rem_euclid(n as i64) * n as i64 + x.rem_euclid(n as i64)) as usize];
        let normal = par_fill(n, n, &|x, y| {
            let (x, y) = (x as i64, y as i64);
            let dx = (h(x + 1, y) - h(x - 1, y)) * 0.5 * k;
            let dy = (h(x, y + 1) - h(x, y - 1)) * 0.5 * k;
            Vec3::new(-dx, dy, 1.0).normalize() * 0.5 + Vec3::splat(0.5)
        });
        TextureSet {
            color: Arc::new(Texture::from_levels0(name, true, n, n, colors)),
            normal: Some(Arc::new(Texture::from_levels0(&format!("{name}_normal"), false, n, n, normal))),
        }
    }

    /// Couleur seule, sans relief.
    pub fn color_only(t: Texture) -> TextureSet {
        TextureSet { color: Arc::new(t), normal: None }
    }
}

// ---------------------------------------------------------------------------
// Bruits raccordables (période entière sur [0, 1))
// ---------------------------------------------------------------------------

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

pub fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    smooth(((x - a) / (b - a)).clamp(0.0, 1.0))
}

/// Bruit de valeur raccordable : `period` = nombre de cellules par unité UV (x, y). Résultat dans [-1, 1].
pub fn tile_noise(p: Vec2, period: (i32, i32), seed: u32) -> f32 {
    let q = Vec2::new(p.x * period.0 as f32, p.y * period.1 as f32);
    let i = q.floor();
    let f = q - i;
    let (ix, iy) = (i.x as i32, i.y as i32);
    let c = |dx: i32, dy: i32| hash3((ix + dx).rem_euclid(period.0), (iy + dy).rem_euclid(period.1), 0, seed);
    let (u, v) = (smooth(f.x), smooth(f.y));
    let a = c(0, 0) + (c(1, 0) - c(0, 0)) * u;
    let b = c(0, 1) + (c(1, 1) - c(0, 1)) * u;
    (a + (b - a) * v) * 2.0 - 1.0
}

/// Bruit fractal raccordable, résultat environ dans [-1, 1].
pub fn tile_fbm(p: Vec2, period: (i32, i32), octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut amp, mut norm) = (0.0, 0.5, 0.0);
    for o in 0..octaves {
        sum += amp * tile_noise(p, (period.0 << o, period.1 << o), seed.wrapping_add(o * 31));
        norm += amp;
        amp *= 0.5;
    }
    sum / norm
}

/// Cellules de Voronoï raccordables : (distance au plus proche, au 2e plus proche, identifiant 0..1).
/// Distances en unités de cellule. `f2 - f1` petit = près d'une frontière.
pub fn tile_voronoi(p: Vec2, period: i32, seed: u32) -> (f32, f32, f32) {
    let q = p * period as f32;
    let cell = q.floor();
    let (mut f1, mut f2, mut id) = (f32::MAX, f32::MAX, 0.0);
    for dy in -1..=1 {
        for dx in -1..=1 {
            let c = cell + Vec2::new(dx as f32, dy as f32);
            let (wx, wy) = ((c.x as i32).rem_euclid(period), (c.y as i32).rem_euclid(period));
            let j = Vec2::new(hash3(wx, wy, 1, seed), hash3(wx, wy, 2, seed)) * 0.8 + Vec2::splat(0.1);
            let d = (q - (c + j)).length();
            if d < f1 {
                f2 = f1;
                f1 = d;
                id = hash3(wx, wy, 3, seed);
            } else if d < f2 {
                f2 = d;
            }
        }
    }
    (f1, f2, id)
}

// ---------------------------------------------------------------------------
// Textures prêtes à l'emploi (1 m × 1 m, raccordables)
// ---------------------------------------------------------------------------

const SIZE: u32 = 512;

/// Damier (pour vérifier les UV) : `n` cases par mètre.
pub fn checker(a: Vec3, b: Vec3, n: u32) -> TextureSet {
    TextureSet::color_only(Texture::color_fn("damier", 256, 256, move |u, v| {
        if ((u * n as f32).floor() as i32 + (v * n as f32).floor() as i32) % 2 == 0 { a } else { b }
    }))
}

/// Mur de briques (briques de 25 × 8,3 cm, joints de mortier).
pub fn bricks(brick: Vec3, mortar: Vec3, seed: u32) -> TextureSet {
    TextureSet::from_fn("briques", SIZE, 5.0, move |u, v| {
        let (rows, cols) = (12.0, 4.0);
        let y = v * rows;
        let row = y.floor();
        let fy = y - row;
        let x = u * cols + if (row as i32) % 2 == 1 { 0.5 } else { 0.0 };
        let col = x.floor();
        let fx = x - col;
        let e = (fx.min(1.0 - fx) / cols).min(fy.min(1.0 - fy) / rows);
        let m = smoothstep(0.004, 0.011, e);
        let id = hash3((col as i32).rem_euclid(cols as i32), row as i32, 0, seed);
        let p = Vec2::new(u, v);
        let grain = tile_fbm(p, (24, 24), 3, seed + 5);
        let brick_c = brick * (0.82 + 0.3 * id) * (1.0 + 0.12 * grain);
        let mortar_c = mortar * (1.0 + 0.12 * tile_fbm(p, (48, 48), 2, seed + 9));
        let chip = tile_noise(p, (64, 64), seed + 13).max(0.0) * 0.25;
        (mortar_c.lerp(brick_c, m), m * (0.85 + 0.1 * grain - chip * m))
    })
}

/// Planches de bois verticales (5 par mètre) avec veinage et joints.
pub fn planks(wood: Vec3, seed: u32) -> TextureSet {
    TextureSet::from_fn("planches", SIZE, 4.0, move |u, v| {
        let cols = 5.0;
        let x = u * cols;
        let col = x.floor();
        let fx = x - col;
        let ci = (col as i32).rem_euclid(5);
        let cut = hash3(ci, 0, 1, seed);
        let fv = (v - cut).rem_euclid(1.0);
        let edge = (fx.min(1.0 - fx) / cols).min(fv.min(1.0 - fv) * 0.8);
        let gap = smoothstep(0.002, 0.006, edge);
        let p = Vec2::new(u, v + cut);
        let grain = tile_fbm(p, (40, 3), 4, seed + ci as u32);
        let rings = ((fx * 9.0 + grain * 3.0) * std::f32::consts::PI).sin() * 0.5 + 0.5;
        let tint = 0.8 + 0.35 * hash3(ci, 0, 2, seed);
        let c = wood * tint * (0.78 + 0.3 * rings + 0.12 * grain);
        (c * (0.35 + 0.65 * gap), gap * (0.8 + 0.08 * rings))
    })
}

/// Pavés / pierres arrondies.
pub fn cobblestone(stone: Vec3, joint: Vec3, seed: u32) -> TextureSet {
    TextureSet::from_fn("paves", SIZE, 6.0, move |u, v| {
        let p = Vec2::new(u, v);
        let (f1, f2, id) = tile_voronoi(p, 7, seed);
        let e = f2 - f1;
        let mask = smoothstep(0.04, 0.16, e);
        let dome = smoothstep(0.0, 0.7, e).sqrt();
        let n = tile_fbm(p, (16, 16), 3, seed + 3);
        let c = stone * (0.72 + 0.45 * id) * (1.0 + 0.15 * n);
        let j = joint * (1.0 + 0.2 * tile_fbm(p, (32, 32), 2, seed + 7));
        (j.lerp(c, mask), mask * (0.55 + 0.45 * dome) + 0.04 * n)
    })
}

/// Herbe / pelouse vue de loin.
pub fn grass(base: Vec3, seed: u32) -> TextureSet {
    TextureSet::from_fn("herbe", SIZE, 2.0, move |u, v| {
        let p = Vec2::new(u, v);
        let large = tile_fbm(p, (4, 4), 3, seed);
        let fine = tile_fbm(p, (96, 96), 2, seed + 1);
        let dry = smoothstep(0.2, 0.6, tile_fbm(p, (3, 3), 2, seed + 2));
        let c = base * (0.8 + 0.3 * large + 0.15 * fine);
        let c = c.lerp(Vec3::new(0.62, 0.6, 0.3), dry * 0.35);
        (c, 0.5 + 0.5 * fine)
    })
}

/// Roche avec fissures.
pub fn rock(base: Vec3, seed: u32) -> TextureSet {
    TextureSet::from_fn("roche", SIZE, 6.0, move |u, v| {
        let p = Vec2::new(u, v);
        let n = tile_fbm(p, (4, 4), 5, seed);
        let (f1, f2, _) = tile_voronoi(p, 5, seed + 1);
        let crack = 1.0 - smoothstep(0.0, 0.05, f2 - f1);
        let c = base * (0.75 + 0.4 * n) * (1.0 - 0.55 * crack);
        (c, 0.5 + 0.45 * n - 0.4 * crack)
    })
}

/// Plaques de métal (50 cm) avec rainures, rivets et rayures. À combiner avec
/// `Material::metallic(1.0)` et une rugosité vers 0.35.
pub fn metal_plate(base: Vec3, seed: u32) -> TextureSet {
    TextureSet::from_fn("metal", SIZE, 5.0, move |u, v| {
        let n = 2.0;
        let (fx, fy) = ((u * n).fract(), (v * n).fract());
        let e = (fx.min(1.0 - fx)).min(fy.min(1.0 - fy)) / n;
        let groove = smoothstep(0.002, 0.006, e);
        let mut rivet = 0.0f32;
        for (cx, cy) in [(0.08, 0.08), (0.92, 0.08), (0.08, 0.92), (0.92, 0.92)] {
            let d = Vec2::new((fx - cx) / n, (fy - cy) / n).length();
            rivet = rivet.max(1.0 - smoothstep(0.004, 0.011, d));
        }
        let p = Vec2::new(u, v);
        let scratch = smoothstep(0.55, 0.75, tile_noise(p, (3, 160), seed).abs());
        let mottle = tile_fbm(p, (6, 6), 3, seed + 4);
        let c = base * (0.85 + 0.12 * mottle) * (1.0 + 0.25 * scratch) * (0.45 + 0.55 * groove);
        (c, groove * 0.6 + rivet * 0.35 - scratch * 0.03)
    })
}

/// Tuiles de toit / bardeaux qui se chevauchent (lignes horizontales).
pub fn shingles(color: Vec3, seed: u32) -> TextureSet {
    TextureSet::from_fn("tuiles", SIZE, 6.0, move |u, v| {
        let (rows, cols) = (8.0, 6.0);
        let y = v * rows;
        let row = y.floor();
        let fy = y - row;
        let x = u * cols + if (row as i32) % 2 == 1 { 0.5 } else { 0.0 };
        let col = x.floor();
        let fx = x - col;
        let side = smoothstep(0.0, 0.05, fx.min(1.0 - fx));
        let id = hash3((col as i32).rem_euclid(cols as i32), row as i32, 4, seed);
        let thick = smoothstep(0.0, 0.9, fy);
        let p = Vec2::new(u, v);
        let n = tile_fbm(p, (32, 32), 3, seed + 1);
        let c = color * (0.75 + 0.35 * id) * (0.55 + 0.45 * thick) * (1.0 + 0.1 * n) * (0.6 + 0.4 * side);
        (c, thick * side * 0.9 + 0.05 * n)
    })
}

/// Bruit coloré générique entre deux couleurs (`scale` taches par mètre).
pub fn mottled(a: Vec3, b: Vec3, scale: i32, seed: u32) -> TextureSet {
    TextureSet::from_fn("tachete", SIZE, 2.0, move |u, v| {
        let n = tile_fbm(Vec2::new(u, v), (scale, scale), 4, seed);
        (a.lerp(b, n * 0.5 + 0.5), n * 0.5 + 0.5)
    })
}
