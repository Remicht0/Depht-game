# Depht — jeu en depth map

Le jeu est rendu entièrement en **depth map** : chaque pixel est coloré selon sa distance à la
caméra. La DA retenue est le rendu **thermique** : ce qui est proche « chauffe » en orange et rouge,
le lointain se fond dans un bleu nuit. Un relief fait ressortir fissures et contours.

![prototype](docs/jeu_prototype.png)

- **Prototype jouable** : `jeu/` (Three.js, aucune compilation). `cd jeu && python3 -m http.server`,
  puis ouvrir http://localhost:8000. ZQSD/flèches + souris, Maj pour courir, 1–5 pour changer de rendu (4 = thermique, par défaut).
  Sur téléphone : moitié gauche pour avancer, moitié droite pour regarder.
- **Shader de la DA** : `jeu/depthmap.js` (5 variantes, ci-dessous).
- **Modèles** : écrits en code avec Blender (`blender/`) ou le moteur maison depht3d (`src/`).
  Comparaison des deux : [docs/comparaison_blender.md](docs/comparaison_blender.md) — Blender gagne
  pour le réalisme.

![variantes de DA](docs/planche_da.png)

---

# depht3d — modélisation 3D en code (Rust)

Un petit moteur pour créer des modèles 3D de jeu **en écrivant du code**, sans Blender et sans crédits :

- **SDF** (formes douces fusionnées) pour l'organique : personnages, créatures, champignons, rochers.
- **Maillages** procéduraux pour le low poly et les objets durs : arbres, caisses, bâtiments.
- **Textures procédurales** raccordables (briques, tuiles, planches, pavés, herbe, roche, métal…) avec normal maps et matériaux PBR (rugosité, métal, émission).
- **Animation** : pièces articulées (robots, portes, véhicules) et squelettes avec poids automatiques pour les personnages organiques.
- **Rendu logiciel** en PNG (4 vues + fil de fer, planche d'animation) et GIF pour vérifier le résultat à chaque étape.
- **Export `.glb`** (glTF 2.0 avec textures, squelette et animations, validé avec le validateur officiel Khronos) : utilisable dans Three.js, Godot, Unity, Unreal ou Blender.

| SDF organique (`champignon`) | Low poly (`arbre_lowpoly`) |
|---|---|
| ![champignon](docs/champignon.png) | ![arbre](docs/arbre_lowpoly.png) |

| Textures (`maison`, porte animée) | Pièces articulées (`robot`) |
|---|---|
| ![maison](docs/maison.png) | ![robot](docs/robot.png) |

| Squelette à poids automatiques (`creature`) | Animations |
|---|---|
| ![creature](docs/creature.png) | ![robot marche](docs/robot_marche.gif) ![creature coucou](docs/creature_coucou.gif) |

![creature marche](docs/creature_marche.png)

## Utilisation

```bash
cargo run --release --example champignon
```

Les fichiers arrivent dans `out/` : `champignon.glb` (le modèle), `champignon.png` (planche : 3/4, face, profil, dessus) et `champignon_fil.png` (fil de fer). Pour un modèle animé, chaque animation donne aussi
`<modele>_<anim>.png` (8 instants, en 3/4 et de profil) et `<modele>_<anim>.gif`.

Pour un nouveau modèle, crée `examples/mon_modele.rs` :

```rust
use depht3d::prelude::*;

fn main() {
    let corps = capsule(vec3(0.0, 0.4, 0.0), vec3(0.0, 1.2, 0.0), 0.35, hex(0x4a7bd0));
    let tete = sphere(0.3, hex(0xf0c9a0)).translate(vec3(0.0, 1.75, 0.0));
    let perso = corps.smooth_union(tete, 0.08);
    Model::new("mon_modele").part("perso", perso.mesh(120)).save();
}
```

Textures et animation :

```rust
let briques = bricks(hex(0xa4553a), hex(0xd8d0c0), 1);
let mur = Material::new("mur").textures(&briques).roughness(0.9);
let porte_mat = Material::new("bois").textures(&planks(hex(0x8a5a32), 2));

Model::new("cabane")
    .part_mat("murs", Mesh::cuboid(vec3(3.0, 2.2, 2.0), hex(0xffffff)).translate(vec3(0.0, 1.1, 0.0)), &mur)
    .part_mat("porte", Mesh::cuboid(vec3(0.8, 1.8, 0.06), hex(0xffffff)).translate(vec3(0.4, 0.9, 1.03)), &porte_mat)
    .attach("porte", "murs", vec3(0.0, 0.0, 1.03)) // charnière
    .animation(Clip::new("ouvrir", 2.0).rotate("porte", Vec3::Y, &[(0.0, 0.0), (1.0, -100.0), (2.0, 0.0)]))
    .save();
```

Le guide complet (boucle de travail, liste des fonctions, conventions) est dans
[`.claude/skills/modelisation-3d/SKILL.md`](.claude/skills/modelisation-3d/SKILL.md). C'est aussi la skill que Claude
charge automatiquement quand il travaille dans ce dépôt.

## Tests

```bash
cargo test --release
```
