//! Export glTF binaire (.glb) : lisible par Three.js, Godot, Unity, Unreal, Blender…
//! Chaque « partie » devient un nœud séparé (animable indépendamment dans le jeu).

use crate::mesh::Mesh;
use crate::color::srgb_to_linear;
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;

fn push_view(bin: &mut Vec<u8>, views: &mut Vec<Value>, data: &[u8], target: u32) -> usize {
    while bin.len() % 4 != 0 {
        bin.push(0);
    }
    let off = bin.len();
    bin.extend_from_slice(data);
    views.push(json!({ "buffer": 0, "byteOffset": off, "byteLength": data.len(), "target": target }));
    views.len() - 1
}

fn vec3_bytes(v: impl Iterator<Item = glam::Vec3>) -> Vec<u8> {
    let mut out = Vec::new();
    for p in v {
        for c in p.to_array() {
            out.extend_from_slice(&c.to_le_bytes());
        }
    }
    out
}

pub fn write_glb(path: &Path, parts: &[(String, Mesh)]) -> std::io::Result<()> {
    let mut bin = Vec::new();
    let mut views = Vec::new();
    let mut accessors = Vec::new();
    let mut meshes = Vec::new();
    let mut nodes = Vec::new();

    for (name, m) in parts {
        if m.triangle_count() == 0 {
            continue;
        }
        let (mn, mx) = m.bounds();
        let count = m.vertex_count();

        let v = push_view(&mut bin, &mut views, &vec3_bytes(m.positions.iter().copied()), 34962);
        accessors.push(json!({ "bufferView": v, "componentType": 5126, "count": count, "type": "VEC3",
                               "min": mn.to_array(), "max": mx.to_array() }));
        let a_pos = accessors.len() - 1;

        let normals = m.normals.iter().map(|n| {
            let n = n.normalize_or_zero();
            if n == glam::Vec3::ZERO { glam::Vec3::Y } else { n }
        });
        let v = push_view(&mut bin, &mut views, &vec3_bytes(normals), 34962);
        accessors.push(json!({ "bufferView": v, "componentType": 5126, "count": count, "type": "VEC3" }));
        let a_nor = accessors.len() - 1;

        let colors = m.colors.iter().map(|c| srgb_to_linear(c.clamp(glam::Vec3::ZERO, glam::Vec3::ONE)));
        let v = push_view(&mut bin, &mut views, &vec3_bytes(colors), 34962);
        accessors.push(json!({ "bufferView": v, "componentType": 5126, "count": count, "type": "VEC3" }));
        let a_col = accessors.len() - 1;

        let idx: Vec<u8> = m.indices.iter().flat_map(|i| i.to_le_bytes()).collect();
        let v = push_view(&mut bin, &mut views, &idx, 34963);
        accessors.push(json!({ "bufferView": v, "componentType": 5125, "count": m.indices.len(), "type": "SCALAR" }));
        let a_idx = accessors.len() - 1;

        meshes.push(json!({ "name": name, "primitives": [{
            "attributes": { "POSITION": a_pos, "NORMAL": a_nor, "COLOR_0": a_col },
            "indices": a_idx, "material": 0, "mode": 4 }] }));
        nodes.push(json!({ "name": name, "mesh": meshes.len() - 1 }));
    }
    while bin.len() % 4 != 0 {
        bin.push(0);
    }

    let doc = json!({
        "asset": { "version": "2.0", "generator": "depht3d" },
        "scene": 0,
        "scenes": [{ "nodes": (0..nodes.len()).collect::<Vec<_>>() }],
        "nodes": nodes,
        "meshes": meshes,
        "materials": [{ "name": "couleurs_sommets",
            "pbrMetallicRoughness": { "baseColorFactor": [1.0, 1.0, 1.0, 1.0], "metallicFactor": 0.0, "roughnessFactor": 0.85 } }],
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{ "byteLength": bin.len() }],
    });
    let mut js = serde_json::to_vec(&doc).expect("json");
    while js.len() % 4 != 0 {
        js.push(b' ');
    }

    let total = 12 + 8 + js.len() + 8 + bin.len();
    let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
    f.write_all(&0x4654_6C67u32.to_le_bytes())?;
    f.write_all(&2u32.to_le_bytes())?;
    f.write_all(&(total as u32).to_le_bytes())?;
    f.write_all(&(js.len() as u32).to_le_bytes())?;
    f.write_all(&0x4E4F_534Au32.to_le_bytes())?;
    f.write_all(&js)?;
    f.write_all(&(bin.len() as u32).to_le_bytes())?;
    f.write_all(&0x004E_4942u32.to_le_bytes())?;
    f.write_all(&bin)?;
    f.flush()
}
