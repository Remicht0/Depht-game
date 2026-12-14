//! Maillages polygonaux : primitives (cube, cylindre, sphère, tour/lathe, extrusion…),
//! transformations, style (lisse ou facettes « low poly ») et coordonnées de texture (UV).
//!
//! Conventions : Y vers le haut, unités en mètres, l'avant du modèle regarde +Z.
//! UV à l'échelle du monde : 1 unité UV = 1 mètre (les textures se répètent chaque mètre).

use crate::noise;
use glam::{Mat3, Mat4, Quat, Vec2, Vec3};
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Default, Debug)]
pub struct Mesh {
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    /// Couleurs sRGB (0..1) par sommet. Elles teintent la texture (blanc = texture pure).
    pub colors: Vec<Vec3>,
    pub uvs: Vec<Vec2>,
    pub indices: Vec<u32>,
}

/// UV par projection plane selon la direction `n` : l'image reste « debout »
/// sur les faces verticales (v vers le bas, comme dans une image).
pub fn planar_uv(p: Vec3, n: Vec3) -> Vec2 {
    let n = n.normalize_or_zero();
    let up_ref = if n.y.abs() > 0.9 { Vec3::NEG_Z } else { Vec3::Y };
    let right = up_ref.cross(n).normalize_or_zero();
    let up = n.cross(right);
    Vec2::new(p.dot(right), -p.dot(up))
}

impl Mesh {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn vertex_count(&self) -> usize {
        self.positions.len()
    }

    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    pub fn bounds(&self) -> (Vec3, Vec3) {
        if self.positions.is_empty() {
            return (Vec3::ZERO, Vec3::ZERO);
        }
        let mut mn = Vec3::splat(f32::INFINITY);
        let mut mx = Vec3::splat(f32::NEG_INFINITY);
        for p in &self.positions {
            mn = mn.min(*p);
            mx = mx.max(*p);
        }
        (mn, mx)
    }

    pub fn push_vertex(&mut self, p: Vec3, n: Vec3, c: Vec3) -> u32 {
        self.push_vertex_uv(p, n, c, Vec2::ZERO)
    }

    pub fn push_vertex_uv(&mut self, p: Vec3, n: Vec3, c: Vec3, uv: Vec2) -> u32 {
        self.positions.push(p);
        self.normals.push(n);
        self.colors.push(c);
        self.uvs.push(uv);
        (self.positions.len() - 1) as u32
    }

    pub fn push_triangle(&mut self, a: u32, b: u32, c: u32) {
        self.indices.extend_from_slice(&[a, b, c]);
    }

    /// Ajoute le triangle (a, b, c) en choisissant l'ordre pour que sa face regarde `facing`.
    /// Les triangles dégénérés sont ignorés.
    pub fn push_triangle_facing(&mut self, a: u32, b: u32, c: u32, facing: Vec3) {
        let (pa, pb, pc) = (self.positions[a as usize], self.positions[b as usize], self.positions[c as usize]);
        let n = (pb - pa).cross(pc - pa);
        if n.length_squared() < 1e-14 {
            return;
        }
        if n.dot(facing) >= 0.0 {
            self.push_triangle(a, b, c);
        } else {
            self.push_triangle(a, c, b);
        }
    }

    /// Triangle à normale plate, orienté vers `facing`, UV par projection plane.
    pub fn push_flat_triangle(&mut self, a: Vec3, b: Vec3, c: Vec3, facing: Vec3, color: Vec3) {
        let (mut b, mut c) = (b, c);
        let mut n = (b - a).cross(c - a);
        if n.length_squared() < 1e-14 {
            return;
        }
        if n.dot(facing) < 0.0 {
            std::mem::swap(&mut b, &mut c);
            n = -n;
        }
        let n = n.normalize();
        let i = self.push_vertex_uv(a, n, color, planar_uv(a, n));
        self.push_vertex_uv(b, n, color, planar_uv(b, n));
        self.push_vertex_uv(c, n, color, planar_uv(c, n));
        self.push_triangle(i, i + 1, i + 2);
    }

