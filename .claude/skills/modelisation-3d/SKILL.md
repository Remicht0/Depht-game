---
name: modelisation-3d
description: Modéliser, texturer et animer des objets, personnages, décors et accessoires 3D en code pour le jeu Depht (DA depth map) — en priorité avec Blender piloté en Python (bpy, sans interface) pour le réalisme, ou avec le moteur Rust depht3d du dépôt (SDF, aperçus PNG/GIF, export .glb). Vérification dans le shader depth map du jeu (jeu/depthmap.js). À utiliser dès que Rémi demande un modèle 3D, un asset de jeu, un décor, un personnage, une texture, une animation, ou d'améliorer/corriger un modèle existant.
---

# Modélisation 3D pour Depht

## Le jeu : DA depth map

Depht est rendu entièrement en depth map : chaque pixel = sa distance à la caméra, avec un relief
qui creuse les fissures et détache les contours (`jeu/depthmap.js`). **DA choisie par Rémi : le mode
« thermique »** (palette turbo : proche = rouge/orange, loin = bleu nuit fondu dans un ciel presque
noir, dégradé lisse SANS relief : les formes se lisent par la distance seule, donc silhouettes et volumes doivent être francs). Les autres modes (pur, relief, lignes, brume) restent en option.
Conséquences pour les modèles :
- **Les couleurs et textures ne se voient pas.** Tout le réalisme vient de la GÉOMÉTRIE : cassures,
  éclats, cannelures, fibres d'écorce, cailloux au sol. Ne pas perdre de temps sur les matériaux.
- Le détail utile va de 1 cm à 1 m. En dessous, il disparaît (et coûte des triangles).
- La silhouette sur fond noir est lue en premier : la soigner (branches fines, bords cassés).
- Le sol vide est mort en depth map : toujours éparpiller cailloux, débris, irrégularités.

## Quel outil ?

Comparaison mesurée sur la même scène : `docs/comparaison_blender.md`.
- **Blender (bpy) par défaut** pour tout ce qui doit être réaliste : roches, ruines, arbres, décors,
  props. Bien meilleur (fractures par plans, Skin, Remesh, Decimate, copies partagées, Cycles).
- **depht3d** pour les formes organiques douces (créatures en SDF), les tests rapides, ou les
  animations simples déjà décrites plus bas.

### Blender en code

Installation (Python 3.13) : `python3 -m venv .venv && .venv/bin/pip install bpy==5.3.1`
(`import bpy` AVANT `import bmesh`). Pas de carte graphique nécessaire : Cycles tourne sur CPU,
EEVEE ne marche pas sans GPU. Modèles de référence : `blender/vallee.py` (décor), `blender/gardien.py` (personnage). Les outils de base (repris dans `blender/outils.py`) :
- `fracturer(bm, coupes, graine, portee)` : coupes planes aléatoires + rebouchage = cassure nette.
  Deux passes : grosses coupes (portee 0.45) puis éclats d'arêtes (portee 0.07).
- `finir_pierre(o, voxel, grain, ondulation, graine, fissures)` : Remesh voxel, émoussé, érosion
  (DISTORTED_NOISE) et grain (STUCCI). Éviter Voronoi en déplacement : effet matelassé, peu naturel.
- Arbres : squelette sommets/arêtes + modificateur Skin + Subsurf, fibres d'écorce avec un Empty
  étiré comme coordonnées de texture.
- Blocs taillés : cube + `bmesh.ops.bevel` + 5 petites fractures + `finir_pierre`.
- Éparpillement : quelques modèles de cailloux, puis des objets qui PARTAGENT le même maillage.
- `figer(o)` applique les modificateurs sans contexte d'interface.
- Repère : un point du jeu (x, y, z) est (x, -z, y) dans Blender ; l'export glTF remet Y en haut.
- Sorties : `--rendu` (Cycles, vérifier les albédos en valeurs linéaires 0.05–0.3 et la lumière),
  `--gros-plans` (juger le détail), `--jeu` (Decimate par famille d'objet, puis
  `npx gltfpack@0.22.0 -i out/x_jeu.glb -o jeu/assets/x.glb -cc` : ~5× plus léger ; les noms d'objets
  sont perdus).
- Vérifier TOUJOURS dans la DA du jeu : servir `jeu/` (`python3 -m http.server`) et ouvrir
  `comparaison.html?f=<glb>&mode=thermique` avec Playwright (Chromium, `--use-angle=swiftshader`).

### Boîte à outils commune et aperçus

- `blender/outils.py` (`from outils import *`) : `vider`, `b(x,y,z)` (point du jeu → Blender),
  `fbm`, `objet`, `depuis_bmesh`, `figer`, `lisse`, `deplacer`, `fracturer`, `finir_pierre`,
  `rocher(nom, rayons, graine, coupes, voxel, dessus_plat)`, `bloc(...)`, `arbre(...)`,
  `lier(o)` (copie qui partage le maillage), `tris`, `decimer(me, ratio)`,
  `exporter(chemin, objets, animations)`. L'utiliser pour tout nouveau script.
