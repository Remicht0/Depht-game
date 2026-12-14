//! Animations : des « clips » (marche, saut, salut…) qui font bouger les nœuds du modèle
//! (pièces articulées ou os d'un squelette) par images clés.
//!
//! Les valeurs sont RELATIVES à la pose de repos : rotation en plus, déplacement en plus,
//! échelle multipliée. Une seule piste de chaque type (rotation/déplacement/échelle) par nœud.

use glam::{EulerRot, Quat, Vec3, Vec4};

/// Images clés générées par seconde pour les fonctions `*_fn`.
pub const SAMPLE_FPS: f32 = 30.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Channel {
    Translation,
    Rotation,
    Scale,
}

#[derive(Clone, Debug)]
pub struct Track {
    pub node: String,
    pub channel: Channel,
    pub times: Vec<f32>,
    /// Déplacement (xyz), quaternion (xyzw) ou échelle (xyz).
    pub values: Vec<Vec4>,
}

#[derive(Clone, Debug)]
pub struct Clip {
    pub name: String,
    pub duration: f32,
    pub tracks: Vec<Track>,
}

impl Clip {
    /// Nouveau clip. Pour une boucle, faire coïncider la pose à t = 0 et à t = `duration`.
    pub fn new(name: &str, duration: f32) -> Clip {
        Clip { name: name.to_string(), duration: duration.max(1e-3), tracks: Vec::new() }
    }

    fn sample_times(&self) -> Vec<f32> {
        let n = (self.duration * SAMPLE_FPS).ceil().max(1.0) as usize;
        (0..=n).map(|i| i as f32 / n as f32 * self.duration).collect()
    }

    fn add(mut self, node: &str, channel: Channel, mut keys: Vec<(f32, Vec4)>) -> Clip {
        assert!(
            !self.tracks.iter().any(|t| t.node == node && t.channel == channel),
            "clip « {} » : le nœud « {node} » a déjà une piste {channel:?} (utiliser rotate_euler_fn pour combiner les axes)",
            self.name
        );
        assert!(!keys.is_empty(), "clip « {} » : piste vide pour « {node} »", self.name);
        keys.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        if channel == Channel::Rotation {
            for i in 1..keys.len() {
                if keys[i].1.dot(keys[i - 1].1) < 0.0 {
                    keys[i].1 = -keys[i].1;
                }
            }
        }
        self.tracks.push(Track {
            node: node.to_string(),
            channel,
            times: keys.iter().map(|k| k.0).collect(),
            values: keys.iter().map(|k| k.1).collect(),
        });
        self
    }

    /// Rotation autour de `axis` : images clés (temps en s, angle en degrés).
    pub fn rotate(self, node: &str, axis: Vec3, keys: &[(f32, f32)]) -> Clip {
        let a = axis.normalize();
        let k = keys.iter().map(|&(t, d)| (t, Vec4::from(Quat::from_axis_angle(a, d.to_radians())))).collect();
        self.add(node, Channel::Rotation, k)
    }

    /// Rotation autour de `axis` donnée par une fonction du temps (degrés). Ex. balancier :
    /// `|t| 30.0 * (t * TAU).sin()`.
    pub fn rotate_fn(self, node: &str, axis: Vec3, f: impl Fn(f32) -> f32) -> Clip {
        let a = axis.normalize();
        let k = self.sample_times().into_iter().map(|t| (t, Vec4::from(Quat::from_axis_angle(a, f(t).to_radians())))).collect();
        self.add(node, Channel::Rotation, k)
    }

    /// Rotation sur plusieurs axes : `f(t)` renvoie des angles (x, y, z) en degrés (ordre XYZ).
    pub fn rotate_euler_fn(self, node: &str, f: impl Fn(f32) -> Vec3) -> Clip {
        let k = self
            .sample_times()
            .into_iter()
            .map(|t| {
                let e = f(t);
                (t, Vec4::from(Quat::from_euler(EulerRot::XYZ, e.x.to_radians(), e.y.to_radians(), e.z.to_radians())))
            })
            .collect();
        self.add(node, Channel::Rotation, k)
    }

    /// Déplacement (en mètres, relatif à la position de repos) par images clés.
    pub fn translate(self, node: &str, keys: &[(f32, Vec3)]) -> Clip {
        let k = keys.iter().map(|&(t, v)| (t, v.extend(0.0))).collect();
        self.add(node, Channel::Translation, k)
    }

    pub fn translate_fn(self, node: &str, f: impl Fn(f32) -> Vec3) -> Clip {
        let k = self.sample_times().into_iter().map(|t| (t, f(t).extend(0.0))).collect();
        self.add(node, Channel::Translation, k)
    }

    /// Échelle (multiplicateur, 1 = taille normale) par images clés.
    pub fn scale(self, node: &str, keys: &[(f32, Vec3)]) -> Clip {
        let k = keys.iter().map(|&(t, v)| (t, v.extend(0.0))).collect();
        self.add(node, Channel::Scale, k)
    }

    pub fn scale_fn(self, node: &str, f: impl Fn(f32) -> Vec3) -> Clip {
        let k = self.sample_times().into_iter().map(|t| (t, f(t).extend(0.0))).collect();
        self.add(node, Channel::Scale, k)
    }
}

impl Track {
    /// Valeur interpolée au temps `t` (linéaire, ou sphérique pour les rotations).
    pub fn eval(&self, t: f32) -> Vec4 {
        let n = self.times.len();
        if n == 1 || t <= self.times[0] {
            return self.values[0];
        }
        if t >= self.times[n - 1] {
            return self.values[n - 1];
        }
        let i = self.times.partition_point(|&x| x <= t).max(1) - 1;
        let (t0, t1) = (self.times[i], self.times[i + 1]);
        let f = if t1 > t0 { (t - t0) / (t1 - t0) } else { 0.0 };
        let (a, b) = (self.values[i], self.values[i + 1]);
        match self.channel {
            Channel::Rotation => Vec4::from(Quat::from_vec4(a).slerp(Quat::from_vec4(b), f)),
            _ => a.lerp(b, f),
        }
    }
}