    /// Quadrilatère plan (4 coins dans l'ordre du contour) orienté vers `facing`.
    pub fn push_flat_quad(&mut self, q: [Vec3; 4], facing: Vec3, color: Vec3) {
        let n0 = (q[1] - q[0]).cross(q[2] - q[0]);
        let q = if n0.dot(facing) < 0.0 { [q[0], q[3], q[2], q[1]] } else { q };
        let n = (q[1] - q[0]).cross(q[2] - q[0]).normalize_or_zero();
        let i = self.push_vertex_uv(q[0], n, color, planar_uv(q[0], n));
        for p in &q[1..] {
            self.push_vertex_uv(*p, n, color, planar_uv(*p, n));
        }
        self.push_triangle(i, i + 1, i + 2);
        self.push_triangle(i, i + 2, i + 3);
    }

    fn fix_uvs(&mut self) {
        self.uvs.resize(self.positions.len(), Vec2::ZERO);
    }

    // ------------------------------------------------------------------
    // Assemblage et transformations
    // ------------------------------------------------------------------

    pub fn merge(&mut self, other: &Mesh) {
        self.fix_uvs();
        let off = self.positions.len() as u32;
        self.positions.extend_from_slice(&other.positions);
        self.normals.extend_from_slice(&other.normals);
        self.colors.extend_from_slice(&other.colors);
        self.uvs.extend_from_slice(&other.uvs);
        self.fix_uvs();
        self.indices.extend(other.indices.iter().map(|i| i + off));
    }

    pub fn merged(mut self, other: &Mesh) -> Mesh {
        self.merge(other);
        self
    }

    pub fn transform(mut self, m: Mat4) -> Mesh {
        let nm = Mat3::from_mat4(m).inverse().transpose();
        for p in &mut self.positions {
            *p = m.transform_point3(*p);
        }
        for n in &mut self.normals {
            *n = (nm * *n).normalize_or_zero();
        }
        if m.determinant() < 0.0 {
            for t in self.indices.chunks_exact_mut(3) {
                t.swap(1, 2);
            }
        }
        self
    }

    pub fn translate(self, v: Vec3) -> Mesh {
        self.transform(Mat4::from_translation(v))
    }

    pub fn rotate(self, q: Quat) -> Mesh {
        self.transform(Mat4::from_quat(q))
    }

    /// Rotation en degrés autour de X.
    pub fn rotate_x(self, deg: f32) -> Mesh {
        self.rotate(Quat::from_rotation_x(deg.to_radians()))
    }

    pub fn rotate_y(self, deg: f32) -> Mesh {
        self.rotate(Quat::from_rotation_y(deg.to_radians()))
    }

    pub fn rotate_z(self, deg: f32) -> Mesh {
        self.rotate(Quat::from_rotation_z(deg.to_radians()))
    }

    /// Échelle (peut être non uniforme, ex. `vec3(1.0, 0.5, 1.0)`).
    pub fn scale(self, s: Vec3) -> Mesh {
        self.transform(Mat4::from_scale(s))
    }

    /// Ajoute une copie miroir par rapport au plan X = 0 (symétrie gauche/droite).
    pub fn symmetrize_x(self) -> Mesh {
        let mirror = self.clone().scale(Vec3::new(-1.0, 1.0, 1.0));
        self.merged(&mirror)
    }

    // ------------------------------------------------------------------
    // Style et couleur
    // ------------------------------------------------------------------