- `blender/apercu.py src.glb out.png [camx camy camz cx cy cz] [--spp N] [--ortho S]` : rendu
  Cycles de n'importe quel .glb (caméra en coordonnées du jeu).
- `jeu/animations.html?f=<glb>&mode=thermique&planche=1&clips=a,b` : planche des animations dans le
  shader du jeu. `jeu/comparaison.html?f=<glb>&cam=px,py,pz,cx,cy,cz` : vue fixe d'un décor.

### Personnage riggé et animé en code (modèle : `blender/gardien.py`)

1. **Corps** : squelette de sommets/arêtes + Skin (rayons par sommet) + Subsurf, Remesh voxel puis
   lissage correctif `use_only_smooth=True` (sinon avertissement de nombre de sommets) et Decimate
   (~0.12 : la DA ne montre que les volumes). Griffes, cornes, épines : petits cônes rigides ajoutés
   après, chacun lié à un seul os.
2. **Os** : créés en `mode_set('EDIT')`. Nommer en français, côtés `_L`/`_R`.
3. **Poids** : distance du sommet au segment de chaque os, divisée par l'épaisseur du membre ;
   mélange seulement avec les os voisins de la même chaîne (sinon le bras tire sur le torse).
4. **Poses** : écrire les rotations dans le repère du monde puis convertir en rotation locale :
   `q_basis = Q_rest⁻¹ · q_parent⁻¹ · q · Q_rest`. Signe : +X penche vers l'avant (-Y Blender) un os
   qui monte ; un bras qui pend avance avec une rotation X négative.
