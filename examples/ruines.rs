//! Scène de comparaison « ruines » : terrain, rochers, colonnes cannelées brisées,
//! tambours tombés, arbre mort, marches. Même recette que `blender/ruines.py`.
use depht3d::prelude::*;

/// Hauteur du terrain (m) en (x, z).
fn sol(x: f32, z: f32) -> f32 {
    let p = vec3(x, 0.0, z);
    0.45 * fbm(p * 0.12, 5, 1) + 0.04 * fbm(p * 1.3, 4, 2) + 0.008 * fbm(p * 7.0, 3, 3)
}

/// Multiplie la distance pour garder l'algorithme stable sous fortes déformations.
fn prudent(s: Sdf, k: f32) -> Sdf {
    Sdf::new(move |p| {
        let (d, c) = s.eval(p);
        (d * k, c)
    })
}

fn rocher(rayons: Vec3, graine: u32, couleur: Vec3) -> Sdf {
    let s = ellipsoid(rayons, couleur).displace(move |p| {
        let gros = -0.2 * fbm(p * 0.7, 4, graine);
        let fissure = 0.07 * smoothstep(0.09, 0.0, fbm(p * 1.6, 3, graine + 7).abs());
        let strates = 0.012 * (p.y * 22.0 + 3.0 * fbm(p * 0.9, 2, graine + 3)).sin();
        let grain = 0.018 * fbm(p * 8.0, 3, graine + 11);
        gros + fissure + strates + grain
    });
    // Base aplatie, enfoncée dans le sol.
    prudent(s, 0.6).intersect(above(-rayons.y * 0.55, couleur))
}

/// Fût cannelé (20 cannelures), base en y = 0, cassé vers `h_casse`.
fn fut(r: f32, h_casse: f32, graine: u32, couleur: Vec3) -> Sdf {
    let s = Sdf::new(move |p| {
        let rr = vec2(p.x, p.z).length();
        let th = p.z.atan2(p.x);
        let s = (th / TAU * 20.0).fract() - 0.5;
        let cannelure = (0.25 - s * s).max(0.0).sqrt() * 2.0;
        let ry = r * (1.0 - 0.06 * (p.y / 4.0).clamp(0.0, 1.0)) - 0.035 * cannelure;
        let cote = rr - ry;
        let casse = h_casse + 0.3 * fbm(p * 1.3, 3, graine) + 0.05 * fbm(p * 5.0, 3, graine + 1);
        let haut = (p.y - casse) * 0.7;
        (cote.max(haut).max(-p.y) * 0.8, couleur)
    });
    s.displace(move |p| {
        0.008 * fbm(p * 9.0, 3, graine + 2) + 0.03 * smoothstep(0.35, 0.7, value_noise(p * 3.0, graine + 4))
    })
}

fn bloc(taille: Vec3, graine: u32, couleur: Vec3) -> Sdf {
    prudent(
        round_cuboid(taille, 0.04, couleur).displace(move |p| {
            0.01 * fbm(p * 6.0, 3, graine) + 0.12 * (fbm(p * 2.2, 3, graine + 5) - 0.3).max(0.0)
        }),
        0.8,
    )
}

/// Petit générateur pseudo-aléatoire déterministe.
struct Alea(u32);
impl Alea {
    fn f(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }
}

fn branches(a: Vec3, dir: Vec3, long: f32, r: f32, niveau: u32, al: &mut Alea, segs: &mut Vec<(Vec3, Vec3, f32, f32)>) {
    // Deux sous-segments légèrement courbés.
    let courbe = vec3(al.f() - 0.5, 0.0, al.f() - 0.5) * 0.35;
    let m = a + dir * long * 0.5 + courbe * long * 0.2;
    let d2 = (dir + courbe * 0.5).normalize();
    let b = m + d2 * long * 0.5;
    let rb = r * 0.62;
    segs.push((a, m, r, r * 0.82));
    segs.push((m, b, r * 0.82, rb));
    if niveau == 0 || rb < 0.03 {
        return;
    }
    let n = if niveau >= 3 { 2 } else { 2 + (al.f() * 1.6) as u32 };
    for i in 0..n {
        let az = (i as f32 + al.f() * 0.6) / n as f32 * TAU;
        let ecart = 0.45 + al.f() * 0.4;
        let perp = d2.cross(Vec3::Y).normalize_or(Vec3::X);
        let perp = Quat::from_axis_angle(d2, az) * perp;
        let nd = (d2 * ecart.cos() + perp * ecart.sin() + Vec3::Y * 0.15).normalize();
        branches(b, nd, long * (0.62 + al.f() * 0.15), rb, niveau - 1, al, segs);
    }
}