    /// Style « low poly » : chaque triangle a sa propre normale (facettes visibles).
    pub fn flat(mut self) -> Mesh {
        self.fix_uvs();
        let mut out = Mesh::new();
        for t in self.indices.chunks_exact(3) {
            let [a, b, c] = [t[0] as usize, t[1] as usize, t[2] as usize];
            let (pa, pb, pc) = (self.positions[a], self.positions[b], self.positions[c]);
            let n = (pb - pa).cross(pc - pa).normalize_or_zero();
            if n == Vec3::ZERO {
                continue;
            }
            let i = out.push_vertex_uv(pa, n, self.colors[a], self.uvs[a]);
            out.push_vertex_uv(pb, n, self.colors[b], self.uvs[b]);
            out.push_vertex_uv(pc, n, self.colors[c], self.uvs[c]);
            out.push_triangle(i, i + 1, i + 2);
        }
        out
    }

    /// Recalcule des normales lissées (moyenne pondérée des faces voisines, sommets partagés).
    pub fn smooth(mut self) -> Mesh {
        let mut acc = vec![Vec3::ZERO; self.positions.len()];
        for t in self.indices.chunks_exact(3) {
            let [a, b, c] = [t[0] as usize, t[1] as usize, t[2] as usize];
            let n = (self.positions[b] - self.positions[a]).cross(self.positions[c] - self.positions[a]);
            acc[a] += n;
            acc[b] += n;
            acc[c] += n;
        }
        self.normals = acc.into_iter().map(|n| n.normalize_or_zero()).collect();
        self
    }

    /// Recolore tout le maillage.
    pub fn paint(mut self, color: Vec3) -> Mesh {
        self.colors.iter_mut().for_each(|c| *c = color);
        self
    }

    /// Recolore selon une fonction (position, normale, couleur actuelle) -> couleur.
    pub fn paint_fn(mut self, f: impl Fn(Vec3, Vec3, Vec3) -> Vec3) -> Mesh {
        for i in 0..self.positions.len() {
            self.colors[i] = f(self.positions[i], self.normals[i], self.colors[i]);
        }
        self
    }

    /// Pousse chaque sommet le long de sa normale de `f(position)`.
    /// Pensez à rappeler `.smooth()` ou `.flat()` ensuite.
    pub fn displace(mut self, f: impl Fn(Vec3) -> f32) -> Mesh {
        for i in 0..self.positions.len() {
            let p = self.positions[i];
            self.positions[i] = p + self.normals[i] * f(p);
        }
        self
    }

    /// Décale aléatoirement les sommets (même position = même décalage, donc pas de trous).
    /// Idéal pour des rochers ou feuillages low poly. Rappeler `.flat()` ensuite.
    pub fn jitter(mut self, amount: f32, seed: u32) -> Mesh {
        for p in &mut self.positions {
            let q = (*p * 1000.0).round();
            let (x, y, z) = (q.x as i32, q.y as i32, q.z as i32);
            let o = Vec3::new(
                noise::hash3(x, y, z, seed),
                noise::hash3(x, y, z, seed.wrapping_add(1)),
                noise::hash3(x, y, z, seed.wrapping_add(2)),
            ) * 2.0
                - Vec3::ONE;
            *p += o * amount;
        }
        self
    }

    // ------------------------------------------------------------------
    // UV (coordonnées de texture)
    // ------------------------------------------------------------------

