//! Export glTF binaire (.glb) : lisible par Three.js, Godot, Unity, Unreal, Blender…
//! Contient maillages, matériaux PBR, textures (PNG intégrés), hiérarchie de nœuds,
//! squelette (skin) et animations.

use crate::anim::Channel;
use crate::color::srgb_to_linear;
use crate::material::Material;
use crate::model::{Model, Skin};
use crate::texture::Texture;
use glam::{Mat4, Vec3};
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;
use std::sync::Arc;

#[derive(Default)]
struct Ctx {
    bin: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
    images: Vec<Value>,
    textures: Vec<Value>,
    tex_ptrs: Vec<*const Texture>,
    materials: Vec<Value>,
    mat_names: Vec<String>,
}

fn f32_bytes(it: impl IntoIterator<Item = f32>) -> Vec<u8> {
    it.into_iter().flat_map(|f| f.to_le_bytes()).collect()
}

impl Ctx {
    fn view(&mut self, data: &[u8], target: Option<u32>) -> usize {
        while self.bin.len() % 4 != 0 {
            self.bin.push(0);
        }
        let off = self.bin.len();
        self.bin.extend_from_slice(data);
        let mut v = json!({ "buffer": 0, "byteOffset": off, "byteLength": data.len() });
        if let Some(t) = target {
            v["target"] = json!(t);
        }
        self.views.push(v);
        self.views.len() - 1
    }

    fn accessor(&mut self, data: &[u8], target: Option<u32>, comp: u32, count: usize, ty: &str, minmax: Option<(Vec<f32>, Vec<f32>)>) -> usize {
        let v = self.view(data, target);
        let mut a = json!({ "bufferView": v, "componentType": comp, "count": count, "type": ty });
        if let Some((mn, mx)) = minmax {
            a["min"] = json!(mn);
            a["max"] = json!(mx);
        }
        self.accessors.push(a);
        self.accessors.len() - 1
    }

    fn texture(&mut self, t: &Arc<Texture>) -> usize {
        let ptr = Arc::as_ptr(t);
        if let Some(i) = self.tex_ptrs.iter().position(|&p| p == ptr) {
            return i;
        }
        let png = t.to_png_bytes();
        let v = self.view(&png, None);
        self.images.push(json!({ "bufferView": v, "mimeType": "image/png", "name": t.name }));
        self.textures.push(json!({ "sampler": 0, "source": self.images.len() - 1 }));
        self.tex_ptrs.push(ptr);
        self.textures.len() - 1
    }

    fn material(&mut self, mat: &Material) -> usize {
        if let Some(i) = self.mat_names.iter().position(|n| *n == mat.name) {
            return i;
        }
        let c = srgb_to_linear(mat.color);
        let mut pbr = json!({ "baseColorFactor": [c.x, c.y, c.z, 1.0], "metallicFactor": mat.metallic, "roughnessFactor": mat.roughness });
        if let Some(t) = &mat.texture {
            pbr["baseColorTexture"] = json!({ "index": self.texture(t) });
        }
        let mut m = json!({ "name": mat.name, "pbrMetallicRoughness": pbr, "doubleSided": mat.double_sided });
        if let Some(nm) = &mat.normal_map {
            m["normalTexture"] = json!({ "index": self.texture(nm), "scale": mat.normal_strength });
        }
        if mat.emissive != Vec3::ZERO {
            let e = srgb_to_linear(mat.emissive.clamp(Vec3::ZERO, Vec3::ONE));
            m["emissiveFactor"] = json!([e.x, e.y, e.z]);
        }
        self.materials.push(m);
        self.mat_names.push(mat.name.clone());
        self.materials.len() - 1
    }
}

