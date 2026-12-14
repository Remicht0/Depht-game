//! Rendu logiciel (sans carte graphique) pour prévisualiser un modèle en PNG/GIF.
//! Gère couleurs de sommets, textures, normal maps, rugosité/métal et émission.
//! Les faces vues de dos apparaissent en MAGENTA (sauf matériau double face) : c'est le
//! signe de normales inversées ou d'un maillage ouvert.

use crate::color::{linear_to_srgb, srgb_to_linear};
use crate::material::Material;
use crate::mesh::Mesh;
use glam::{Mat4, Vec2, Vec3};
use image::{Rgb, RgbImage};

#[derive(Clone, Copy, Debug)]
pub struct View {
    pub name: &'static str,
    /// Direction depuis le centre du modèle vers la caméra.
    pub dir: Vec3,
    pub up: Vec3,
    pub ortho: bool,
}

impl View {
    pub const THREE_QUARTER: View = View { name: "3/4", dir: Vec3::new(0.85, 0.55, 1.0), up: Vec3::Y, ortho: false };
    pub const FRONT: View = View { name: "face", dir: Vec3::Z, up: Vec3::Y, ortho: true };
    pub const SIDE: View = View { name: "profil", dir: Vec3::X, up: Vec3::Y, ortho: true };
    pub const TOP: View = View { name: "dessus", dir: Vec3::Y, up: Vec3::NEG_Z, ortho: true };
    pub const BACK_THREE_QUARTER: View = View { name: "3/4 dos", dir: Vec3::new(-0.85, 0.45, -1.0), up: Vec3::Y, ortho: false };
}

/// Cadrage : boîte à montrer. Pour une animation, on réunit les boîtes de toutes les
/// images pour que la caméra ne bouge pas.
#[derive(Clone, Copy, Debug)]
pub struct Framing {
    pub min: Vec3,
    pub max: Vec3,
}

impl Framing {
    pub fn of(items: &[(Mesh, Material)]) -> Framing {
        let mut f = Framing { min: Vec3::splat(f32::INFINITY), max: Vec3::splat(f32::NEG_INFINITY) };
        for (m, _) in items {
            if m.positions.is_empty() {
                continue;
            }
            let (a, b) = m.bounds();
            f.min = f.min.min(a);
            f.max = f.max.max(b);
        }
        if !f.min.x.is_finite() {
            f = Framing { min: Vec3::ZERO, max: Vec3::ZERO };
        }
        f
    }

    pub fn union(self, o: Framing) -> Framing {
        Framing { min: self.min.min(o.min), max: self.max.max(o.max) }
    }
}

#[inline]
fn edge(a: Vec2, b: Vec2, p: Vec2) -> f32 {
    (p.x - a.x) * (b.y - a.y) - (p.y - a.y) * (b.x - a.x)
}

/// Rendu d'un maillage seul (matériau par défaut : couleurs de sommets).
pub fn render_mesh(mesh: &Mesh, view: &View, size: u32, wire: bool) -> RgbImage {
    render(&[(mesh.clone(), Material::default())], view, size, wire, None)
}

