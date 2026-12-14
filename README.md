# depht3d — modélisation 3D en code (Rust)

Un petit moteur pour créer des modèles 3D de jeu **en écrivant du code**, sans Blender et sans crédits :

- **SDF** (formes douces fusionnées) pour l'organique : personnages, créatures, champignons, rochers.
- **Maillages** procéduraux pour le low poly et les objets durs : arbres, caisses, bâtiments.
- **Rendu logiciel** en PNG (4 vues + fil de fer) pour vérifier le résultat à chaque étape.
- **Export `.glb`** (glTF 2.0, validé avec le validateur officiel Khronos) : utilisable dans Three.js, Godot, Unity, Unreal ou Blender.

| SDF organique (`champignon`) | Low poly (`arbre_lowpoly`) |
|---|---|
| ![champignon](docs/champignon.png) | ![arbre](docs/arbre_lowpoly.png) |

## Utilisation

```bash
cargo run --release --example champignon
```

Les fichiers arrivent dans `out/` : `champignon.glb` (le modèle), `champignon.png` (planche : 3/4, face, profil, dessus) et `champignon_fil.png` (fil de fer).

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

Le guide complet (boucle de travail, liste des fonctions, conventions) est dans
[`.claude/skills/modelisation-3d/SKILL.md`](.claude/skills/modelisation-3d/SKILL.md). C'est aussi la skill que Claude
charge automatiquement quand il travaille dans ce dépôt.

## Tests

```bash
cargo test --release
```
