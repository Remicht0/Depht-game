"""Objets du jeu : le Noyau (cristal chaud à rapporter à l'autel).

    .venv/bin/python blender/objets.py [dossier_sortie]

Écrit <sortie>/noyau.glb : nœuds « cristal », « anneau_a », « anneau_b » (animés dans le jeu).
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from outils import *  # noqa: E402,F403

ARGS = [a for a in sys.argv[1:] if not a.startswith("--")]
OUT = ARGS[0] if ARGS else "out"
os.makedirs(OUT, exist_ok=True)
vider()

# cristal : bipyramide hexagonale étirée, facettes cassées, petits cristaux satellites à la base
bm = bmesh.new()
haut, bas = bm.verts.new((0, 0, 0.3)), bm.verts.new((0, 0, -0.22))
anneau = [bm.verts.new((0.11 * math.cos(a), 0.11 * math.sin(a), 0.02 * math.sin(3 * a)))
          for a in (i / 6 * math.tau for i in range(6))]
for i in range(6):
    j = (i + 1) % 6
    bm.faces.new((anneau[i], anneau[j], haut))
    bm.faces.new((anneau[j], anneau[i], bas))
fracturer(bm, 6, 31, 0.12)
o = depuis_bmesh("cristal", bm)
pieces = [o]
for k, (ang, inc, l) in enumerate(((0.4, 0.5, 0.14), (2.3, 0.6, 0.11), (4.1, 0.45, 0.12))):
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, segments=5, radius1=0.035, radius2=0.0, depth=l)
    bmesh.ops.translate(bm, vec=(0, 0, l / 2), verts=bm.verts)
    m = Matrix.Translation((0.06 * math.cos(ang), 0.06 * math.sin(ang), -0.12)) @ Matrix.Rotation(inc, 4, Vector((-math.sin(ang), math.cos(ang), 0)))
    bmesh.ops.transform(bm, matrix=m, verts=bm.verts)
    p = depuis_bmesh(f"eclat_{k}", bm)
    pieces.append(p)
# fusionne les éclats dans le cristal
bm = bmesh.new()
for p in pieces:
    tmp = p.data.copy()
    tmp.transform(p.matrix_world)
    bm.from_mesh(tmp)
    bpy.data.meshes.remove(tmp)
for p in pieces[1:]:
    bpy.data.objects.remove(p)
bm.to_mesh(o.data)
bm.free()
objets = [o]
for nom, r, ep in (("anneau_a", 0.24, 0.012), ("anneau_b", 0.31, 0.009)):
    bm = bmesh.new()
    n, m = 48, 6
    rings = []
    for i in range(n):
        a = i / n * math.tau
        c = Vector((r * math.cos(a), r * math.sin(a), 0))
        rings.append([bm.verts.new(c + (c.normalized() * math.cos(b_) + Vector((0, 0, 1)) * math.sin(b_)) * ep * (1 + 0.6 * (i % 6 == 0)))
                      for b_ in (j / m * math.tau for j in range(m))])
    for i in range(n):
        for j in range(m):
            bm.faces.new((rings[i][j], rings[(i + 1) % n][j], rings[(i + 1) % n][(j + 1) % m], rings[i][(j + 1) % m]))
    objets.append(depuis_bmesh(nom, bm))
for x in objets:
    lisse(x) if x.name != "cristal" else None
taille = exporter(os.path.join(OUT, "noyau.glb"), objets)
print(f"noyau.glb {taille / 1e3:.0f} ko, {sum(tris(x.data) for x in objets)} triangles")