/// Rend une vue de plusieurs maillages (déjà placés dans le monde) avec leurs matériaux.
/// `wire` superpose les arêtes. `framing` fixe le cadrage (sinon : ajusté au contenu).
pub fn render(items: &[(Mesh, Material)], view: &View, size: u32, wire: bool, framing: Option<Framing>) -> RgbImage {
    let ss = 2u32;
    let (w, h) = (size * ss, size * ss);
    let (wf, hf) = (w as f32, h as f32);
    let fr = framing.unwrap_or_else(|| Framing::of(items));
    let center = (fr.min + fr.max) * 0.5;
    let radius = ((fr.max - fr.min).length() * 0.5).max(1e-3);
    let dir = view.dir.normalize();
    let dist = radius * 4.0;
    let eye = center + dir * dist;
    let view_m = Mat4::look_at_rh(eye, center, view.up);
    let proj = if view.ortho {
        let e = radius * 1.06;
        Mat4::orthographic_rh(-e, e, -e, e, 0.01, dist + radius * 2.0)
    } else {
        let fov = 2.0 * (radius * 1.06 / dist).asin();
        Mat4::perspective_rh(fov, 1.0, 0.01, dist + radius * 2.0)
    };
    let vp = proj * view_m;

    let fwd = (center - eye).normalize();
    let right = fwd.cross(view.up).normalize();
    let cam_up = right.cross(fwd);
    let key = (-right * 0.45 + cam_up * 0.75 - fwd * 0.5).normalize();
    let fill = (right * 0.6 + cam_up * 0.1 - fwd * 0.4).normalize();
    let vdir = -fwd;
    let sky = srgb_to_linear(Vec3::new(0.62, 0.66, 0.72));
    let ground = srgb_to_linear(Vec3::new(0.22, 0.2, 0.18));

    let mut color = vec![Vec3::ZERO; (w * h) as usize];
    for y in 0..h {
        let t = y as f32 / hf;
        let c = srgb_to_linear(Vec3::new(0.25, 0.27, 0.31).lerp(Vec3::new(0.12, 0.13, 0.15), t));
        color[(y * w) as usize..((y + 1) * w) as usize].fill(c);
    }
    let mut depth = vec![f32::INFINITY; (w * h) as usize];
    let backface_col = srgb_to_linear(Vec3::new(0.95, 0.1, 0.65));
    let depth_range = dist + radius * 2.0 - 0.01;
    let back_bias = radius * 2e-3;

    for (mesh, mat) in items {
        let has_uv = mesh.uvs.len() == mesh.positions.len();
        let mat_col = srgb_to_linear(mat.color);
        let emissive = srgb_to_linear(mat.emissive);
        let rough = mat.roughness.clamp(0.02, 1.0);
        let shin = (1.0 - rough).powi(3) * 400.0 + 4.0;
        let spec_norm = (shin + 8.0) / (8.0 * std::f32::consts::PI);
        for t in mesh.indices.chunks_exact(3) {
            let ids = [t[0] as usize, t[1] as usize, t[2] as usize];
            let p = ids.map(|i| mesh.positions[i]);
            let fnrm = (p[1] - p[0]).cross(p[2] - p[0]);
            if fnrm.length_squared() == 0.0 {
                continue;
            }
            let front = if view.ortho { fnrm.dot(dir) > 0.0 } else { fnrm.dot(eye - p[0]) > 0.0 };
            let clip = p.map(|q| vp * q.extend(1.0));
            if clip.iter().any(|c| c.w <= 1e-5) {
                continue;
            }
            let sx = clip.map(|c| Vec3::new((c.x / c.w * 0.5 + 0.5) * wf, (0.5 - c.y / c.w * 0.5) * hf, c.z / c.w));
            let s2 = sx.map(|s| Vec2::new(s.x, s.y));
            let area = edge(s2[0], s2[1], s2[2]);
            if area.abs() < 1e-9 {
                continue;
            }
            let x0 = s2.iter().map(|s| s.x).fold(f32::INFINITY, f32::min).floor().max(0.0) as u32;
            let x1 = s2.iter().map(|s| s.x).fold(f32::NEG_INFINITY, f32::max).ceil().min(wf - 1.0) as i64;
            let y0 = s2.iter().map(|s| s.y).fold(f32::INFINITY, f32::min).floor().max(0.0) as u32;
            let y1 = s2.iter().map(|s| s.y).fold(f32::NEG_INFINITY, f32::max).ceil().min(hf - 1.0) as i64;
            if x1 < 0 || y1 < 0 || x0 as i64 > x1 || y0 as i64 > y1 {
                continue;
            }
            let lens = [s2[1].distance(s2[2]), s2[2].distance(s2[0]), s2[0].distance(s2[1])];
            let iw = clip.map(|c| 1.0 / c.w);
            let face_n = fnrm.normalize();

            // Repère tangent du triangle (pour la normal map) et niveau de mipmap.
            let uv = if has_uv { ids.map(|i| mesh.uvs[i]) } else { [Vec2::ZERO; 3] };
            let (du1, du2) = (uv[1] - uv[0], uv[2] - uv[0]);
            let det = du1.x * du2.y - du2.x * du1.y;
            let (e1, e2) = (p[1] - p[0], p[2] - p[0]);
            let (dpdu, dpdv) = if det.abs() > 1e-12 {
                let r = 1.0 / det;
                ((e1 * du2.y - e2 * du1.y) * r, (e2 * du1.x - e1 * du2.x) * r)
            } else {
                (Vec3::ZERO, Vec3::ZERO)
            };
            let uv_area = det.abs() * 0.5;
            let scr_area = area.abs() * 0.5;
            let lod_for = |tw: u32, th: u32| 0.5 * ((uv_area * tw as f32 * th as f32) / scr_area.max(1e-6)).max(1e-9).log2();
            let lod_c = mat.texture.as_ref().map(|t| lod_for(t.width(), t.height())).unwrap_or(0.0);
            let lod_n = mat.normal_map.as_ref().map(|t| lod_for(t.width(), t.height())).unwrap_or(0.0);

            for y in y0..=y1 as u32 {
                for x in x0..=x1 as u32 {
                    let pp = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let e = [edge(s2[1], s2[2], pp), edge(s2[2], s2[0], pp), edge(s2[0], s2[1], pp)];
                    let b = [e[0] / area, e[1] / area, e[2] / area];
                    if b[0] < 0.0 || b[1] < 0.0 || b[2] < 0.0 {
                        continue;
                    }
                    let mut pc = [b[0] * iw[0], b[1] * iw[1], b[2] * iw[2]];
                    let s = pc[0] + pc[1] + pc[2];
                    // Profondeur linéaire (distance à la caméra), faces arrière légèrement
                    // reculées pour que les faces avant gagnent sur les arêtes communes.
                    let mut z = if view.ortho { (b[0] * sx[0].z + b[1] * sx[1].z + b[2] * sx[2].z) * depth_range } else { 1.0 / s };
                    if !front && !mat.double_sided {
                        z += back_bias;
                    }
                    let k = (y * w + x) as usize;
                    if z >= depth[k] {
                        continue;
                    }
                    depth[k] = z;
                    pc.iter_mut().for_each(|v| *v /= s);
                    let interp = |a: [Vec3; 3]| a[0] * pc[0] + a[1] * pc[1] + a[2] * pc[2];
                    let mut n = interp(ids.map(|i| mesh.normals[i])).normalize_or_zero();
                    if n == Vec3::ZERO {
                        n = face_n;
                    }
                    let uvp = uv[0] * pc[0] + uv[1] * pc[1] + uv[2] * pc[2];
                    let mut albedo = srgb_to_linear(interp(ids.map(|i| mesh.colors[i]))) * mat_col;
                    if let Some(tex) = &mat.texture {
                        albedo *= tex.sample(uvp, lod_c);
                    }
                    let mut metallic = mat.metallic;
                    if !front {
                        n = -n;
                        if !mat.double_sided {
                            albedo = backface_col;
                            metallic = 0.0;
                        }
                    }
                    if let (Some(nm), true) = (&mat.normal_map, front || mat.double_sided) {
                        if dpdu != Vec3::ZERO {
                            let t_ = (dpdu - n * n.dot(dpdu)).normalize_or_zero();
                            let b_ = (-dpdv - n * n.dot(-dpdv)).normalize_or_zero();
                            let s = nm.sample(uvp, lod_n) * 2.0 - Vec3::ONE;
                            let s = Vec3::new(s.x * mat.normal_strength, s.y * mat.normal_strength, s.z);
                            let nn = (t_ * s.x + b_ * s.y + n * s.z).normalize_or_zero();
                            if nn != Vec3::ZERO {
                                n = nn;
                            }
                        }
                    }
                    let diffuse_col = albedo * (1.0 - metallic);
                    let spec_col = Vec3::splat(0.04).lerp(albedo, metallic);
                    let hemi = 0.18 + 0.17 * (n.y * 0.5 + 0.5);
                    let nk = n.dot(key).max(0.0);
                    let diff = nk * 0.85 + n.dot(fill).max(0.0) * 0.22;
                    let hv = (key + vdir).normalize();
                    let spec = n.dot(hv).max(0.0).powf(shin) * spec_norm * nk * 0.85;
                    let refl = (n * 2.0 * n.dot(vdir) - vdir).normalize_or_zero();
                    let env = ground.lerp(sky, (refl.y * 0.5 + 0.5).clamp(0.0, 1.0)) * (1.0 - rough * 0.7);
                    let rim = (1.0 - n.dot(vdir).max(0.0)).powi(3) * 0.12;
                    let mut c = diffuse_col * (hemi + diff)
                        + spec_col * (spec.min(20.0) + env * (0.25 + 0.75 * metallic))
                        + emissive
                        + Vec3::splat(rim * (1.0 - metallic * 0.5));
                    if wire {
                        let dmin = (0..3).map(|i| e[i].abs() / lens[i].max(1e-6)).fold(f32::INFINITY, f32::min);
                        if dmin < 1.1 * ss as f32 {
                            c = c * 0.25 + Vec3::splat(0.004);
                        }
                    }
                    color[k] = c;
                }
            }
        }
    }

    // Réduction (anticrénelage) + conversion sRGB
    let mut img = RgbImage::new(size, size);
    for y in 0..size {
        for x in 0..size {
            let mut acc = Vec3::ZERO;
            for dy in 0..ss {
                for dx in 0..ss {
                    acc += color[((y * ss + dy) * w + x * ss + dx) as usize];
                }
            }
            let c = linear_to_srgb(acc / (ss * ss) as f32) * 255.0;
            img.put_pixel(x, y, Rgb([c.x as u8, c.y as u8, c.z as u8]));
        }
    }

    // Repère d'axes : X rouge, Y vert, Z bleu
    let origin = Vec2::new(26.0, size as f32 - 26.0);
    let mut axes = [(Vec3::X, [230u8, 70, 70]), (Vec3::Y, [90, 210, 90]), (Vec3::Z, [80, 140, 255])]
        .map(|(a, col)| (view_m.transform_vector3(a), col));
    axes.sort_by(|a, b| a.0.z.partial_cmp(&b.0.z).unwrap());
    for (a, col) in axes {
        let end = origin + Vec2::new(a.x, -a.y) * 18.0;
        draw_line(&mut img, origin, end, Rgb(col));
    }
    img
}

