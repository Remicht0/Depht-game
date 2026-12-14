//! Modélisation par champs de distance signée (SDF) : on assemble des formes
//! (sphères, boîtes, capsules…) avec des unions douces, des soustractions et des
//! déformations, puis on en tire un maillage (`.mesh(détail)`).
//! Parfait pour l'organique : personnages, créatures, champignons, rochers, terrains.
//!
//! Chaque forme porte une couleur (sRGB 0..1) ; les unions douces mélangent les couleurs.

use crate::mesh::Mesh;
use glam::{Quat, Vec2, Vec3};
use std::sync::Arc;

type Field = dyn Fn(Vec3) -> (f32, Vec3) + Send + Sync;

/// Une forme définie par sa distance signée (négative à l'intérieur) et sa couleur.
#[derive(Clone)]
pub struct Sdf(Arc<Field>);

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

impl Sdf {
    pub fn new(f: impl Fn(Vec3) -> (f32, Vec3) + Send + Sync + 'static) -> Sdf {
        Sdf(Arc::new(f))
    }

    #[inline]
    pub fn eval(&self, p: Vec3) -> (f32, Vec3) {
        (self.0)(p)
    }

    #[inline]
    pub fn dist(&self, p: Vec3) -> f32 {
        self.eval(p).0
    }

    /// Gradient (direction de la normale) par différences tétraédriques.
    pub fn gradient(&self, p: Vec3, e: f32) -> Vec3 {
        let k = [
            Vec3::new(1.0, -1.0, -1.0),
            Vec3::new(-1.0, -1.0, 1.0),
            Vec3::new(-1.0, 1.0, -1.0),
            Vec3::new(1.0, 1.0, 1.0),
        ];
        k.iter().map(|&k| k * self.dist(p + k * e)).sum::<Vec3>() / (4.0 * e)
    }

    // --------------------------- Booléens ---------------------------

    pub fn union(self, o: Sdf) -> Sdf {
        Sdf::new(move |p| {
            let a = self.eval(p);
            let b = o.eval(p);
            if a.0 <= b.0 { a } else { b }
        })
    }

    /// Union douce : fusionne les formes avec un congé de taille `k` (en mètres).
    pub fn smooth_union(self, o: Sdf, k: f32) -> Sdf {
        Sdf::new(move |p| {
            let (d1, c1) = self.eval(p);
            let (d2, c2) = o.eval(p);
            let h = (0.5 + 0.5 * (d2 - d1) / k).clamp(0.0, 1.0);
            (lerp(d2, d1, h) - k * h * (1.0 - h), c2.lerp(c1, h))
        })
    }

    /// Creuse `o` dans `self`. La surface creusée prend la couleur de `o`.
    pub fn subtract(self, o: Sdf) -> Sdf {
        Sdf::new(move |p| {
            let a = self.eval(p);
            let (db, cb) = o.eval(p);
            if a.0 >= -db { a } else { (-db, cb) }
        })
    }

    pub fn smooth_subtract(self, o: Sdf, k: f32) -> Sdf {
        Sdf::new(move |p| {
            let (d1, c1) = self.eval(p);
            let (d2, c2) = o.eval(p);
            let h = (0.5 - 0.5 * (d1 + d2) / k).clamp(0.0, 1.0);
            (lerp(d1, -d2, h) + k * h * (1.0 - h), c1.lerp(c2, h))
        })
    }

    /// Garde seulement la partie commune. La couleur vient de la forme « qui coupe ».
    pub fn intersect(self, o: Sdf) -> Sdf {
        Sdf::new(move |p| {
            let a = self.eval(p);
            let b = o.eval(p);
            if a.0 >= b.0 { a } else { b }
        })
    }

    pub fn smooth_intersect(self, o: Sdf, k: f32) -> Sdf {
        Sdf::new(move |p| {
            let (d1, c1) = self.eval(p);
            let (d2, c2) = o.eval(p);
            let h = (0.5 - 0.5 * (d2 - d1) / k).clamp(0.0, 1.0);
            (lerp(d2, d1, h) + k * h * (1.0 - h), c2.lerp(c1, h))
        })
    }

