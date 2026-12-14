//! Vérifie que toutes les faces des primitives regardent vers l'extérieur
//! et que les normales de sommets vont dans le même sens que les faces.

use depht3d::prelude::*;

fn check_outward(name: &str, m: &Mesh, center: Vec3) {
    assert!(m.triangle_count() > 0, "{name}: maillage vide");
    let mut bad = 0;
    for t in m.indices.chunks_exact(3) {
        let [a, b, c] = [t[0] as usize, t[1] as usize, t[2] as usize];
        let (pa, pb, pc) = (m.positions[a], m.positions[b], m.positions[c]);
        let n = (pb - pa).cross(pc - pa);
        let centroid = (pa + pb + pc) / 3.0;
        if n.dot(centroid - center) < 0.0 {
            bad += 1;
        }
        let vn = m.normals[a] + m.normals[b] + m.normals[c];
        assert!(vn.dot(n) > 0.0, "{name}: normale de sommet opposée à la face");
    }
    assert_eq!(bad, 0, "{name}: {bad} faces tournées vers l'intérieur");
}

#[test]
fn primitives_point_outward() {
    let c = Vec3::ONE;
    check_outward("cuboid", &Mesh::cuboid(vec3(1.0, 2.0, 0.5), c), Vec3::ZERO);
    check_outward("uv_sphere", &Mesh::uv_sphere(1.0, 16, 8, c), Vec3::ZERO);
    check_outward("icosphere", &Mesh::icosphere(1.0, 2, c), Vec3::ZERO);
    check_outward("cylinder", &Mesh::cylinder(0.5, 0.3, 1.0, 12, c), Vec3::ZERO);
    check_outward("cone", &Mesh::cylinder(0.5, 0.0, 1.0, 12, c), Vec3::ZERO);
    let square = [vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0)];
    check_outward("extrude", &Mesh::extrude(&square, 1.0, c), vec3(0.0, 0.5, 0.0));
    let mut cw = square;
    cw.reverse();
    check_outward("extrude_cw", &Mesh::extrude(&cw, 1.0, c), vec3(0.0, 0.5, 0.0));
    check_outward("flat", &Mesh::icosphere(1.0, 1, c).flat(), Vec3::ZERO);
    check_outward("mirror", &Mesh::icosphere(1.0, 1, c).scale(vec3(-1.0, 1.0, 1.0)), Vec3::ZERO);
}

#[test]
fn sdf_mesh_points_outward() {
    let s = sphere(1.0, Vec3::ONE);
    let m = s.mesh(40);
    check_outward("sdf_sphere", &m, Vec3::ZERO);
    for p in &m.positions {
        assert!((p.length() - 1.0).abs() < 0.02, "sommet loin de la surface : {}", p.length());
    }
    let b = cuboid(vec3(1.0, 1.0, 1.0), Vec3::ONE);
    check_outward("sdf_box", &b.mesh(32), Vec3::ZERO);
}

#[test]
fn ear_clipping_concave() {
    // Forme en L : 6 sommets -> 4 triangles, aire totale = 3
    let l = [vec2(0.0, 0.0), vec2(2.0, 0.0), vec2(2.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 2.0), vec2(0.0, 2.0)];
    let tris = triangulate(&l);
    assert_eq!(tris.len(), 4);
    let area: f32 = tris
        .iter()
        .map(|t| ((l[t[1]] - l[t[0]]).perp_dot(l[t[2]] - l[t[0]]) * 0.5).abs())
        .sum();
    assert!((area - 3.0).abs() < 1e-4);
}