pub fn write_glb(path: &Path, model: &Model, skins: &[Option<Skin>]) -> std::io::Result<()> {
    let mut cx = Ctx::default();
    let mut meshes = Vec::new();
    let mut node_mesh = vec![None; model.nodes.len()];

    for (i, node) in model.nodes.iter().enumerate() {
        let Some((m, mat)) = &node.mesh else { continue };
        if m.triangle_count() == 0 {
            continue;
        }
        let (mn, mx) = m.bounds();
        let count = m.vertex_count();
        let pos = cx.accessor(&f32_bytes(m.positions.iter().flat_map(|p| p.to_array())), Some(34962), 5126, count, "VEC3", Some((mn.to_array().to_vec(), mx.to_array().to_vec())));
        let nor = cx.accessor(
            &f32_bytes(m.normals.iter().flat_map(|n| {
                let n = n.normalize_or_zero();
                (if n == Vec3::ZERO { Vec3::Y } else { n }).to_array()
            })),
            Some(34962), 5126, count, "VEC3", None,
        );
        let col = cx.accessor(&f32_bytes(m.colors.iter().flat_map(|c| srgb_to_linear(c.clamp(Vec3::ZERO, Vec3::ONE)).to_array())), Some(34962), 5126, count, "VEC3", None);
        let mut uvs = m.uvs.clone();
        uvs.resize(count, glam::Vec2::ZERO);
        let uv = cx.accessor(&f32_bytes(uvs.iter().flat_map(|u| u.to_array())), Some(34962), 5126, count, "VEC2", None);
        let idx: Vec<u8> = m.indices.iter().flat_map(|i| i.to_le_bytes()).collect();
        let ind = cx.accessor(&idx, Some(34963), 5125, m.indices.len(), "SCALAR", None);
        let mut attrs = json!({ "POSITION": pos, "NORMAL": nor, "COLOR_0": col, "TEXCOORD_0": uv });
        if mat.normal_map.is_some() {
            let t = f32_bytes(m.tangents().iter().flat_map(|t| t.to_array()));
            attrs["TANGENT"] = json!(cx.accessor(&t, Some(34962), 5126, count, "VEC4", None));
        }
        if let Some(skin) = &skins[i] {
            let j: Vec<u8> = skin.joints.iter().flat_map(|j| j.iter().flat_map(|x| x.to_le_bytes())).collect();
            attrs["JOINTS_0"] = json!(cx.accessor(&j, Some(34962), 5123, count, "VEC4", None));
            let w = f32_bytes(skin.weights.iter().flat_map(|w| *w));
            attrs["WEIGHTS_0"] = json!(cx.accessor(&w, Some(34962), 5126, count, "VEC4", None));
        }
        let mi = cx.material(mat);
        meshes.push(json!({ "name": node.name, "primitives": [{ "attributes": attrs, "indices": ind, "material": mi, "mode": 4 }] }));
        node_mesh[i] = Some(meshes.len() - 1);
    }

    // Squelette
    let bones = model.bones();
    let has_skin = skins.iter().any(|s| s.is_some());
    let mut skins_json = Vec::new();
    if has_skin {
        let ibm = f32_bytes(bones.iter().flat_map(|&b| Mat4::from_translation(-model.nodes[b].pivot).to_cols_array()));
        let acc = cx.accessor(&ibm, None, 5126, bones.len(), "MAT4", None);
        skins_json.push(json!({ "inverseBindMatrices": acc, "joints": bones }));
    }

    // Nœuds
    let mut nodes = Vec::new();
    for (i, node) in model.nodes.iter().enumerate() {
        let mut n = json!({ "name": node.name });
        let t = model.bind_translation(i);
        if t != Vec3::ZERO {
            n["translation"] = json!(t.to_array());
        }
        if let Some(m) = node_mesh[i] {
            n["mesh"] = json!(m);
            if skins[i].is_some() {
                n["skin"] = json!(0);
            }
        }
        let children: Vec<usize> = (0..model.nodes.len()).filter(|&c| model.nodes[c].parent == Some(i)).collect();
        if !children.is_empty() {
            n["children"] = json!(children);
        }
        nodes.push(n);
    }
    let roots: Vec<usize> = (0..model.nodes.len()).filter(|&i| model.nodes[i].parent.is_none()).collect();

    // Animations
    let mut anims = Vec::new();
    for clip in &model.clips {
        let mut samplers = Vec::new();
        let mut channels = Vec::new();
        for track in &clip.tracks {
            let ni = model.index_of(&track.node).expect("nœud d'animation");
            let tmin = track.times.iter().cloned().fold(f32::INFINITY, f32::min);
            let tmax = track.times.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
            let input = cx.accessor(&f32_bytes(track.times.iter().copied()), None, 5126, track.times.len(), "SCALAR", Some((vec![tmin], vec![tmax])));
            let bind = model.bind_translation(ni);
            let (data, ty, path) = match track.channel {
                Channel::Translation => (f32_bytes(track.values.iter().flat_map(|v| (v.truncate() + bind).to_array())), "VEC3", "translation"),
                Channel::Rotation => (f32_bytes(track.values.iter().flat_map(|v| v.normalize().to_array())), "VEC4", "rotation"),
                Channel::Scale => (f32_bytes(track.values.iter().flat_map(|v| v.truncate().to_array())), "VEC3", "scale"),
            };
            let output = cx.accessor(&data, None, 5126, track.values.len(), ty, None);
            samplers.push(json!({ "input": input, "output": output, "interpolation": "LINEAR" }));
            channels.push(json!({ "sampler": samplers.len() - 1, "target": { "node": ni, "path": path } }));
        }
        anims.push(json!({ "name": clip.name, "samplers": samplers, "channels": channels }));
    }

    while cx.bin.len() % 4 != 0 {
        cx.bin.push(0);
    }
    let mut doc = json!({
        "asset": { "version": "2.0", "generator": "depht3d" },
        "scene": 0,
        "scenes": [{ "nodes": roots }],
        "nodes": nodes,
        "meshes": meshes,
        "materials": cx.materials,
        "accessors": cx.accessors,
        "bufferViews": cx.views,
        "buffers": [{ "byteLength": cx.bin.len() }],
    });
    if !cx.textures.is_empty() {
        doc["images"] = json!(cx.images);
        doc["textures"] = json!(cx.textures);
        doc["samplers"] = json!([{ "magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497 }]);
    }
    if !skins_json.is_empty() {
        doc["skins"] = json!(skins_json);
    }
    if !anims.is_empty() {
        doc["animations"] = json!(anims);
    }
    let mut js = serde_json::to_vec(&doc).expect("json");
    while js.len() % 4 != 0 {
        js.push(b' ');
    }

    let total = 12 + 8 + js.len() + 8 + cx.bin.len();
    let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
    f.write_all(&0x4654_6C67u32.to_le_bytes())?;
    f.write_all(&2u32.to_le_bytes())?;
    f.write_all(&(total as u32).to_le_bytes())?;
    f.write_all(&(js.len() as u32).to_le_bytes())?;
    f.write_all(&0x4E4F_534Au32.to_le_bytes())?;
    f.write_all(&js)?;
    f.write_all(&(cx.bin.len() as u32).to_le_bytes())?;
    f.write_all(&0x004E_4942u32.to_le_bytes())?;
    f.write_all(&cx.bin)?;
    f.flush()
}