    // ------------------------- Transformations -------------------------

    pub fn translate(self, v: Vec3) -> Sdf {
        Sdf::new(move |p| self.eval(p - v))
    }

    pub fn rotate(self, q: Quat) -> Sdf {
        let inv = q.inverse();
        Sdf::new(move |p| self.eval(inv * p))
    }

    pub fn rotate_x(self, deg: f32) -> Sdf {
        self.rotate(Quat::from_rotation_x(deg.to_radians()))
    }

    pub fn rotate_y(self, deg: f32) -> Sdf {
        self.rotate(Quat::from_rotation_y(deg.to_radians()))
    }

    pub fn rotate_z(self, deg: f32) -> Sdf {
        self.rotate(Quat::from_rotation_z(deg.to_radians()))
    }

    /// Échelle uniforme.
    pub fn scale(self, s: f32) -> Sdf {
        Sdf::new(move |p| {
            let (d, c) = self.eval(p / s);
            (d * s, c)
        })
    }

    /// Échelle non uniforme (approximative : rester entre 0.5 et 2 par axe).
    pub fn stretch(self, s: Vec3) -> Sdf {
        let m = s.min_element();
        Sdf::new(move |p| {
            let (d, c) = self.eval(p / s);
            (d * m, c)
        })
    }

    /// Symétrie gauche/droite : ce qui est modélisé côté X > 0 apparaît aussi côté X < 0.
    pub fn mirror_x(self) -> Sdf {
        Sdf::new(move |p| self.eval(Vec3::new(p.x.abs(), p.y, p.z)))
    }

    /// Arrondit les arêtes (gonfle la forme de `r`).
    pub fn round(self, r: f32) -> Sdf {
        Sdf::new(move |p| {
            let (d, c) = self.eval(p);
            (d - r, c)
        })
    }

    /// Rend la forme creuse avec une paroi d'épaisseur `t`.
    pub fn shell(self, t: f32) -> Sdf {
        Sdf::new(move |p| {
            let (d, c) = self.eval(p);
            (d.abs() - t, c)
        })
    }

    /// Déforme la surface : `f(p)` > 0 creuse, < 0 bombe. Garder de petites amplitudes.
    pub fn displace(self, f: impl Fn(Vec3) -> f32 + Send + Sync + 'static) -> Sdf {
        Sdf::new(move |p| {
            let (d, c) = self.eval(p);
            (d + f(p), c)
        })
    }

    /// Torsion autour de l'axe Y (`deg_per_m` degrés par mètre de hauteur).
    pub fn twist_y(self, deg_per_m: f32) -> Sdf {
        let k = deg_per_m.to_radians();
        Sdf::new(move |p| {
            let (s, c) = (k * p.y).sin_cos();
            self.eval(Vec3::new(c * p.x - s * p.z, p.y, s * p.x + c * p.z))
        })
    }

    // ----------------------------- Couleur -----------------------------

    pub fn paint(self, color: Vec3) -> Sdf {
        Sdf::new(move |p| (self.eval(p).0, color))
    }

    /// Couleur selon la position : `f(position, couleur actuelle)`.
    pub fn paint_fn(self, f: impl Fn(Vec3, Vec3) -> Vec3 + Send + Sync + 'static) -> Sdf {
        Sdf::new(move |p| {
            let (d, c) = self.eval(p);
            (d, f(p, c))
        })
    }

    // ----------------------------- Maillage -----------------------------

    /// Convertit en maillage. `detail` = nombre de cellules sur la plus grande dimension
    /// (64 = brouillon, 128 = bien, 200+ = fin). Les limites sont trouvées automatiquement
    /// dans un cube de ±12 m autour de l'origine. Les UV sont posés par projection boîte.
    pub fn mesh(&self, detail: usize) -> Mesh {
        let (min, max) = self.find_bounds(12.0);
        self.mesh_in(min, max, detail)
    }

