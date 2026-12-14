//! Le modèle : un arbre de nœuds (pièces, groupes, os) + des animations.
//!
//! - Pièces rigides : `part_mat` puis `attach` (la pièce tourne autour de son pivot,
//!   et suit son parent). Pour robots, véhicules, portes, objets mécaniques.
//! - Squelette : `bone` (os = segment tête→queue) puis `skinned_part` : le maillage se
//!   déforme en douceur, poids calculés automatiquement. Pour personnages et créatures.
//!
//! Tout se modélise en coordonnées du monde, dans la pose de repos.

use crate::anim::{Channel, Clip};
use crate::material::Material;
use crate::mesh::Mesh;
use crate::render::{self, Framing, View};
use glam::{Mat3, Mat4, Quat, Vec3};
use image::RgbImage;
use std::path::PathBuf;

pub struct Node {
    pub name: String,
    pub parent: Option<usize>,
    /// Position du pivot dans le monde (pose de repos).
    pub pivot: Vec3,
    /// Maillage en coordonnées locales (monde − pivot), ou monde pour une pièce à squelette.
    pub mesh: Option<(Mesh, Material)>,
    pub skinned: bool,
    /// Bout de l'os (monde) si ce nœud est un os.
    pub bone_tail: Option<Vec3>,
}

/// Poids de squelette par sommet : 4 os (indices dans `Model::bones()`) et leurs poids.
pub struct Skin {
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
}

pub struct Model {
    pub name: String,
    pub nodes: Vec<Node>,
    pub clips: Vec<Clip>,
}

