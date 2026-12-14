//! Exemple pièces articulées : un robot en plaques de métal, animé (marche + salut).
//! Chaque membre est une pièce rigide accrochée à son parent par une articulation.
//! Lancer : cargo run --release --example robot

use depht3d::prelude::*;

fn main() {
    let tole = Material::new("tole").textures(&metal_plate(hex(0xa9bccf), 1)).metallic(0.55).roughness(0.45);
    let sombre = Material::new("articulations").color(hex(0x3a3f47)).metallic(0.9).roughness(0.35);
    let yeux = Material::new("yeux").color(hex(0x103038)).emissive(hex(0x4ff2ff));
    let w = Vec3::ONE;

    // Pose de repos, debout, face à +Z. Les pièces sont placées en coordonnées du monde.
    let bassin = Mesh::cuboid(vec3(0.5, 0.2, 0.32), w).translate(vec3(0.0, 0.82, 0.0));
    let torse = Mesh::cuboid(vec3(0.72, 0.62, 0.42), w).translate(vec3(0.0, 1.27, 0.0))
        + Mesh::cuboid(vec3(0.5, 0.2, 0.36), w).translate(vec3(0.0, 0.98, 0.0));
    let tete = Mesh::cuboid(vec3(0.46, 0.36, 0.4), w).translate(vec3(0.0, 1.86, 0.0))
        + Mesh::cylinder(0.015, 0.015, 0.22, 6, w).translate(vec3(0.12, 2.12, 0.0));
    let oeil = |x: f32| Mesh::cuboid(vec3(0.11, 0.06, 0.03), w).translate(vec3(x, 1.89, 0.205));
    let cou = Mesh::cylinder(0.08, 0.08, 0.14, 10, w).translate(vec3(0.0, 1.64, 0.0));

    let bras = |s: f32| Mesh::cylinder(0.075, 0.065, 0.42, 10, w).translate(vec3(s * 0.47, 1.3, 0.0));
    let avant_bras = |s: f32| {
        Mesh::cylinder(0.065, 0.055, 0.38, 10, w).translate(vec3(s * 0.47, 0.88, 0.0))
            + Mesh::cuboid(vec3(0.1, 0.14, 0.14), w).translate(vec3(s * 0.47, 0.64, 0.0))
    };
    let cuisse = |s: f32| Mesh::cylinder(0.09, 0.08, 0.36, 10, w).translate(vec3(s * 0.15, 0.55, 0.0));
    let tibia = |s: f32| {
        Mesh::cylinder(0.08, 0.07, 0.34, 10, w).translate(vec3(s * 0.15, 0.2, 0.0))
            + Mesh::cuboid(vec3(0.17, 0.08, 0.3), w).translate(vec3(s * 0.15, 0.04, 0.05))
    };
    let rotule = |p: Vec3, r: f32| Mesh::uv_sphere(r, 12, 8, w).translate(p);

    let mut m = Model::new("robot")
        .part_mat("bassin", bassin, &tole)
        .part_mat("torse", torse, &tole)
        .part_mat("cou", cou, &sombre)
        .part_mat("tete", tete, &tole)
        .part_mat("yeux", oeil(-0.1) + oeil(0.1), &yeux)
        .pivot("bassin", vec3(0.0, 0.82, 0.0))
        .attach("torse", "bassin", vec3(0.0, 0.9, 0.0))
        .attach("cou", "torse", vec3(0.0, 1.58, 0.0))
        .attach("tete", "cou", vec3(0.0, 1.68, 0.0))
        .attach("yeux", "tete", vec3(0.0, 1.89, 0.2));

    // Côté gauche du robot = +X (il regarde +Z), droit = -X.
    for (c, s) in [("g", 1.0f32), ("d", -1.0)] {
        let epaule = vec3(s * 0.47, 1.52, 0.0);
        let coude = vec3(s * 0.47, 1.08, 0.0);
        let hanche = vec3(s * 0.15, 0.74, 0.0);
        let genou = vec3(s * 0.15, 0.37, 0.0);
        m = m
            .part_mat(&format!("bras_{c}"), bras(s) + rotule(epaule, 0.1), &tole)
            .part_mat(&format!("avant_bras_{c}"), avant_bras(s) + rotule(coude, 0.075), &tole)
            .part_mat(&format!("cuisse_{c}"), cuisse(s) + rotule(hanche, 0.1), &sombre)
            .part_mat(&format!("tibia_{c}"), tibia(s) + rotule(genou, 0.085), &tole)
            .attach(&format!("bras_{c}"), "torse", epaule)
            .attach(&format!("avant_bras_{c}"), &format!("bras_{c}"), coude)
            .attach(&format!("cuisse_{c}"), "bassin", hanche)
            .attach(&format!("tibia_{c}"), &format!("cuisse_{c}"), genou);
    }

    // Marche (1 s, boucle). Rotation X négative = vers l'avant.
    let sw = |t: f32| (t * TAU).sin();
    let marche = Clip::new("marche", 1.0)
        .rotate_fn("cuisse_g", Vec3::X, move |t| -28.0 * sw(t))
        .rotate_fn("cuisse_d", Vec3::X, move |t| 28.0 * sw(t))
        .rotate_fn("tibia_g", Vec3::X, move |t| 45.0 * (-(t * TAU).cos()).max(0.0) * (sw(t) > 0.0) as i32 as f32 + 8.0)
        .rotate_fn("tibia_d", Vec3::X, move |t| 45.0 * (-(t * TAU).cos()).max(0.0) * (sw(t) < 0.0) as i32 as f32 + 8.0)
        .rotate_fn("bras_g", Vec3::X, move |t| 24.0 * sw(t))
        .rotate_fn("bras_d", Vec3::X, move |t| -24.0 * sw(t))
        .rotate("avant_bras_g", Vec3::X, &[(0.0, -25.0)])
        .rotate("avant_bras_d", Vec3::X, &[(0.0, -25.0)])
        .translate_fn("bassin", |t| vec3(0.0, 0.03 * (t * 2.0 * TAU).cos(), 0.0))
        .rotate_fn("torse", Vec3::Y, move |t| 7.0 * sw(t))
        .rotate_fn("tete", Vec3::Y, move |t| -5.0 * sw(t));

    // Salut du bras droit (1,6 s).
    let salut = Clip::new("salut", 1.6)
        .rotate_euler_fn("bras_d", |t| {
            let lever = smoothstep(0.0, 0.3, t) * (1.0 - smoothstep(1.3, 1.6, t));
            vec3(0.0, 0.0, -150.0 * lever)
        })
        .rotate_fn("avant_bras_d", Vec3::Z, |t| {
            let actif = smoothstep(0.25, 0.4, t) * (1.0 - smoothstep(1.2, 1.4, t));
            actif * 30.0 * (t * 4.0 * TAU).sin()
        })
        .rotate_fn("tete", Vec3::Z, |t| 10.0 * smoothstep(0.2, 0.5, t) * (1.0 - smoothstep(1.2, 1.6, t)));

    m.animation(marche).animation(salut).save();
}