    /// Trouve la boîte englobante de la surface par échantillonnage grossier.
    pub fn find_bounds(&self, search: f32) -> (Vec3, Vec3) {
        let n = 64usize;
        let cell = 2.0 * search / (n - 1) as f32;
        let mut mn = Vec3::splat(f32::INFINITY);
        let mut mx = Vec3::splat(f32::NEG_INFINITY);
        for z in 0..n {
            for y in 0..n {
                for x in 0..n {
                    let p = Vec3::new(x as f32, y as f32, z as f32) * cell - Vec3::splat(search);
                    if self.dist(p) < cell * 0.9 {
                        mn = mn.min(p);
                        mx = mx.max(p);
                    }
                }
            }
        }
        assert!(mn.x.is_finite(), "SDF vide : aucune surface trouvée dans ±{search} m");
        if mn.min_element() <= -search + cell || mx.max_element() >= search - cell {
            eprintln!("attention : la forme touche la limite de recherche ±{search} m, utiliser mesh_in()");
        }
        (mn - Vec3::splat(cell), mx + Vec3::splat(cell))
    }

    /// Maillage dans une boîte donnée (algorithme « surface nets » + projection sur la surface).
    pub fn mesh_in(&self, min: Vec3, max: Vec3, detail: usize) -> Mesh {
        let size = max - min;
        let cell = size.max_element() / detail.max(4) as f32;
        let n = [
            (size.x / cell).ceil() as usize + 2,
            (size.y / cell).ceil() as usize + 2,
            (size.z / cell).ceil() as usize + 2,
        ];
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
        let slab = n[0] * n[1];
        let idx = |x: usize, y: usize, z: usize| x + n[0] * (y + n[1] * z);

        // 1. Échantillonnage de la grille (en parallèle par tranches de Z).
        let mut d = vec![0f32; slab * n[2]];
        let zchunk = n[2].div_ceil(threads);
        std::thread::scope(|s| {
            for (ci, chunk) in d.chunks_mut(slab * zchunk).enumerate() {
                s.spawn(move || {
                    for (k, v) in chunk.iter_mut().enumerate() {
                        let g = ci * slab * zchunk + k;
                        let p = Vec3::new((g % n[0]) as f32, ((g / n[0]) % n[1]) as f32, (g / slab) as f32);
                        *v = self.dist(min + p * cell);
                    }
                });
            }
        });

        // 2. Un sommet par cellule traversée par la surface.
        let nc = [n[0] - 1, n[1] - 1, n[2] - 1];
        let cidx = |c: [usize; 3]| c[0] + nc[0] * (c[1] + nc[1] * c[2]);
        let mut cell_vert = vec![u32::MAX; nc[0] * nc[1] * nc[2]];
        let mut positions = Vec::new();
        let mut cell_min = Vec::new();
        let corner = |i: usize| Vec3::new((i & 1) as f32, ((i >> 1) & 1) as f32, ((i >> 2) & 1) as f32);
        let mut edges = Vec::with_capacity(12);
        for a in 0..8usize {
            for bit in [1usize, 2, 4] {
                if a & bit == 0 {
                    edges.push((a, a | bit));
                }
            }
        }
        for z in 0..nc[2] {
            for y in 0..nc[1] {
                for x in 0..nc[0] {
                    let mut vals = [0f32; 8];
                    let mut mask = 0u8;
                    for (i, v) in vals.iter_mut().enumerate() {
                        *v = d[idx(x + (i & 1), y + ((i >> 1) & 1), z + ((i >> 2) & 1))];
                        if *v < 0.0 {
                            mask |= 1 << i;
                        }
                    }
                    if mask == 0 || mask == 255 {
                        continue;
                    }
                    let mut sum = Vec3::ZERO;
                    let mut cnt = 0.0;
                    for &(a, b) in &edges {
                        let (da, db) = (vals[a], vals[b]);
                        if (da < 0.0) != (db < 0.0) {
                            let t = da / (da - db);
                            sum += corner(a).lerp(corner(b), t);
                            cnt += 1.0;
                        }
                    }
                    let c0 = min + Vec3::new(x as f32, y as f32, z as f32) * cell;
                    cell_vert[cidx([x, y, z])] = positions.len() as u32;
                    positions.push(c0 + sum / cnt * cell);
                    cell_min.push(c0);
                }
            }
        }

        // 3. Projection sur la vraie surface + normales + couleurs (en parallèle).
        let mut normals = vec![Vec3::ZERO; positions.len()];
        let mut colors = vec![Vec3::ZERO; positions.len()];
        let chunk = positions.len().div_ceil(threads).max(1);
        let e = cell * 0.25;
        std::thread::scope(|s| {
            for (((pos, nor), col), cm) in positions
                .chunks_mut(chunk)
                .zip(normals.chunks_mut(chunk))
                .zip(colors.chunks_mut(chunk))
                .zip(cell_min.chunks(chunk))
            {
                s.spawn(move || {
                    for i in 0..pos.len() {
                        let mut p = pos[i];
                        for _ in 0..3 {
                            let dd = self.dist(p);
                            let g = self.gradient(p, e);
                            let gl = g.length_squared();
                            if gl < 1e-12 {
                                break;
                            }
                            p -= g * (dd / gl);
                            p = p.clamp(cm[i], cm[i] + Vec3::splat(cell));
                        }
                        pos[i] = p;
                        let g = self.gradient(p, e).normalize_or_zero();
                        nor[i] = if g == Vec3::ZERO { Vec3::Y } else { g };
                        col[i] = self.eval(p).1;
                    }
                });
            }
        });

        // 4. Faces : un quad par arête de grille qui traverse la surface.
        let uvs = vec![glam::Vec2::ZERO; positions.len()];
        let mut m = Mesh { positions, normals, colors, uvs, indices: Vec::new() };
        for z in 0..n[2] {
            for y in 0..n[1] {
                for x in 0..n[0] {
                    let base = [x, y, z];
                    let d0 = d[idx(x, y, z)];
                    for axis in 0..3 {
                        let mut b1 = base;
                        b1[axis] += 1;
                        if b1[axis] >= n[axis] {
                            continue;
                        }
                        let d1 = d[idx(b1[0], b1[1], b1[2])];
                        if (d0 < 0.0) == (d1 < 0.0) {
                            continue;
                        }
                        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                        if base[u] == 0 || base[v] == 0 || base[u] >= nc[u] || base[v] >= nc[v] {
                            continue;
                        }
                        let c = |du: usize, dv: usize| {
                            let mut cc = base;
                            cc[u] -= du;
                            cc[v] -= dv;
                            cell_vert[cidx(cc)]
                        };
                        let mut q = [c(1, 1), c(0, 1), c(0, 0), c(1, 0)];
                        if q.contains(&u32::MAX) {
                            continue;
                        }
                        if d0 >= 0.0 {
                            q.reverse();
                        }
                        let p = |i: usize| m.positions[q[i] as usize];
                        if p(0).distance_squared(p(2)) <= p(1).distance_squared(p(3)) {
                            m.indices.extend_from_slice(&[q[0], q[1], q[2], q[0], q[2], q[3]]);
                        } else {
                            m.indices.extend_from_slice(&[q[0], q[1], q[3], q[1], q[2], q[3]]);
                        }
                    }
                }
            }
        }
        m.uv_box()
    }
}