    /// UV par projection « boîte » (triplanaire) : chaque triangle est projeté selon
    /// l'axe dominant de sa normale. Marche sur n'importe quelle forme (SDF, rochers…).
    /// Les sommets aux coutures sont dupliqués, les normales sont conservées.
    pub fn uv_box(self) -> Mesh {
        let mut out = Mesh { indices: Vec::with_capacity(self.indices.len()), ..Mesh::default() };
        let mut map: HashMap<(u32, u8), u32> = HashMap::new();
        for t in self.indices.chunks_exact(3) {
            let (pa, pb, pc) = (
                self.positions[t[0] as usize],
                self.positions[t[1] as usize],
                self.positions[t[2] as usize],
            );
            let f = (pb - pa).cross(pc - pa);
            let a = f.abs();
            let (axis, s) = if a.x >= a.y && a.x >= a.z {
                (0u8, f.x)
            } else if a.y >= a.z {
                (1, f.y)
            } else {
                (2, f.z)
            };
            let code = axis * 2 + (s < 0.0) as u8;
            let mut dir = Vec3::ZERO;
            dir[axis as usize] = if s < 0.0 { -1.0 } else { 1.0 };
            for &vi in t {
                let ni = match map.get(&(vi, code)) {
                    Some(&ni) => ni,
                    None => {
                        let v = vi as usize;
                        let p = self.positions[v];
                        let ni = out.push_vertex_uv(p, self.normals[v], self.colors[v], planar_uv(p, dir));
                        map.insert((vi, code), ni);
                        ni
                    }
                };
                out.indices.push(ni);
            }
        }
        out
    }

    /// Tangentes par sommet (xyz = direction +u, w = sens de la bitangente), au format
    /// glTF : bitangente = normale × tangente × w, et pointe vers le « haut » de l'image.
    pub fn tangents(&self) -> Vec<glam::Vec4> {
        let n = self.positions.len();
        let mut tu = vec![Vec3::ZERO; n];
        let mut tv = vec![Vec3::ZERO; n];
        if self.uvs.len() == n {
            for t in self.indices.chunks_exact(3) {
                let [a, b, c] = [t[0] as usize, t[1] as usize, t[2] as usize];
                let (e1, e2) = (self.positions[b] - self.positions[a], self.positions[c] - self.positions[a]);
                let (d1, d2) = (self.uvs[b] - self.uvs[a], self.uvs[c] - self.uvs[a]);
                let det = d1.x * d2.y - d2.x * d1.y;
                if det.abs() < 1e-12 {
                    continue;
                }
                let r = 1.0 / det;
                let dpdu = (e1 * d2.y - e2 * d1.y) * r;
                let dpdv = (e2 * d1.x - e1 * d2.x) * r;
                for i in [a, b, c] {
                    tu[i] += dpdu;
                    tv[i] += dpdv;
                }
            }
        }
        (0..n)
            .map(|i| {
                let nm = self.normals[i].normalize_or_zero();
                let mut t = (tu[i] - nm * nm.dot(tu[i])).normalize_or_zero();
                if t == Vec3::ZERO {
                    t = nm.any_orthonormal_vector();
                }
                let w = if nm.cross(t).dot(-tv[i]) < 0.0 { -1.0 } else { 1.0 };
                t.extend(w)
            })
            .collect()
    }

    /// Multiplie les UV : 2.0 = motif deux fois plus petit (plus répété).
    pub fn uv_scale(mut self, s: f32) -> Mesh {
        self.uvs.iter_mut().for_each(|uv| *uv *= s);
        self
    }

    /// Décale les UV (pour varier le motif entre deux objets identiques).
    pub fn uv_offset(mut self, o: Vec2) -> Mesh {
        self.uvs.iter_mut().for_each(|uv| *uv += o);
        self
    }

    // ------------------------------------------------------------------
    // Primitives
    // ------------------------------------------------------------------

    /// Pavé centré sur l'origine, `size` = dimensions totales.
    pub fn cuboid(size: Vec3, color: Vec3) -> Mesh {
        let h = size * 0.5;
        let mut m = Mesh::new();
        let axes = [Vec3::X, Vec3::Y, Vec3::Z];
        for a in 0..3 {
            let n = axes[a];
            let u = axes[(a + 1) % 3];
            let v = axes[(a + 2) % 3];
            let (hn, hu, hv) = (h[a], h[(a + 1) % 3], h[(a + 2) % 3]);
            for s in [1.0f32, -1.0] {
                let c = n * hn * s;
                let q = [c - u * hu - v * hv, c + u * hu - v * hv, c + u * hu + v * hv, c - u * hu + v * hv];
                m.push_flat_quad(q, n * s, color);
            }
        }
        m
    }

