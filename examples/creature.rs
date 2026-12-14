//! Exemple squelette : une petite créature organique (SDF) dont le corps se déforme
//! en douceur grâce aux os (poids automatiques). Animations : marche et coucou.
//! Lancer : cargo run --release --example creature

use depht3d::prelude::*;

fn main() {
    let peau = hex(0x6fae4f);
    let ventre = hex(0xd7e6a6);
    let blanc = hex(0xf6f3ea);
    let noir = hex(0x1b1b1f);

    // --- Corps (moitié X > 0 puis symétrie), pose de repos en « A » ---
    let corps = ellipsoid(vec3(0.3, 0.36, 0.26), peau).translate(vec3(0.0, 0.8, 0.0))
        .paint_fn(move |p, c| {
            let d = ((p.x / 0.2).powi(2) + ((p.y - 0.76) / 0.26).powi(2)).sqrt();
            if p.z > 0.12 && d < 1.0 { ventre } else { c }
        });
    let tete = sphere(0.27, peau).translate(vec3(0.0, 1.32, 0.02));
    let oreille = tapered_capsule(vec3(0.17, 1.45, 0.0), vec3(0.34, 1.66, -0.04), 0.07, 0.025, peau);
    let bras = tapered_capsule(vec3(0.24, 0.98, 0.0), vec3(0.42, 0.76, 0.02), 0.075, 0.06, peau)
        .smooth_union(tapered_capsule(vec3(0.42, 0.76, 0.02), vec3(0.56, 0.56, 0.06), 0.06, 0.05, peau), 0.03)
        .smooth_union(sphere(0.075, peau).translate(vec3(0.58, 0.52, 0.07)), 0.03);
    let jambe = capsule(vec3(0.14, 0.55, 0.0), vec3(0.15, 0.3, 0.01), 0.09, peau)
        .smooth_union(capsule(vec3(0.15, 0.3, 0.01), vec3(0.15, 0.1, 0.0), 0.08, peau), 0.03)
        .smooth_union(ellipsoid(vec3(0.1, 0.06, 0.15), peau).translate(vec3(0.15, 0.06, 0.05)), 0.04);
    let oeil = sphere(0.075, blanc).translate(vec3(0.1, 1.37, 0.22))
        .union(sphere(0.035, noir).translate(vec3(0.11, 1.38, 0.285)));
    let moitie = oreille.smooth_union(bras, 0.04).smooth_union(jambe, 0.05).union(oeil);
    let sdf = corps
        .smooth_union(tete, 0.1)
        .smooth_union(moitie.mirror_x(), 0.06)
        .subtract(capsule(vec3(-0.07, 1.22, 0.3), vec3(0.07, 1.22, 0.3), 0.025, noir)); // bouche
    let mesh = sdf.mesh(130);

    let mat = Material::new("peau").textures(&mottled(hex(0xd9d9d9), hex(0xffffff), 10, 3)).roughness(0.6);

    // --- Squelette : (tête de l'os = articulation, queue = bout) ---
    let mut m = Model::new("creature")
        .bone("bassin", None, vec3(0.0, 0.62, 0.0), vec3(0.0, 0.85, 0.0))
        .bone("torse", Some("bassin"), vec3(0.0, 0.85, 0.0), vec3(0.0, 1.1, 0.0))
        .bone("tete", Some("torse"), vec3(0.0, 1.1, 0.0), vec3(0.0, 1.55, 0.0));
    for (c, s) in [("g", 1.0f32), ("d", -1.0)] {
        m = m
            .bone(&format!("oreille_{c}"), Some("tete"), vec3(s * 0.17, 1.45, 0.0), vec3(s * 0.34, 1.66, -0.04))
            .bone(&format!("bras_{c}"), Some("torse"), vec3(s * 0.24, 0.98, 0.0), vec3(s * 0.42, 0.76, 0.02))
            .bone(&format!("avant_bras_{c}"), Some(&format!("bras_{c}")), vec3(s * 0.42, 0.76, 0.02), vec3(s * 0.58, 0.52, 0.07))
            .bone(&format!("cuisse_{c}"), Some("bassin"), vec3(s * 0.145, 0.55, 0.0), vec3(s * 0.15, 0.3, 0.01))
            .bone(&format!("tibia_{c}"), Some(&format!("cuisse_{c}")), vec3(s * 0.15, 0.3, 0.01), vec3(s * 0.15, 0.08, 0.06));
    }
    m = m.skinned_part("corps", mesh, &mat);

    // --- Marche (0,8 s, boucle) ---
    let sw = |t: f32| (t / 0.8 * TAU).sin();
    let cw = |t: f32| (t / 0.8 * TAU).cos();
    let marche = Clip::new("marche", 0.8)
        .rotate_fn("cuisse_g", Vec3::X, move |t| -30.0 * sw(t))
        .rotate_fn("cuisse_d", Vec3::X, move |t| 30.0 * sw(t))
        .rotate_fn("tibia_g", Vec3::X, move |t| 40.0 * (-cw(t)).max(0.0) * (sw(t) > 0.0) as i32 as f32 + 5.0)
        .rotate_fn("tibia_d", Vec3::X, move |t| 40.0 * (-cw(t)).max(0.0) * (sw(t) < 0.0) as i32 as f32 + 5.0)
        .rotate_fn("bras_g", Vec3::X, move |t| 25.0 * sw(t))
        .rotate_fn("bras_d", Vec3::X, move |t| -25.0 * sw(t))
        .translate_fn("bassin", move |t| vec3(0.0, 0.025 * (t / 0.8 * 2.0 * TAU).cos(), 0.0))
        .rotate_fn("torse", Vec3::Z, move |t| 4.0 * sw(t))
        .rotate_fn("tete", Vec3::Z, move |t| -3.0 * sw(t))
        .rotate_fn("oreille_g", Vec3::Z, move |t| 10.0 * (t / 0.8 * 2.0 * TAU).sin())
        .rotate_fn("oreille_d", Vec3::Z, move |t| -10.0 * (t / 0.8 * 2.0 * TAU).sin());

    // --- Coucou : lève le bras gauche et l'agite (1,6 s) ---
    let coucou = Clip::new("coucou", 1.6)
        .rotate_fn("bras_g", Vec3::Z, |t| 115.0 * smoothstep(0.0, 0.35, t) * (1.0 - smoothstep(1.25, 1.6, t)))
        .rotate_fn("avant_bras_g", Vec3::Z, |t| {
            let a = smoothstep(0.3, 0.45, t) * (1.0 - smoothstep(1.15, 1.35, t));
            20.0 * a + a * 28.0 * (t * 3.0 * TAU).sin()
        })
        .rotate_fn("tete", Vec3::Z, |t| -12.0 * smoothstep(0.2, 0.5, t) * (1.0 - smoothstep(1.2, 1.6, t)))
        .rotate_fn("oreille_g", Vec3::Z, |t| 15.0 * (t * 2.0 * TAU).sin() * smoothstep(0.2, 0.5, t) * (1.0 - smoothstep(1.2, 1.6, t)));

    m.animation(marche).animation(coucou).save();
}