// ----------------------------- Primitives -----------------------------

pub fn sphere(r: f32, color: Vec3) -> Sdf {
    Sdf::new(move |p| (p.length() - r, color))
}

/// Ellipsoïde de demi-axes `radii`.
pub fn ellipsoid(radii: Vec3, color: Vec3) -> Sdf {
    Sdf::new(move |p| {
        let k0 = (p / radii).length();
        let k1 = (p / (radii * radii)).length();
        if k1 < 1e-9 {
            (-radii.min_element(), color)
        } else {
            (k0 * (k0 - 1.0) / k1, color)
        }
    })
}

/// Pavé centré, `size` = dimensions totales.
pub fn cuboid(size: Vec3, color: Vec3) -> Sdf {
    let b = size * 0.5;
    Sdf::new(move |p| {
        let q = p.abs() - b;
        (q.max(Vec3::ZERO).length() + q.max_element().min(0.0), color)
    })
}

/// Pavé aux arêtes arrondies de rayon `radius`.
pub fn round_cuboid(size: Vec3, radius: f32, color: Vec3) -> Sdf {
    let r = radius.min(size.min_element() * 0.5);
    cuboid(size - Vec3::splat(2.0 * r), color).round(r)
}

/// Capsule (cylindre aux bouts ronds) de `a` à `b`. Idéal pour bras, jambes, doigts.
pub fn capsule(a: Vec3, b: Vec3, r: f32, color: Vec3) -> Sdf {
    Sdf::new(move |p| {
        let pa = p - a;
        let ba = b - a;
        let h = (pa.dot(ba) / ba.dot(ba)).clamp(0.0, 1.0);
        ((pa - ba * h).length() - r, color)
    })
}