    /// Plan horizontal centré, face vers le haut.
    pub fn plane(size_x: f32, size_z: f32, color: Vec3) -> Mesh {
        let (x, z) = (size_x * 0.5, size_z * 0.5);
        let mut m = Mesh::new();
        m.push_flat_quad(
            [Vec3::new(-x, 0.0, -z), Vec3::new(x, 0.0, -z), Vec3::new(x, 0.0, z), Vec3::new(-x, 0.0, z)],
            Vec3::Y,
            color,
        );
        m
    }

    /// Objet de révolution autour de l'axe Y (vase, tronc, champignon, bouteille…).
    /// `profile` : points (rayon, hauteur) tracés DE BAS EN HAUT. Commencer et finir
    /// au rayon 0 pour fermer l'objet. Les angles vifs du profil (> 45°) restent nets.
    /// UV : u autour de l'axe, v le long du profil.
    pub fn lathe(profile: &[Vec2], segments: usize, color: Vec3) -> Mesh {
        let mut m = Mesh::new();
        let segments = segments.max(3);
        let np = profile.len();
        if np < 2 {
            return m;
        }
        let rmax = profile.iter().map(|p| p.x).fold(0.0, f32::max).max(1e-3);
        let mut arc = vec![0.0f32; np];
        for k in 1..np {
            arc[k] = arc[k - 1] + profile[k].distance(profile[k - 1]);
        }
        let seg_n: Vec<Vec2> = (0..np - 1)
            .map(|k| {
                let t = profile[k + 1] - profile[k];
                Vec2::new(t.y, -t.x).normalize_or_zero()
            })
            .collect();
        let crease = 45f32.to_radians().cos();
        for k in 0..np - 1 {
            let sn = seg_n[k];
            if sn == Vec2::ZERO {
                continue;
            }
            let n0 = if k > 0 && seg_n[k - 1].dot(sn) > crease { (seg_n[k - 1] + sn).normalize() } else { sn };
            let n1 = if k + 1 < np - 1 && seg_n[k + 1].dot(sn) > crease { (seg_n[k + 1] + sn).normalize() } else { sn };
            let (p0, p1) = (profile[k], profile[k + 1]);
            let base = m.positions.len() as u32;
            for i in 0..=segments {
                let f = i as f32 / segments as f32;
                let (s, c) = (f * TAU).sin_cos();
                let u = f * TAU * rmax;
                m.push_vertex_uv(
                    Vec3::new(p0.x * c, p0.y, p0.x * s),
                    Vec3::new(n0.x * c, n0.y, n0.x * s),
                    color,
                    Vec2::new(u, -arc[k]),
                );
                m.push_vertex_uv(
                    Vec3::new(p1.x * c, p1.y, p1.x * s),
                    Vec3::new(n1.x * c, n1.y, n1.x * s),
                    color,
                    Vec2::new(u, -arc[k + 1]),
                );
            }
            for i in 0..segments as u32 {
                let th = (i as f32 + 0.5) / segments as f32 * TAU;
                let (s, c) = th.sin_cos();
                let facing = Vec3::new(sn.x * c, sn.y, sn.x * s);
                let (a0, a1) = (base + 2 * i, base + 2 * i + 1);
                let (b0, b1) = (base + 2 * i + 2, base + 2 * i + 3);
                m.push_triangle_facing(a0, b0, b1, facing);
                m.push_triangle_facing(a0, b1, a1, facing);
            }
        }
        m
    }

    /// Cylindre (ou cône si `r_top` = 0) centré sur l'origine, axe Y.
    pub fn cylinder(r_bottom: f32, r_top: f32, height: f32, segments: usize, color: Vec3) -> Mesh {
        let h = height * 0.5;
        let mut prof = vec![Vec2::new(0.0, -h), Vec2::new(r_bottom, -h), Vec2::new(r_top, h)];
        if r_top > 0.0 {
            prof.push(Vec2::new(0.0, h));
        }
        Mesh::lathe(&prof, segments, color)
    }