fn draw_line(img: &mut RgbImage, a: Vec2, b: Vec2, c: Rgb<u8>) {
    let steps = (a.distance(b) * 2.0).ceil().max(1.0) as i32;
    for i in 0..=steps {
        let p = a.lerp(b, i as f32 / steps as f32);
        for (ox, oy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let (x, y) = (p.x as i32 + ox, p.y as i32 + oy);
            if x >= 0 && y >= 0 && (x as u32) < img.width() && (y as u32) < img.height() {
                img.put_pixel(x as u32, y as u32, c);
            }
        }
    }
}

/// Planche 2×2 : [3/4 perspective | face] / [profil | dessus]. Les vues face/profil/dessus
/// sont orthographiques et à la même échelle (proportions exactes).
pub fn sheet(items: &[(Mesh, Material)], size: u32) -> RgbImage {
    let gap = 4;
    let views = [View::THREE_QUARTER, View::FRONT, View::SIDE, View::TOP];
    let mut out = RgbImage::from_pixel(size * 2 + gap, size * 2 + gap, Rgb([20, 20, 22]));
    for (i, v) in views.iter().enumerate() {
        let img = render(items, v, size, false, None);
        let (ox, oy) = ((i as u32 % 2) * (size + gap), (i as u32 / 2) * (size + gap));
        image::imageops::overlay(&mut out, &img, ox as i64, oy as i64);
    }
    out
}