/// Capsule effilée : rayon `ra` en `a`, `rb` en `b`.
pub fn tapered_capsule(a: Vec3, b: Vec3, ra: f32, rb: f32, color: Vec3) -> Sdf {
    Sdf::new(move |p| {
        let pa = p - a;
        let ba = b - a;
        let h = (pa.dot(ba) / ba.dot(ba)).clamp(0.0, 1.0);
        ((pa - ba * h).length() - (ra + (rb - ra) * h), color)
    })
}

/// Cylindre vertical centré (axe Y).
pub fn cylinder(r: f32, height: f32, color: Vec3) -> Sdf {
    let h = height * 0.5;
    Sdf::new(move |p| {
        let d = Vec2::new(Vec2::new(p.x, p.z).length() - r, p.y.abs() - h);
        (d.max_element().min(0.0) + d.max(Vec2::ZERO).length(), color)
    })
}

/// Cône tronqué vertical centré : rayon `r_bottom` en bas, `r_top` en haut.
pub fn cone(r_bottom: f32, r_top: f32, height: f32, color: Vec3) -> Sdf {
    let h = height * 0.5;
    Sdf::new(move |p| {
        let q = Vec2::new(Vec2::new(p.x, p.z).length(), p.y);
        let k1 = Vec2::new(r_top, h);
        let k2 = Vec2::new(r_top - r_bottom, 2.0 * h);
        let ca = Vec2::new(q.x - q.x.min(if q.y < 0.0 { r_bottom } else { r_top }), q.y.abs() - h);
        let cb = q - k1 + k2 * ((k1 - q).dot(k2) / k2.dot(k2)).clamp(0.0, 1.0);
        let s = if cb.x < 0.0 && ca.y < 0.0 { -1.0 } else { 1.0 };
        (s * ca.length_squared().min(cb.length_squared()).sqrt(), color)
    })
}

/// Tore à plat dans le plan XZ.
pub fn torus(major: f32, minor: f32, color: Vec3) -> Sdf {
    Sdf::new(move |p| {
        let q = Vec2::new(Vec2::new(p.x, p.z).length() - major, p.y);
        (q.length() - minor, color)
    })
}

/// Demi-espace au-dessus de y = h (intérieur = en dessous). Utile avec `intersect`
/// pour couper une forme à plat : `forme.intersect(below(h, couleur))`.
pub fn below(h: f32, color: Vec3) -> Sdf {
    Sdf::new(move |p| (p.y - h, color))
}

/// Demi-espace au-dessus de y = h (intérieur = au-dessus).
pub fn above(h: f32, color: Vec3) -> Sdf {
    Sdf::new(move |p| (h - p.y, color))
}
