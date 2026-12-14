//! Exemple textures + pièce animée : une maison (briques, tuiles, bois, pavés, herbe),
//! fenêtres lumineuses et une porte qui s'ouvre.
//! Lancer : cargo run --release --example maison

use depht3d::prelude::*;
use glam::Mat4;

fn main() {
    // Matériaux
    let brique = Material::new("brique").textures(&bricks(hex(0xa4553a), hex(0xd8cfc0), 1)).roughness(0.9);
    let tuile = Material::new("tuile").textures(&shingles(hex(0x8b3a2e), 2)).roughness(0.8);
    let bois = Material::new("bois").textures(&planks(hex(0x8a5a33), 3)).roughness(0.75);
    let herbe = Material::new("herbe").textures(&grass(hex(0x5b8f3a), 4));
    let pave = Material::new("pave").textures(&cobblestone(hex(0x9a958c), hex(0x4a4640), 5));
    let vitre = Material::new("vitre").color(hex(0x2a3440)).emissive(hex(0xffc46b) * 0.85).roughness(0.1);
    let laiton = Material::new("laiton").color(hex(0xd4a849)).metallic(1.0).roughness(0.3);
    let blanc = Vec3::ONE;

    // Murs : 3 m (X) × 2,4 m (Z) × 2,2 m de haut.
    let (lx, lz, h) = (1.5, 1.2, 2.2);
    let murs = Mesh::extrude(&[vec2(-lx, -lz), vec2(lx, -lz), vec2(lx, lz), vec2(-lx, lz)], h, blanc);

    // Pignons (triangles de briques sous le toit), faîtage selon X.
    let rot = Mat4::from_cols(Vec3::Z.extend(0.0), Vec3::X.extend(0.0), Vec3::Y.extend(0.0), glam::Vec4::W);
    let pignons = Mesh::extrude(&[vec2(-lz, 0.0), vec2(lz, 0.0), vec2(0.0, 1.0)], 2.0 * lx, blanc)
        .transform(rot)
        .translate(vec3(-lx, h, 0.0))
        .uv_box();

    // Toit : deux pans (plaques fines) inclinés, avec débord.
    let (run, rise) = (1.48f32, 1.18f32);
    let ang = (rise / run).atan().to_degrees();
    let len = (run * run + rise * rise).sqrt() + 0.04;
    let pan = || Mesh::cuboid(vec3(2.0 * lx + 0.4, 0.08, len), blanc);
    let y_mid = h - 0.12 + rise / 2.0 + 0.04;
    let toit = pan().rotate_x(ang).translate(vec3(0.0, y_mid, run / 2.0))
        + pan().rotate_x(-ang).translate(vec3(0.0, y_mid, -run / 2.0));

    // Cheminée, porte, fenêtres, chemin, sol.
    let cheminee = Mesh::cuboid(vec3(0.36, 1.1, 0.36), blanc).translate(vec3(0.85, h + 1.0, -0.55));
    let porte = Mesh::cuboid(vec3(0.8, 1.5, 0.06), blanc).translate(vec3(0.0, 0.75, lz + 0.03));
    let poignee = Mesh::uv_sphere(0.04, 12, 8, blanc).translate(vec3(0.3, 0.78, lz + 0.09));
    let cadre = |x: f32| Mesh::cuboid(vec3(0.68, 0.68, 0.05), hex(0x6b4a30)).translate(vec3(x, 1.35, lz + 0.02));
    let carreau = |x: f32| Mesh::cuboid(vec3(0.52, 0.52, 0.06), blanc).translate(vec3(x, 1.35, lz + 0.03));
    let cadres = cadre(-0.95) + cadre(0.95)
        + cadre(0.0).rotate_y(90.0).translate(vec3(lx - lz, 0.0, -lz))
        + cadre(0.0).rotate_y(-90.0).translate(vec3(-lx + lz, 0.0, -lz));
    let carreaux = carreau(-0.95) + carreau(0.95)
        + carreau(0.0).rotate_y(90.0).translate(vec3(lx - lz, 0.0, -lz))
        + carreau(0.0).rotate_y(-90.0).translate(vec3(-lx + lz, 0.0, -lz));
    let chemin = Mesh::plane(0.9, 1.8, blanc).translate(vec3(0.0, 0.006, lz + 0.9));
    let sol = Mesh::plane(7.0, 7.0, blanc);

    let ouverture = Clip::new("porte", 3.0).rotate("porte", Vec3::Y, &[(0.0, 0.0), (0.9, -100.0), (2.1, -100.0), (3.0, 0.0)]);

    Model::new("maison")
        .part_mat("sol", sol, &herbe)
        .part_mat("chemin", chemin, &pave)
        .part_mat("murs", murs, &brique)
        .part_mat("pignons", pignons, &brique)
        .part_mat("cheminee", cheminee, &brique)
        .part_mat("toit", toit, &tuile)
        .part_mat("cadres", cadres, &bois)
        .part_mat("fenetres", carreaux, &vitre)
        .part_mat("porte", porte, &bois)
        .part_mat("poignee", poignee, &laiton)
        .attach("porte", "murs", vec3(-0.4, 0.0, lz + 0.03))
        .attach("poignee", "porte", vec3(0.3, 0.78, lz + 0.09))
        .animation(ouverture)
        .save();
}