5. **Jambes** : IK analytique à 2 os (pieds posés au sol, foulée et phase d'appui), le reste en FK.
   Mesurer la vitesse réelle du pas (foulée / durée) et la noter : le jeu règle
   `timeScale = vitesse / vitesse_du_clip`.
6. **Export** : chaque clip dans une piste NLA, `export_animation_mode="NLA_TRACKS"`. Compresser avec
   `gltfpack -cc -kn` (sans `-kn`, les noms des os et nœuds disparaissent).
7. Vérifier les clips en planche (Cycles puis `animations.html`) : les poses trop amples
   (dos cassé, tête retournée) sont l'erreur la plus fréquente.

### Niveau jouable (modèle : `blender/vallee.py`)

- Variantes de pierres partagées (`lier`) + décimation par famille : 1,2 M triangles affichés,
  37 appels de dessin après `gltfpack -cc -mi` (instanciation).
- **Carte des hauteurs** pour le jeu : lancer de rayons BVH vers le bas sur les objets solides
  (grille 513², 12,5 cm), cylindres de collision pour troncs et statues, stockée en uint16 (mm,
  +10 m) en base64 dans `jeu/assets/vallee.json` avec les points de gameplay. Le jeu
  (`jeu/niveau.js`) s'en sert pour marcher, sauter et tester les lignes de vue.
- Vérifier l'accès à pied (BFS sur la carte, pas < 0,6 m) à chaque objectif et le long des rondes.
- **Chaleur** : dans le jeu, `objet.userData.chaleur = 0..1` rend un objet chaud quelle que soit sa
  distance (gardiens 1, Noyaux, portail ; statues 0 pour qu'elles se confondent avec la pierre).

## Modèles depht3d (Rust)

Le moteur est dans `src/` (crate `depht3d`). Chaque modèle est un petit programme dans
`examples/<nom>.rs`. On ne modélise jamais « à l'aveugle » : on rend, on regarde, on corrige.

## Boucle de travail (obligatoire)

1. **Brief** : quel objet, pour quel jeu (style, échelle, vue de la caméra du jeu), budget de triangles.
2. **Références mentales** : silhouette, proportions clés en mètres, 3 à 5 couleurs max.
3. **Bloquer** les grandes masses d'abord (formes simples, aucun détail), écrire `examples/<nom>.rs`.
4. `cargo run --release --example <nom>` → écrit dans `out/` : `<nom>.glb`, `<nom>.png`, `<nom>_fil.png`,
   et pour chaque animation `<nom>_<anim>.png` (planche de 8 instants) et `<nom>_<anim>.gif`.
5. **Regarder** `out/<nom>.png` avec Read (et `_fil.png` pour la topologie, `_<anim>.png` pour les
   animations : ligne du haut en 3/4, ligne du bas de profil). Critiquer avec la grille ci-dessous.
   Les GIF sont pour Rémi (Read n'en montre qu'une image).
6. Corriger, relancer. Ajouter les détails seulement quand les masses sont justes. Viser 3 à 6 itérations.
7. Montrer la planche finale à Rémi, donner le chemin du `.glb`.

## Lire la planche `<nom>.png`

| haut-gauche : 3/4 perspective | haut-droite : face (depuis +Z) |
|---|---|
| **bas-gauche : profil (depuis +X)** | **bas-droite : dessus (depuis +Y)** |

- Face, profil et dessus sont orthographiques et à la même échelle : on peut y juger les proportions.
- Repère en bas à gauche de chaque vue : X rouge, Y vert, Z bleu.
- **Magenta = faces vues de dos** : normales inversées ou maillage ouvert. À corriger.
- Le rapport console donne triangles, taille en mètres et position de la base (doit être y = 0 pour un objet posé).

## Grille de critique

1. Silhouette lisible dans chaque vue ? (le plus important)
2. Proportions justes (comparer aux tailles réelles : porte 2 m, humain 1,75 m, table 0,75 m) ?
3. Le modèle est-il posé sur y = 0 et centré en X/Z ? L'avant regarde-t-il +Z ?
4. Palette cohérente, contraste entre les parties, pas plus de 5 couleurs principales ?
5. Pas de magenta, pas de trous, pas de formes qui flottent sans le vouloir ?
6. Densité de triangles adaptée (fil de fer) : pas de détail invisible à la distance de jeu ?
7. Textures : échelle crédible (briques ≈ 25 cm, planches ≈ 20 cm), motif dans le bon sens, pas étiré ?
8. Animation : les membres plient dans le bon sens, pas de pièce qui se détache ou traverse le corps,
   la boucle se raccorde (même pose à t = 0 et t = durée), le corps ne « fond » pas aux articulations ?

## Deux techniques, à combiner

**SDF (`Sdf`, organique)** : on assemble des formes douces, puis `.mesh(détail)`.
- Primitives : `sphere(r, c)`, `ellipsoid(rayons, c)`, `cuboid(taille, c)`, `round_cuboid(taille, rayon, c)`,
  `capsule(a, b, r, c)`, `tapered_capsule(a, b, ra, rb, c)`, `cylinder(r, h, c)`, `cone(r_bas, r_haut, h, c)`,
  `torus(R, r, c)`, `above(h, c)`, `below(h, c)` (demi-espaces pour couper à plat). Toutes centrées.
- Booléens : `union`, `smooth_union(o, k)`, `subtract`, `smooth_subtract(o, k)`, `intersect`, `smooth_intersect(o, k)`.
  `k` = taille du congé en mètres (0.02 net, 0.1 très fondu). La surface creusée prend la couleur de l'outil.
- Transformations : `translate`, `rotate_x/y/z(deg)`, `scale(s)`, `stretch(vec3)`, `mirror_x()` (symétrie),
  `round(r)`, `shell(épaisseur)`, `twist_y(deg/m)`, `displace(|p| ...)`.
- Couleur : `paint(c)`, `paint_fn(|p, c| ...)` (dégradés, bruit, zones).
- `détail` : 64 brouillon, 120 à 160 normal, 200+ fin. Les triangles montent vite (×4 quand le détail double).
- Personnage : modéliser la moitié X > 0 puis `.mirror_x()`. Membres en `capsule`/`tapered_capsule`, fusion `k` ≈ 0.05.

**Maillages (`Mesh`, low poly et objets durs)** :
- Primitives : `Mesh::cuboid`, `plane`, `cylinder(r_bas, r_haut, h, segments, c)` (cône si r_haut = 0),
  `uv_sphere`, `icosphere(r, subdiv, c)` (0-1 = low poly), `torus`, `lathe(profil, segments, c)`
  (révolution, profil (rayon, hauteur) de bas en haut, commencer/finir au rayon 0), `extrude(contour_xz, h, c)`.
- Opérations : `+` (fusion), `translate`, `rotate_x/y/z`, `scale`, `symmetrize_x`, `jitter(amp, graine)`,
  `displace`, `flat()` (facettes low poly), `smooth()`, `paint`, `paint_fn(|p, n, c| ...)` (ex. herbe si `n.y > 0.9`).

**Assembler** : `Model::new("nom").part("corps", m1).part_mat("roue", m2, &mat).save()`.
Une partie = un nœud dans le .glb, animable séparément dans le jeu (roues, portes, bras).

## Textures et matériaux

- UV à l'échelle du monde : 1 unité UV = 1 m. Toutes les primitives ont des UV ; les maillages SDF
  et les icosphères reçoivent une projection boîte automatique. `.uv_box()` après une transformation
  pour recaler les UV sur le monde (les briques se raccordent entre pièces). `.uv_scale(s)`, `.uv_offset(v)`.
- Textures prêtes (1 m², raccordables, couleur + relief) : `bricks(brique, mortier, graine)`,
  `planks(bois, g)`, `cobblestone(pierre, joint, g)`, `grass(base, g)`, `rock(base, g)`,
  `metal_plate(base, g)`, `shingles(couleur, g)`, `mottled(a, b, échelle, g)`, `checker(a, b, n)` (vérifier les UV).
- Sur mesure : `TextureSet::from_fn(nom, 512, relief, |u, v| (couleur, hauteur))` avec les bruits
  raccordables `tile_noise`, `tile_fbm`, `tile_voronoi` et `smoothstep`. Image perso : `Texture::load("x.png")`.
- Matériau : `Material::new("nom").textures(&set).roughness(r).metallic(m).emissive(c).color(teinte)
  .normal_strength(s).double_sided(b)`. Les couleurs de sommets teintent la texture (blanc = texture pure).
- Repères : bois/pierre rugosité 0.75 à 0.9 ; métal `metallic` 0.5 à 1 et rugosité 0.3 à 0.5 ;
  vitre éclairée = `emissive`. Deux matériaux de même nom = le même à l'export.

## Animation

Toutes les animations sont des `Clip` ajoutés par `.animation(clip)`. Les valeurs sont relatives à la
pose de repos. Une seule piste rotation/déplacement/échelle par nœud et par clip.
- `Clip::new("marche", durée)` puis `.rotate(nœud, axe, &[(t, degrés)])`, `.rotate_fn(nœud, axe, |t| deg)`,
  `.rotate_euler_fn(nœud, |t| vec3(x, y, z))` (plusieurs axes), `.translate(_fn)`, `.scale(_fn)`.
- Boucle : utiliser `sin(t / durée * TAU)` pour que t = 0 et t = durée coïncident.
- Sens : le modèle regarde +Z. Rotation X négative = membre vers l'avant ; genou qui plie = X positive.
  Côté gauche du personnage = +X.

**Pièces articulées (robots, véhicules, portes)** : `.part_mat(...)` en coordonnées du monde, puis
`.attach("avant_bras", "bras", coude_monde)` (pivot = articulation) ou `.pivot("bassin", p)` pour une
racine. `.empty(nom, parent, pos)` crée un groupe sans maillage.

**Squelette (personnages, créatures organiques)** :
1. Modéliser le corps entier en pose de repos (bras en « A », écartés du corps, jambes séparées).
2. Déclarer les os, parents d'abord : `.bone("cuisse_g", Some("bassin"), tête, queue)`. La tête de l'os
   est l'articulation, la queue le bout. Suivre le milieu des membres.
3. `.skinned_part("corps", mesh, &mat)` : poids automatiques (os le plus proche, fondu aux articulations).
4. Si le corps se déforme mal : rapprocher l'os du centre du membre, ajouter un os, ou écarter les membres.
- Des pièces rigides peuvent suivre un os : `.part_mat("chapeau", m, &mat).attach("chapeau", "tete", p)`.

## Utilitaires

- Couleurs : `hex(0xd6352b)`, `rgb(214, 53, 43)` (sRGB, comme un logiciel de dessin).
- Bruit : `fbm(p * fréquence, octaves, graine)` ∈ [-1, 1], `value_noise`, `hash3`.
- Rendu d'une vue seule : `render(&mesh, &View::THREE_QUARTER, 768, wire)` ; `View::BACK_THREE_QUARTER` pour le dos.

## Conventions

- Y en haut, unités en mètres, avant du modèle vers +Z, base posée en y = 0.
- Budgets indicatifs : accessoire 300 à 2 000 triangles, personnage low poly 1 500 à 5 000, décor héros SDF ≤ 100 000.
- Le .glb contient tout (maillages, matériaux, textures PNG, tangentes, squelette, animations) : se charge
  tel quel dans Three.js, Godot, Unity, Unreal, Blender.
- Valider un .glb : validateur officiel Khronos (`npm i gltf-validator`), 0 erreur et 0 avertissement attendus.
- Rendu : Magenta = face vue de dos (sauf matériau `double_sided`).
- Ne pas reproduire des personnages ou objets protégés d'autres jeux : créer des designs originaux.

## Exemples de référence

- `examples/champignon.rs` : SDF, unions douces, taches placées en spirale dorée, bruit, îlot.
- `examples/arbre_lowpoly.rs` : maillages, `flat()`, `jitter`, coloration par normale, plusieurs parties.
- `examples/ruines.rs` : même scène que `blender/ruines.py`, pour comparer.
- `examples/maison.rs` : textures (briques, tuiles, bois, pavés, herbe), vitres émissives, porte animée.
- `examples/robot.rs` : pièces articulées en métal, animations marche + salut.
- `examples/creature.rs` : SDF + squelette à poids automatiques, animations marche + coucou.