fn seg_dist(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let ab = b - a;
    let t = if ab.length_squared() > 1e-12 { ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
    p.distance(a + ab * t)
}

impl Model {
    pub fn new(name: &str) -> Self {
        Model { name: name.to_string(), nodes: Vec::new(), clips: Vec::new() }
    }

    pub fn index_of(&self, name: &str) -> Option<usize> {
        self.nodes.iter().position(|n| n.name == name)
    }

    fn idx(&self, name: &str) -> usize {
        self.index_of(name).unwrap_or_else(|| {
            let names: Vec<&str> = self.nodes.iter().map(|n| n.name.as_str()).collect();
            panic!("nœud « {name} » introuvable (nœuds : {})", names.join(", "))
        })
    }

    fn push(&mut self, n: Node) {
        assert!(self.index_of(&n.name).is_none(), "le nom « {} » est déjà utilisé", n.name);
        self.nodes.push(n);
    }

    /// Pièce avec le matériau par défaut (couleurs de sommets).
    pub fn part(self, name: &str, mesh: Mesh) -> Self {
        self.part_mat(name, mesh, &Material::default())
    }

    /// Pièce avec un matériau (texture, métal…). Maillage en coordonnées du monde.
    pub fn part_mat(mut self, name: &str, mesh: Mesh, mat: &Material) -> Self {
        self.push(Node { name: name.into(), parent: None, pivot: Vec3::ZERO, mesh: Some((mesh, mat.clone())), skinned: false, bone_tail: None });
        self
    }

    /// Change le point autour duquel la pièce tourne et grandit (sans la déplacer).
    pub fn pivot(mut self, name: &str, pivot: Vec3) -> Self {
        let i = self.idx(name);
        let n = &mut self.nodes[i];
        assert!(!n.skinned, "« {name} » est une pièce à squelette : elle n'a pas de pivot");
        let d = n.pivot - pivot;
        if let Some((m, mat)) = n.mesh.take() {
            n.mesh = Some((m.translate(d), mat));
        }
        n.pivot = pivot;
        self
    }

    /// Accroche une pièce à un parent, avec son pivot (articulation) en coordonnées du monde.
    pub fn attach(mut self, name: &str, parent: &str, pivot: Vec3) -> Self {
        self = self.pivot(name, pivot);
        let (i, p) = (self.idx(name), self.idx(parent));
        let mut a = Some(p);
        while let Some(k) = a {
            assert!(k != i, "attacher « {name} » à « {parent} » créerait une boucle");
            a = self.nodes[k].parent;
        }
        self.nodes[i].parent = Some(p);
        self
    }

    /// Nœud vide (groupe) : sert de pivot commun pour animer plusieurs pièces ensemble.
    pub fn empty(mut self, name: &str, parent: Option<&str>, pos: Vec3) -> Self {
        let parent = parent.map(|p| self.idx(p));
        self.push(Node { name: name.into(), parent, pivot: pos, mesh: None, skinned: false, bone_tail: None });
        self
    }

    /// Os : de `head` (articulation, point de rotation) vers `tail` (bout). Le premier os
    /// (sans parent) est la racine, souvent le bassin.
    pub fn bone(mut self, name: &str, parent: Option<&str>, head: Vec3, tail: Vec3) -> Self {
        let parent = parent.map(|p| self.idx(p));
        self.push(Node { name: name.into(), parent, pivot: head, mesh: None, skinned: false, bone_tail: Some(tail) });
        self
    }

    /// Maillage déformé par le squelette (tous les os déclarés). Poids calculés
    /// automatiquement selon la distance aux os.
    pub fn skinned_part(mut self, name: &str, mesh: Mesh, mat: &Material) -> Self {
        self.push(Node { name: name.into(), parent: None, pivot: Vec3::ZERO, mesh: Some((mesh, mat.clone())), skinned: true, bone_tail: None });
        self
    }

    /// Ajoute une animation.
    pub fn animation(mut self, clip: Clip) -> Self {
        for t in &clip.tracks {
            self.idx(&t.node);
        }
        assert!(!self.clips.iter().any(|c| c.name == clip.name), "animation « {} » en double", clip.name);
        self.clips.push(clip);
        self
    }

    pub fn bind_translation(&self, i: usize) -> Vec3 {
        match self.nodes[i].parent {
            Some(p) => self.nodes[i].pivot - self.nodes[p].pivot,
            None => self.nodes[i].pivot,
        }
    }

    /// Indices des nœuds qui sont des os, dans l'ordre de déclaration.
    pub fn bones(&self) -> Vec<usize> {
        (0..self.nodes.len()).filter(|&i| self.nodes[i].bone_tail.is_some()).collect()
    }

    fn order(&self) -> Vec<usize> {
        fn visit(m: &Model, i: usize, done: &mut [bool], out: &mut Vec<usize>) {
            if done[i] {
                return;
            }
            if let Some(p) = m.nodes[i].parent {
                visit(m, p, done, out);
            }
            done[i] = true;
            out.push(i);
        }
        let mut done = vec![false; self.nodes.len()];
        let mut out = Vec::new();
        for i in 0..self.nodes.len() {
            visit(self, i, &mut done, &mut out);
        }
        out
    }

    /// Matrices monde de chaque nœud pour l'animation `clip` au temps `t` (ou au repos).
    pub fn world_matrices(&self, clip: Option<&Clip>, t: f32) -> Vec<Mat4> {
        let n = self.nodes.len();
        let mut tr: Vec<Vec3> = (0..n).map(|i| self.bind_translation(i)).collect();
        let mut rot = vec![Quat::IDENTITY; n];
        let mut scl = vec![Vec3::ONE; n];
        if let Some(c) = clip {
            for track in &c.tracks {
                let i = self.idx(&track.node);
                let v = track.eval(t);
                match track.channel {
                    Channel::Translation => tr[i] += v.truncate(),
                    Channel::Rotation => rot[i] = Quat::from_vec4(v).normalize(),
                    Channel::Scale => scl[i] = v.truncate(),
                }
            }
        }
        let mut world = vec![Mat4::IDENTITY; n];
        for i in self.order() {
            let local = Mat4::from_scale_rotation_translation(scl[i], rot[i], tr[i]);
            world[i] = match self.nodes[i].parent {
                Some(p) => world[p] * local,
                None => local,
            };
        }
        world
    }

    /// Poids automatiques : chaque sommet suit surtout l'os le plus proche, avec un
    /// fondu près des articulations.
    pub fn auto_weights(&self, mesh: &Mesh) -> Skin {
        let bones = self.bones();
        assert!(!bones.is_empty(), "skinned_part sans os : déclarer les os avec .bone(...) avant");
        let segs: Vec<(Vec3, Vec3)> = bones.iter().map(|&b| (self.nodes[b].pivot, self.nodes[b].bone_tail.unwrap())).collect();
        let mut joints = Vec::with_capacity(mesh.positions.len());
        let mut weights = Vec::with_capacity(mesh.positions.len());
        let mut ds: Vec<(f32, usize)> = Vec::with_capacity(segs.len());
        for p in &mesh.positions {
            ds.clear();
            ds.extend(segs.iter().enumerate().map(|(k, (a, b))| (seg_dist(*p, *a, *b), k)));
            ds.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
            let dmin = ds[0].0.max(1e-4);
            let mut j = [0u16; 4];
            let mut w = [0f32; 4];
            for s in 0..ds.len().min(4) {
                let r = ds[s].0.max(1e-4) / dmin;
                let wt = 1.0 / r.powi(6);
                if wt >= 0.03 {
                    j[s] = ds[s].1 as u16;
                    w[s] = wt;
                }
            }
            let sum: f32 = w.iter().sum();
            w.iter_mut().for_each(|x| *x /= sum);
            joints.push(j);
            weights.push(w);
        }
        Skin { joints, weights }
    }

    pub fn compute_skins(&self) -> Vec<Option<Skin>> {
        self.nodes
            .iter()
            .map(|n| match (&n.mesh, n.skinned) {
                (Some((m, _)), true) => Some(self.auto_weights(m)),
                _ => None,
            })
            .collect()
    }

    /// Maillages placés dans le monde pour une pose (animation `clip` au temps `t`).
    pub fn posed(&self, skins: &[Option<Skin>], clip: Option<&Clip>, t: f32) -> Vec<(Mesh, Material)> {
        let world = self.world_matrices(clip, t);
        let bones = self.bones();
        let joint_m: Vec<Mat4> = bones.iter().map(|&b| world[b] * Mat4::from_translation(-self.nodes[b].pivot)).collect();
        let mut out = Vec::new();
        for (i, n) in self.nodes.iter().enumerate() {
            let Some((mesh, mat)) = &n.mesh else { continue };
            if let Some(skin) = &skins[i] {
                let mut m = mesh.clone();
                for v in 0..m.positions.len() {
                    let mut acc = Mat4::ZERO;
                    for s in 0..4 {
                        let w = skin.weights[v][s];
                        if w > 0.0 {
                            acc += joint_m[skin.joints[v][s] as usize] * w;
                        }
                    }
                    m.positions[v] = acc.transform_point3(mesh.positions[v]);
                    m.normals[v] = (Mat3::from_mat4(acc) * mesh.normals[v]).normalize_or_zero();
                }
                out.push((m, mat.clone()));
            } else {
                out.push((mesh.clone().transform(world[i]), mat.clone()));
            }
        }
        out
    }

    fn anim_framing(&self, skins: &[Option<Skin>], clip: &Clip) -> Framing {
        let mut f = Framing::of(&self.posed(skins, Some(clip), 0.0));
        for i in 1..=12 {
            let t = i as f32 / 12.0 * clip.duration;
            f = f.union(Framing::of(&self.posed(skins, Some(clip), t)));
        }
        f
    }

    /// Planche d'animation : 8 instants, ligne du haut en 3/4, ligne du bas de profil.
    pub fn filmstrip(&self, skins: &[Option<Skin>], clip: &Clip, size: u32) -> RgbImage {
        let fr = self.anim_framing(skins, clip);
        let n = 8u32;
        let mut out = RgbImage::from_pixel(size * n, size * 2, image::Rgb([20, 20, 22]));
        for i in 0..n {
            let t = i as f32 / n as f32 * clip.duration;
            let items = self.posed(skins, Some(clip), t);
            for (row, v) in [View::THREE_QUARTER, View::SIDE].iter().enumerate() {
                let img = render::render(&items, v, size, false, Some(fr));
                image::imageops::overlay(&mut out, &img, (i * size) as i64, (row as u32 * size) as i64);
            }
        }
        out
    }

    /// GIF animé en boucle (vue 3/4).
    pub fn save_gif(&self, skins: &[Option<Skin>], clip: &Clip, path: &std::path::Path, size: u32, fps: f32) {
        use image::codecs::gif::{GifEncoder, Repeat};
        let fr = self.anim_framing(skins, clip);
        let n = (clip.duration * fps).round().max(2.0) as u32;
        let file = std::fs::File::create(path).expect("création gif");
        let mut enc = GifEncoder::new_with_speed(std::io::BufWriter::new(file), 10);
        enc.set_repeat(Repeat::Infinite).expect("gif");
        let delay = image::Delay::from_numer_denom_ms((1000.0 / fps).round() as u32, 1);
        for i in 0..n {
            let t = i as f32 / n as f32 * clip.duration;
            let img = render::render(&self.posed(skins, Some(clip), t), &View::THREE_QUARTER, size, false, Some(fr));
            let rgba = image::DynamicImage::ImageRgb8(img).to_rgba8();
            enc.encode_frame(image::Frame::from_parts(rgba, 0, 0, delay)).expect("image gif");
        }
    }

    /// Écrit dans `out/` : `<nom>.glb`, `<nom>.png` (planche 4 vues), `<nom>_fil.png`
    /// (fil de fer) et, pour chaque animation, `<nom>_<anim>.png` (planche) et `.gif`.
    pub fn save(&self) -> PathBuf {
        let dir = PathBuf::from(std::env::var("DEPHT_OUT").unwrap_or_else(|_| "out".into()));
        std::fs::create_dir_all(&dir).expect("création du dossier de sortie");
        let skins = self.compute_skins();
        let glb = dir.join(format!("{}.glb", self.name));
        crate::gltf::write_glb(&glb, self, &skins).expect("écriture glb");
        let rest = self.posed(&skins, None, 0.0);
        let png = dir.join(format!("{}.png", self.name));
        let wire = dir.join(format!("{}_fil.png", self.name));
        render::sheet(&rest, 512).save(&png).expect("écriture png");
        render::render(&rest, &View::THREE_QUARTER, 768, true, None).save(&wire).expect("écriture png");
        let mut files = vec![glb.clone(), png, wire];
        for clip in &self.clips {
            let strip = dir.join(format!("{}_{}.png", self.name, clip.name));
            self.filmstrip(&skins, clip, 256).save(&strip).expect("écriture png");
            let gif = dir.join(format!("{}_{}.gif", self.name, clip.name));
            self.save_gif(&skins, clip, &gif, 360, 20.0);
            files.push(strip);
            files.push(gif);
        }

        // Rapport
        let fr = Framing::of(&rest);
        let s = fr.max - fr.min;
        let (mut tris, mut verts) = (0, 0);
        println!("== {} ==", self.name);
        for (i, n) in self.nodes.iter().enumerate() {
            let parent = n.parent.map(|p| self.nodes[p].name.as_str()).unwrap_or("-");
            match (&n.mesh, n.bone_tail) {
                (Some((m, mat)), _) => {
                    tris += m.triangle_count();
                    verts += m.vertex_count();
                    let kind = if n.skinned { "squelette" } else { "pièce" };
                    println!(
                        "  {kind:<9} {:<14} {:>7} tri  matériau {:<14} parent {parent}",
                        n.name, m.triangle_count(), mat.name
                    );
                }
                (None, Some(_)) => println!("  os        {:<14} parent {parent}", n.name),
                (None, None) => println!("  groupe    {:<14} parent {parent}", n.name),
            }
            let _ = i;
        }
        println!("  total : {tris} triangles, {verts} sommets");
        println!("  taille : {:.2} (larg. X) x {:.2} (haut. Y) x {:.2} (prof. Z) m", s.x, s.y, s.z);
        println!("  base à y = {:.2}, centre X/Z = ({:.2}, {:.2})", fr.min.y, (fr.min.x + fr.max.x) / 2.0, (fr.min.z + fr.max.z) / 2.0);
        for c in &self.clips {
            println!("  animation {:<12} {:.2} s, {} pistes", c.name, c.duration, c.tracks.len());
        }
        let bad = rest.iter().flat_map(|(m, _)| m.positions.iter().chain(&m.normals)).filter(|v| !v.is_finite()).count();
        if bad > 0 {
            println!("  ATTENTION : {bad} valeurs non finies (NaN) dans le maillage");
        }
        let names: Vec<String> = files.iter().map(|f| f.display().to_string()).collect();
        println!("  fichiers : {}", names.join(" | "));
        glb
    }
}
