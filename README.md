# Depht — La Vallée des Veilleurs

Un jeu d'infiltration en **depth map** : chaque pixel est coloré selon sa distance à la caméra.
La DA est le rendu **thermique** : le proche « chauffe » en orange et rouge, le lointain se fond
dans un bleu nuit, en dégradé lisse. Les êtres vivants et les objets magiques ont **leur propre
chaleur** et brûlent à l'écran, même de loin.

![le jeu](docs/jeu_vallee.png)

**Jouer** : `cd jeu && python3 -m http.server`, puis ouvrir http://localhost:8000.

## Le principe

La nuit, ta vue ne porte qu'à une dizaine de mètres. Trouve les **5 Noyaux** cachés dans la vallée
(on voit leur panache de chaleur monter au-dessus des ruines) et rapporte-les un par un sur l'**autel
du temple**. Quand les 5 sont posés, le **portail** s'ouvre : il faut l'atteindre avant les gardiens.

- **Les Veilleurs** (×2) patrouillent. Ils te voient dans un cône de 120° (de plus loin quand tu
  portes un Noyau, de moins loin quand tu es accroupi) et entendent tes pas, tes sauts et ton sonar.
  Patrouille → enquête (ils vont fouiller l'endroit du bruit) → cri d'alerte → chasse → attaque.
- **Les statues** se réveillent quand tu prends le Noyau de leur jardin : elles n'avancent que
  quand tu ne les regardes pas.
- **Le sonar** (3 charges, une revient toutes les 9 s) envoie une onde qui révèle le relief à 40 m,
  mais il s'entend de loin.
- **Endurance** : courir la vide ; à bout de souffle, il faut marcher le temps de récupérer.
- Se faire attraper : retour au départ, les Noyaux portés retournent à leur place.

![sonar](docs/jeu_sonar.png)

| Commande | Clavier / souris | Tactile |
|---|---|---|
| Se déplacer | ZQSD, WASD ou flèches | moitié gauche de l'écran |
| Regarder | souris (clic pour capturer) | moitié droite |
| Courir | Maj | pousser le joystick à fond |
| Sauter | Espace | bouton ⤒ |
| S'accroupir (silencieux) | C | bouton ⤓ |
| Sonar | E, F ou clic | bouton ◉ |
| Couper le son / rendu | M / 1 à 5 | — |

## Comment c'est fait

Tout est en code, sans asset téléchargé :

- **Les modèles 3D** sont écrits en Python pour **Blender** (`blender/`, lancés avec Blender en
  module Python) :
  - `vallee.py` : vallée de 64 m (temple, colonnes cannelées, maison en ruine, arbres morts,
    falaises, 920 rochers fracturés). Elle exporte aussi la carte des hauteurs (`vallee.json`)
    utilisée pour les collisions et les lignes de vue.
  - `gardien.py` : le Veilleur, avec squelette (30 os), poids de peau et 5 animations
    (attente, marche, course, attaque, cri) faites en code, avec IK pour les pattes.
  - `objets.py` : le Noyau.
  - `apercu.py` : rendu Cycles de n'importe quel `.glb`.
  - `outils.py` : la boîte à outils commune (pierre fracturée, rochers, blocs, export).
- **Le jeu** est en Three.js, sans compilation (`jeu/`) :
  - `depthmap.js` : le shader de rendu (distance, chaleur, sonar, vignette de danger).
  - `gardiens.js` : l'IA des gardiens et des statues.
  - `joueur.js` : déplacement, saut, accroupi, endurance, bruit.
  - `niveau.js` : collisions sur la carte des hauteurs.
  - `sons.js` : les sons, tous synthétisés avec Web Audio.
  - `jeu.js` : la boucle de jeu.

| Le Veilleur et ses animations (`jeu/animations.html`) | La vallée en rendu Blender Cycles |
|---|---|
| ![veilleur](docs/veilleur_animations.png) | ![vallée](docs/vallee_blender_cycles.png) |

Pour régénérer les modèles :

```bash
python3 -m venv .venv && .venv/bin/pip install bpy
```

```bash
.venv/bin/python blender/vallee.py && .venv/bin/python blender/gardien.py && .venv/bin/python blender/objets.py
```

Les `.glb` arrivent dans `out/` (la carte `vallee.json` va directement dans `jeu/assets/`). On les
compresse ensuite dans `jeu/assets/` avec gltfpack (`-kn` garde les noms des nœuds dont le jeu a besoin) :

```bash
npx -y gltfpack@0.22.0 -cc -mi -i out/vallee_brut.glb -o jeu/assets/vallee.glb
```

```bash
npx -y gltfpack@0.22.0 -cc -kn -i out/gardien.glb -o jeu/assets/gardien.glb
```

```bash
npx -y gltfpack@0.22.0 -kn -i out/noyau.glb -o jeu/assets/noyau.glb
```

Les 5 variantes de la DA (1 à 5 en jeu) sont dans `jeu/depthmap.js`. La comparaison avec le moteur
maison est dans [docs/comparaison_blender.md](docs/comparaison_blender.md) : Blender gagne pour le réalisme.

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