fn arbre_mort(couleur: Vec3) -> Sdf {
    let mut segs = Vec::new();
    let mut al = Alea(12);
    branches(vec3(0.0, -0.3, 0.0), vec3(0.08, 1.0, 0.05).normalize(), 2.6, 0.32, 4, &mut al, &mut segs);
    for i in 0..5 {
        let az = i as f32 / 5.0 * TAU + al.f() * 0.5;
        let fin = vec3(az.cos() * 1.3, -0.35, az.sin() * 1.3);
        segs.push((vec3(0.0, 0.35, 0.0), fin, 0.2, 0.04));
    }
    let mut s: Option<Sdf> = None;
    for (a, b, ra, rb) in segs {
        let c = tapered_capsule(a, b, ra, rb, couleur);
        s = Some(match s {
            None => c,
            Some(t) => t.smooth_union(c, 0.06),
        });
    }
    s.unwrap().displace(|p| 0.012 * fbm(vec3(p.x * 9.0, p.y * 1.5, p.z * 9.0), 3, 21))
}

fn main() {
    let pierre = hex(0x9a958c);
    let roche = hex(0x7d7a74);
    let ecorce = hex(0x4a3f36);
    let terre = hex(0x6b6152);
    let pose = |x: f32, z: f32| vec3(x, sol(x, z), z);

    let terrain = prudent(Sdf::new(move |p| (p.y - sol(p.x, p.z), terre)), 0.7)
        .intersect(cuboid(vec3(24.0, 4.0, 24.0), terre))
        .mesh_in(vec3(-12.1, -1.2, -12.1), vec3(12.1, 1.2, 12.1), 320);

    let mut m = Model::new("ruines").part("terrain", terrain);
    for (nom, x, z, r, g) in [
        ("rocher_a", -3.6, -1.2, vec3(1.3, 0.9, 1.0), 1),
        ("rocher_b", 4.2, -3.4, vec3(1.7, 1.2, 1.4), 2),
        ("rocher_c", -1.2, 2.6, vec3(0.55, 0.35, 0.45), 3),
    ] {
        let s = rocher(r, g, roche).rotate_y(g as f32 * 47.0);
        m = m.part(nom, s.mesh(170).translate(pose(x, z) + vec3(0.0, r.y * 0.3, 0.0)));
    }
    for (nom, x, z, h, g) in [("colonne_1", 1.6, -2.2, 3.4, 5), ("colonne_2", -1.4, -4.6, 1.3, 6)] {
        let base = pose(x, z);
        let socle = bloc(vec3(1.3, 0.45, 1.3), g, pierre).mesh(110).translate(base + vec3(0.0, 0.1, 0.0));
        let colonne = fut(0.42, h, g, pierre).mesh(if h > 2.0 { 260 } else { 150 }).translate(base + vec3(0.0, 0.32, 0.0));
        m = m.part(&format!("{nom}_socle"), socle).part(nom, colonne);
    }
    for (i, (x, z, rot)) in [(3.2, 0.3, 20.0), (4.3, 1.1, 75.0)].into_iter().enumerate() {
        let tambour = fut(0.42, 0.75, 30 + i as u32, pierre)
            .translate(vec3(0.0, -0.4, 0.0))
            .rotate_z(90.0)
            .rotate_y(rot)
            .mesh(110)
            .translate(pose(x, z) + vec3(0.0, 0.36, 0.0));
        m = m.part(&format!("tambour_{i}"), tambour);
    }
    m = m.part("arbre_mort", arbre_mort(ecorce).mesh(260).translate(pose(-5.0, -5.5)));
    for i in 0..3 {
        let z = -7.0 - i as f32 * 0.55;
        let marche = bloc(vec3(4.5 - i as f32 * 0.3, 0.3, 0.6), 40 + i, pierre)
            .mesh(160)
            .translate(pose(0.5, z) + vec3(0.0, 0.05 + i as f32 * 0.28, 0.0));
        m = m.part(&format!("marche_{i}"), marche);
    }
    // Cailloux éparpillés : 6 modèles réutilisés 260 fois.
    let modeles: Vec<Mesh> = (0..6)
        .map(|k| rocher(vec3(1.0, 0.55, 0.8 + 0.1 * (k % 3) as f32), 100 + k, roche).mesh(40).scale(Vec3::splat(0.12)))
        .collect();
    let mut cailloux = Mesh::new();
    let mut al = Alea(7);
    let mut n = 0;
    while n < 260 {
        let (x, z) = (al.f() * 22.0 - 11.0, al.f() * 20.0 - 11.0);
        if (x - 0.3).abs() < 0.6 && z > 3.0 {
            continue;
        }
        let k = (al.f() * 6.0) as usize % 6;
        let s = (0.3 + al.f() * 1.3).powf(1.5);
        let c = modeles[k].clone().scale(Vec3::splat(s)).rotate_y(al.f() * 360.0).translate(pose(x, z) + vec3(0.0, 0.02 * s, 0.0));
        cailloux.merge(&c);
        n += 1;
    }
    m = m.part("cailloux", cailloux);
    m.save();
}
