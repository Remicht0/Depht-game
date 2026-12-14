//! Tests des UV, textures, squelette et animations.

use depht3d::anim::Channel;
use depht3d::prelude::*;

#[test]
fn every_primitive_has_uvs() {
    let c = Vec3::ONE;
    let meshes = [
        Mesh::cuboid(Vec3::ONE, c),
        Mesh::uv_sphere(1.0, 12, 6, c),
        Mesh::icosphere(1.0, 1, c),
        Mesh::cylinder(0.5, 0.3, 1.0, 8, c),
        Mesh::torus(1.0, 0.2, 12, 6, c),
        Mesh::plane(2.0, 2.0, c),
        sphere(1.0, c).mesh(24),
        Mesh::icosphere(1.0, 1, c).flat().uv_box(),
    ];
    for m in &meshes {
        assert_eq!(m.uvs.len(), m.positions.len());
        assert!(m.uvs.iter().all(|u| u.is_finite()));
    }
}

#[test]
fn planar_uv_is_world_scale_and_upright() {
    // Face avant (+Z) : u suit X, v descend quand Y monte (comme une image).
    let a = planar_uv(vec3(0.0, 0.0, 0.0), Vec3::Z);
    let b = planar_uv(vec3(1.0, 2.0, 0.0), Vec3::Z);
    assert!((b.x - a.x - 1.0).abs() < 1e-6);
    assert!((b.y - a.y + 2.0).abs() < 1e-6);
}

#[test]
fn tangents_are_unit_and_orthogonal() {
    let m = Mesh::cuboid(Vec3::ONE, Vec3::ONE);
    for (t, n) in m.tangents().iter().zip(&m.normals) {
        assert!((t.truncate().length() - 1.0).abs() < 1e-4);
        assert!(t.truncate().dot(*n).abs() < 1e-4);
        assert!(t.w == 1.0 || t.w == -1.0);
    }
}

#[test]
fn texture_tiles_seamlessly() {
    let set = bricks(hex(0xa4553a), hex(0xd8cfc0), 1);
    let t = &set.color;
    // Les bords opposés se raccordent : échantillonner juste avant 1 ≈ juste après 0.
    for i in 0..16 {
        let v = i as f32 / 16.0 + 0.01;
        let a = t.sample(vec2(0.9995, v), 0.0);
        let b = t.sample(vec2(-0.0005, v), 0.0);
        assert!((a - b).length() < 1e-4);
    }
}

#[test]
fn clip_interpolates_and_rejects_duplicates() {
    let c = Clip::new("test", 1.0).rotate("a", Vec3::Y, &[(0.0, 0.0), (1.0, 90.0)]).translate("a", &[(0.0, Vec3::ZERO), (1.0, Vec3::X)]);
    let rot = c.tracks.iter().find(|t| t.channel == Channel::Rotation).unwrap();
    let q = Quat::from_vec4(rot.eval(0.5));
    let expected = Quat::from_rotation_y(45f32.to_radians());
    assert!(q.angle_between(expected) < 1e-3);
    let tr = c.tracks.iter().find(|t| t.channel == Channel::Translation).unwrap();
    assert!((tr.eval(0.25).x - 0.25).abs() < 1e-5);
    let dup = std::panic::catch_unwind(|| Clip::new("x", 1.0).rotate("a", Vec3::Y, &[(0.0, 0.0)]).rotate("a", Vec3::X, &[(0.0, 0.0)]));
    assert!(dup.is_err());
}

fn little_rig() -> Model {
    Model::new("test")
        .bone("racine", None, vec3(0.0, 0.0, 0.0), vec3(0.0, 1.0, 0.0))
        .bone("haut", Some("racine"), vec3(0.0, 1.0, 0.0), vec3(0.0, 2.0, 0.0))
        .skinned_part("corps", capsule(Vec3::ZERO, vec3(0.0, 2.0, 0.0), 0.2, Vec3::ONE).mesh(32), &Material::default())
}

#[test]
fn skin_weights_are_normalized_and_rest_pose_is_unchanged() {
    let m = little_rig();
    let skins = m.compute_skins();
    let skin = skins.iter().flatten().next().unwrap();
    for w in &skin.weights {
        assert!((w.iter().sum::<f32>() - 1.0).abs() < 1e-5);
    }
    let rest = m.posed(&skins, None, 0.0);
    let orig = &m.nodes[m.index_of("corps").unwrap()].mesh.as_ref().unwrap().0;
    for (a, b) in rest[0].0.positions.iter().zip(&orig.positions) {
        assert!(a.distance(*b) < 1e-5);
    }
}

#[test]
fn skinned_bend_moves_only_the_upper_part() {
    let m = little_rig().animation(Clip::new("plie", 1.0).rotate("haut", Vec3::Z, &[(0.0, 90.0)]));
    let skins = m.compute_skins();
    let posed = m.posed(&skins, Some(&m.clips[0]), 0.0);
    let orig = &m.nodes[m.index_of("corps").unwrap()].mesh.as_ref().unwrap().0;
    for (p, o) in posed[0].0.positions.iter().zip(&orig.positions) {
        if o.y < 0.5 {
            assert!(p.distance(*o) < 1e-4, "le bas ne doit pas bouger");
        }
        if o.y > 1.8 {
            assert!(p.x < -0.4, "le haut doit être plié vers -X (rotation +90° autour de Z)");
        }
    }
}

#[test]
fn rigid_child_follows_parent() {
    let m = Model::new("t")
        .part("bras", Mesh::cuboid(vec3(0.1, 1.0, 0.1), Vec3::ONE).translate(vec3(0.0, -0.5, 0.0)))
        .part("main", Mesh::cuboid(Vec3::splat(0.1), Vec3::ONE).translate(vec3(0.0, -1.05, 0.0)))
        .attach("main", "bras", vec3(0.0, -1.0, 0.0))
        .animation(Clip::new("leve", 1.0).rotate("bras", Vec3::Z, &[(0.0, 180.0)]));
    let skins = m.compute_skins();
    let posed = m.posed(&skins, Some(&m.clips[0]), 0.0);
    let (mn, _) = posed[1].0.bounds();
    assert!(mn.y > 0.9, "la main doit être montée au-dessus de l'épaule : {mn}");
}
