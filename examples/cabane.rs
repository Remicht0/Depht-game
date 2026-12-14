use depht3d::prelude::*;

fn main() {
    let briques = bricks(hex(0xa4553a), hex(0xd8d0c0), 1);
    let mur = Material::new("mur").textures(&briques).roughness(0.9);
    let porte_mat = Material::new("bois").textures(&planks(hex(0x8a5a32), 2));

    Model::new("cabane")
        .part_mat("murs", Mesh::cuboid(vec3(3.0, 2.2, 2.0), hex(0xffffff)).translate(vec3(0.0, 1.1, 0.0)), &mur)
        .part_mat("porte", Mesh::cuboid(vec3(0.8, 1.8, 0.06), hex(0xffffff)).translate(vec3(0.4, 0.9, 1.03)), &porte_mat)
        .attach("porte", "murs", vec3(0.0, 0.0, 1.03)) // charnière
        .animation(Clip::new("ouvrir", 2.0).rotate("porte", Vec3::Y, &[(0.0, 0.0), (1.0, -100.0), (2.0, 0.0)]))
        .save();
}
