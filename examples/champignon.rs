//! Exemple organique (SDF) : deux champignons sur un îlot d'herbe avec un rocher.
//! Lancer : cargo run --release --example champignon

use depht3d::prelude::*;

/// Un champignon dont le pied est posé en y = 0. `s` = échelle.
fn champignon(s: f32, seed: u32) -> Sdf {
    let rouge = hex(0xd6352b);
    let creme = hex(0xf2e8d2);
    let dessous = hex(0xe3cfa8);

    // Pied : cône légèrement évasé à la base, avec un renflement.
    let pied = cone(0.26, 0.19, 1.0, creme)
        .translate(vec3(0.0, 0.5, 0.0))
        .smooth_union(ellipsoid(vec3(0.33, 0.16, 0.33), creme).translate(vec3(0.0, 0.08, 0.0)), 0.12);

    // Chapeau : ellipsoïde coupé à plat dessous (le dessous prend la couleur « dessous »).
    let chapeau = ellipsoid(vec3(0.92, 0.62, 0.92), rouge)
        .translate(vec3(0.0, 0.92, 0.0))
        .smooth_intersect(above(1.0, dessous), 0.05)
        .smooth_subtract(ellipsoid(vec3(0.55, 0.12, 0.55), dessous).translate(vec3(0.0, 0.98, 0.0)), 0.06);

    // Points blancs : petites sphères posées à la surface du chapeau (spirale dorée).
    let mut taches = sphere(0.0001, creme).translate(Vec3::Y * 100.0);
    let n = 14;
    for i in 0..n {
        let t = (i as f32 + 0.5) / n as f32;
        let elev = (1.0 - t * 0.72).acos(); // de proche du sommet vers le bord
        let az = i as f32 * 2.399_963 + seed as f32;
        let dir = vec3(elev.sin() * az.cos(), elev.cos(), elev.sin() * az.sin());
        let surf = vec3(0.92, 0.62, 0.92) * dir + vec3(0.0, 0.92, 0.0);
        if surf.y < 1.12 {
            continue;
        }
        let r = 0.07 + 0.05 * hash3(i as i32, 3, 7, seed);
        taches = taches.union(ellipsoid(vec3(r, r * 0.55, r), creme).translate(surf));
    }
    let chapeau = chapeau.smooth_union(taches, 0.03);

    pied.smooth_union(chapeau, 0.04).scale(s)
}

fn main() {
    let herbe = hex(0x5d9c3f);
    let terre = hex(0x7a5536);
    let pierre = hex(0x8b8f94);

    // Îlot : disque de terre avec une couche d'herbe bosselée dessus.
    let ilot = cylinder(1.55, 0.36, terre)
        .round(0.05)
        .translate(vec3(0.0, -0.23, 0.0))
        .displace(|p| fbm(p * 2.2, 3, 5) * 0.05)
        .paint_fn(move |p, c| if p.y > -0.06 { herbe * (0.9 + 0.2 * fbm(p * 4.0, 2, 9)) } else { c });

    // Rocher : sphère aplatie déformée par du bruit.
    let rocher = ellipsoid(vec3(0.32, 0.22, 0.28), pierre)
        .displace(|p| fbm(p * 5.0, 3, 21) * 0.06)
        .paint_fn(|p, c| c * (0.85 + 0.25 * fbm(p * 8.0, 2, 4)))
        .translate(vec3(-0.75, 0.0, 0.55));

    let scene = ilot
        .smooth_union(champignon(1.0, 0), 0.08)
        .smooth_union(champignon(0.55, 3).rotate_y(40.0).translate(vec3(0.72, 0.0, 0.35)), 0.06)
        .smooth_union(rocher, 0.06);

    Model::new("champignon").part("ilot", scene.mesh(150)).save();
}
