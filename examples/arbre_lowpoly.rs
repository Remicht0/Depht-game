//! Exemple low poly (maillages) : un arbre, des rochers et un socle, en parties séparées.
//! Lancer : cargo run --release --example arbre_lowpoly

use depht3d::prelude::*;

fn main() {
    let ecorce = hex(0x6b4a2f);
    let verts = [hex(0x4f8f3a), hex(0x5fa544), hex(0x3f7a32)];
    let pierre = hex(0x8d9196);
    let herbe = hex(0x7bb661);
    let terre = hex(0x8a6240);

    // Socle : îlot à 9 côtés, plus large en haut, herbe dessus, terre sur les flancs.
    let socle = Mesh::cylinder(1.35, 1.7, 0.35, 9, terre)
        .translate(vec3(0.0, -0.175, 0.0))
        .flat()
        .paint_fn(move |_, n, c| if n.y > 0.9 { herbe } else { c });

    // Tronc : cône tronqué à 7 côtés, avec deux branches.
    let tronc = Mesh::cylinder(0.2, 0.11, 1.6, 7, ecorce).translate(vec3(0.0, 0.8, 0.0))
        + Mesh::cylinder(0.08, 0.04, 0.6, 5, ecorce).rotate_z(-50.0).translate(vec3(0.28, 1.15, 0.0))
        + Mesh::cylinder(0.07, 0.035, 0.5, 5, ecorce).rotate_x(45.0).translate(vec3(-0.05, 1.3, 0.22));
    let tronc = tronc.flat();

    // Feuillage : icosphères déformées, trois teintes.
    let touffes = [
        (vec3(0.0, 2.05, 0.0), 0.78),
        (vec3(0.5, 1.6, 0.1), 0.52),
        (vec3(-0.42, 1.68, -0.18), 0.55),
        (vec3(0.05, 1.62, 0.48), 0.46),
    ];
    let mut feuillage = Mesh::new();
    for (i, (pos, r)) in touffes.iter().enumerate() {
        let t = Mesh::icosphere(*r, 1, verts[i % 3])
            .scale(vec3(1.0, 0.85, 1.0))
            .jitter(r * 0.12, i as u32 + 1)
            .translate(*pos);
        feuillage.merge(&t);
    }
    let feuillage = feuillage.flat();

    // Rochers.
    let rochers = Mesh::icosphere(0.28, 1, pierre).scale(vec3(1.0, 0.65, 0.9)).jitter(0.05, 7)
        .translate(vec3(0.95, 0.08, 0.55))
        + Mesh::icosphere(0.17, 0, pierre).jitter(0.03, 8).translate(vec3(1.2, 0.05, 0.2))
        + Mesh::icosphere(0.22, 1, pierre).scale(vec3(1.2, 0.6, 1.0)).jitter(0.04, 9)
            .translate(vec3(-0.9, 0.06, 0.6));
    let rochers = rochers.flat();

    Model::new("arbre_lowpoly")
        .part("socle", socle)
        .part("tronc", tronc)
        .part("feuillage", feuillage)
        .part("rochers", rochers)
        .save();
}
