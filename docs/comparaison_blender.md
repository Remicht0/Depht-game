# depht3d contre Blender : même scène, même shader

Pour comparer honnêtement, la même scène de ruines a été écrite deux fois en code, avec la même
recette : terrain 24 × 24 m, 3 rochers, 2 colonnes cannelées brisées sur socle, 2 tambours tombés,
un arbre mort, 3 marches et 260 cailloux.

- depht3d (moteur Rust maison) : `examples/ruines.rs`
- Blender 5.3 piloté en Python sans interface (`pip install bpy`) : `blender/ruines.py`

Les deux fichiers `.glb` sont rendus par le shader depth map du jeu (`jeu/depthmap.js`), depuis la
même caméra.

![comparaison](comparaison_depthmap.png)

En haut, depht3d ; en bas, Blender.

## Résultats mesurés

| | depht3d | Blender (bpy) |
|---|---|---|
| Temps de modélisation | 12 s | 4,5 s |
| Triangles uniques | 1,57 M | 1,62 M |
| Fichier `.glb` | 65 Mo | 34 Mo (cailloux partagés) |
| Version jeu compressée | non disponible | 1,5 Mo (436 k triangles) |
| Rendu réaliste | aperçu simple | Cycles : 46 s en 1280 × 720 sur processeur |

## Ce qui fait la différence

- **Rochers.** Blender coupe la pierre par des plans (`bisect_plane`), remaille en voxels puis érode
  avec ses textures procédurales : on obtient de vraies cassures. Les rochers SDF de depht3d restent
  des galets bosselés.
- **Arbre.** Le modificateur Skin de Blender fait des branches jusqu'à 1 cm de diamètre. Dans
  depht3d, une branche plus fine que la grille SDF (environ 2,5 cm ici) disparaît : l'arbre s'arrête
  au niveau 4.
- **Copies.** Blender partage un même caillou entre 260 copies. depht3d recopie la géométrie à
  chaque fois, d'où un fichier deux fois plus lourd.
- **Outils.** Blender offre en plus Bevel, Remesh, Decimate, Subdivision, Boolean, Geometry Nodes,
  la simulation de tissu, le sculpt et un export glTF éprouvé. Ses compressions Draco et Meshopt ne
  sont pas incluses dans le paquet pip : on compresse avec `gltfpack`.
- **Où depht3d reste utile.** Les fusions douces SDF (créatures organiques), un binaire léger sans
  dépendance, et les planches d'aperçu prêtes à relire.

## Verdict

Pour des modèles réalistes, **Blender piloté en code gagne nettement**. C'est désormais la méthode
recommandée par la skill `modelisation-3d`. Ce n'est pas une question de carte graphique : Cycles
donne la même image sur processeur, simplement plus lentement, et le jeu calcule de toute façon sa
depth map en temps réel sur la machine du joueur.

![rendu Cycles](ruines_blender_cycles.png)
![gros plans](blender_gros_plans.png)

## Reproduire

```bash
python3 -m venv .venv && .venv/bin/pip install bpy==5.3.1
.venv/bin/python blender/ruines.py out --rendu --gros-plans --jeu
cargo run --release --example ruines
npx gltfpack@0.22.0 -i out/ruines_jeu.glb -o jeu/assets/ruines.glb -cc
```
