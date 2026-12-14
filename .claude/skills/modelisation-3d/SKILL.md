---
name: modelisation-3d
description: Modéliser, texturer et animer des objets, personnages, décors et accessoires 3D en code Rust avec le moteur depht3d du dépôt (SDF + maillages, textures procédurales PBR, pièces articulées, squelettes, rendu PNG/GIF pour se relire, export .glb pour le jeu). À utiliser dès que Rémi demande un modèle 3D, un asset de jeu, un décor, un personnage, une texture, une animation, ou d'améliorer/corriger un modèle existant.
---

# Modélisation 3D avec depht3d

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
- `examples/maison.rs` : textures (briques, tuiles, bois, pavés, herbe), vitres émissives, porte animée.
- `examples/robot.rs` : pièces articulées en métal, animations marche + salut.
- `examples/creature.rs` : SDF + squelette à poids automatiques, animations marche + coucou.