    /// Sphère UV lisse centrée.
    pub fn uv_sphere(r: f32, segments: usize, rings: usize, color: Vec3) -> Mesh {
        let mut m = Mesh::new();
        let (segments, rings) = (segments.max(3), rings.max(2));
        let row = segments as u32 + 1;
        for j in 0..=rings {
            let phi = j as f32 / rings as f32 * PI;
            for i in 0..=segments {
                let th = i as f32 / segments as f32 * TAU;
                let n = Vec3::new(phi.sin() * th.cos(), phi.cos(), phi.sin() * th.sin());
                m.push_vertex_uv(n * r, n, color, Vec2::new(th * r, phi * r));
            }
        }
        for j in 0..rings as u32 {
            for i in 0..segments as u32 {
                let (a, b) = (j * row + i, j * row + i + 1);
                let (c, d) = (a + row, b + row);
                let f = m.positions[a as usize] + m.positions[d as usize];
                m.push_triangle_facing(a, c, d, f);
                m.push_triangle_facing(a, d, b, f);
            }
        }
        m
    }

    /// Icosphère : sphère à triangles réguliers. `subdivisions` 0 ou 1 = très low poly.
    pub fn icosphere(r: f32, subdivisions: u32, color: Vec3) -> Mesh {
        let t = (1.0 + 5f32.sqrt()) / 2.0;
        let mut verts: Vec<Vec3> = [
            (-1.0, t, 0.0), (1.0, t, 0.0), (-1.0, -t, 0.0), (1.0, -t, 0.0),
            (0.0, -1.0, t), (0.0, 1.0, t), (0.0, -1.0, -t), (0.0, 1.0, -t),
            (t, 0.0, -1.0), (t, 0.0, 1.0), (-t, 0.0, -1.0), (-t, 0.0, 1.0),
        ]
        .iter()
        .map(|&(x, y, z)| Vec3::new(x, y, z).normalize())
        .collect();
        let mut faces: Vec<[u32; 3]> = vec![
            [0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11],
            [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8],
            [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9],
            [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1],
        ];
        for _ in 0..subdivisions {
            let mut cache: HashMap<(u32, u32), u32> = HashMap::new();
            let mut mid = |a: u32, b: u32, verts: &mut Vec<Vec3>| -> u32 {
                *cache.entry((a.min(b), a.max(b))).or_insert_with(|| {
                    verts.push(((verts[a as usize] + verts[b as usize]) * 0.5).normalize());
                    (verts.len() - 1) as u32
                })
            };
            let mut nf = Vec::with_capacity(faces.len() * 4);
            for [a, b, c] in faces {
                let ab = mid(a, b, &mut verts);
                let bc = mid(b, c, &mut verts);
                let ca = mid(c, a, &mut verts);
                nf.extend_from_slice(&[[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
            }
            faces = nf;
        }
        let mut m = Mesh::new();
        for v in &verts {
            m.push_vertex(*v * r, *v, color);
        }
        for [a, b, c] in faces {
            let f = verts[a as usize] + verts[b as usize] + verts[c as usize];
            m.push_triangle_facing(a, b, c, f);
        }
        m.uv_box()
    }

    /// Tore (anneau, donut) à plat dans le plan XZ.
    pub fn torus(major: f32, minor: f32, segments: usize, sides: usize, color: Vec3) -> Mesh {
        let mut m = Mesh::new();
        let (segments, sides) = (segments.max(3), sides.max(3));
        for i in 0..=segments {
            let th = i as f32 / segments as f32 * TAU;
            let dir = Vec3::new(th.cos(), 0.0, th.sin());
            for j in 0..=sides {
                let ph = j as f32 / sides as f32 * TAU;
                let n = dir * ph.cos() + Vec3::Y * ph.sin();
                m.push_vertex_uv(dir * major + n * minor, n, color, Vec2::new(th * major, ph * minor));
            }
        }
        let row = sides as u32 + 1;
        for i in 0..segments as u32 {
            for j in 0..sides as u32 {
                let q = [i * row + j, (i + 1) * row + j, (i + 1) * row + j + 1, i * row + j + 1];
                let f = q.iter().map(|&k| m.normals[k as usize]).sum::<Vec3>();
                m.push_triangle_facing(q[0], q[1], q[2], f);
                m.push_triangle_facing(q[0], q[2], q[3], f);
            }
        }
        m
    }

    /// Extrusion verticale d'un contour vu de dessus : `polygon` en (x, z),
    /// de y = 0 à y = `height`. Facettes plates (murs, socles, pièces mécaniques).
    pub fn extrude(polygon: &[Vec2], height: f32, color: Vec3) -> Mesh {
        let mut m = Mesh::new();
        let n = polygon.len();
        if n < 3 {
            return m;
        }
        let area: f32 = (0..n).map(|i| polygon[i].perp_dot(polygon[(i + 1) % n])).sum::<f32>() * 0.5;
        let s = area.signum();
        for i in 0..n {
            let (a, b) = (polygon[i], polygon[(i + 1) % n]);
            let e = b - a;
            let out = Vec3::new(e.y, 0.0, -e.x) * s;
            m.push_flat_quad(
                [Vec3::new(a.x, 0.0, a.y), Vec3::new(b.x, 0.0, b.y), Vec3::new(b.x, height, b.y), Vec3::new(a.x, height, a.y)],
                out,
                color,
            );
        }
        for [a, b, c] in triangulate(polygon) {
            let p = |k: usize, y: f32| Vec3::new(polygon[k].x, y, polygon[k].y);
            m.push_flat_triangle(p(a, height), p(b, height), p(c, height), Vec3::Y, color);
            m.push_flat_triangle(p(a, 0.0), p(b, 0.0), p(c, 0.0), -Vec3::Y, color);
        }
        m
    }
}

impl std::ops::Add<Mesh> for Mesh {
    type Output = Mesh;
    fn add(self, rhs: Mesh) -> Mesh {
        self.merged(&rhs)
    }
}

/// Triangulation d'un polygone simple (méthode des oreilles).
pub fn triangulate(poly: &[Vec2]) -> Vec<[usize; 3]> {
    let n = poly.len();
    if n < 3 {
        return vec![];
    }
    let area: f32 = (0..n).map(|i| poly[i].perp_dot(poly[(i + 1) % n])).sum();
    let mut idx: Vec<usize> = (0..n).collect();
    if area < 0.0 {
        idx.reverse();
    }
    let inside = |p: Vec2, a: Vec2, b: Vec2, c: Vec2| {
        (b - a).perp_dot(p - a) >= 0.0 && (c - b).perp_dot(p - b) >= 0.0 && (a - c).perp_dot(p - c) >= 0.0
    };
    let mut tris = Vec::new();
    while idx.len() > 3 {
        let m = idx.len();
        let mut found = false;
        for i in 0..m {
            let (ia, ib, ic) = (idx[(i + m - 1) % m], idx[i], idx[(i + 1) % m]);
            let (a, b, c) = (poly[ia], poly[ib], poly[ic]);
            if (b - a).perp_dot(c - b) <= 1e-9 {
                continue;
            }
            if idx.iter().any(|&j| j != ia && j != ib && j != ic && inside(poly[j], a, b, c)) {
                continue;
            }
            tris.push([ia, ib, ic]);
            idx.remove(i);
            found = true;
            break;
        }
        if !found {
            break;
        }
    }
    if idx.len() == 3 {
        tris.push([idx[0], idx[1], idx[2]]);
    }
    tris
}
