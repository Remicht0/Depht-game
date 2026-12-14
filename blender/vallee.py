"""Niveau « La vallée » : falaises, temple à colonnade, arche-portail, maison en ruine,
forêt morte, corniche à escalader, jardin de statues.

    .venv/bin/python blender/vallee.py [dossier_sortie]

Écrit <sortie>/vallee_brut.glb (à compresser avec gltfpack) et jeu/assets/vallee.json
(carte des hauteurs pour les collisions + points de gameplay). Coordonnées du jeu : Y en haut,
le joueur part au sud (z > 0) et regarde le nord (-z).
"""
import base64
import json
import os
import struct
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from outils import *  # noqa: E402,F403

ARGS = [a for a in sys.argv[1:] if not a.startswith("--")]
OUT = ARGS[0] if ARGS else "out"
os.makedirs(OUT, exist_ok=True)
t0 = time.time()
sc = vider()

TEMPLE = (0.0, -4.0)
MARCHE_H = 0.35
DALLE = 3 * MARCHE_H  # hauteur du dessus du temple au-dessus du sol


def smoothstep(a, b_, x):
    t = max(0.0, min(1.0, (x - a) / (b_ - a)))
    return t * t * (3 - 2 * t)


def sol(x, z):
    """Hauteur du terrain (jeu)."""
    p = Vector((x, z, 0.0))
    h = 0.6 * fbm(p * 0.06, 4, 1) + 0.06 * fbm(p * 0.7, 3, 2)
    h *= smoothstep(7.5, 12.0, math.hypot(x - TEMPLE[0], z - TEMPLE[1]))
    r = math.hypot(x, z)
    a = math.atan2(z, x)
    bord = 25.0 + 2.5 * fbm(Vector((math.cos(a) * 3, math.sin(a) * 3, 0)), 3, 5)
    h += smoothstep(bord - 3, bord + 4, r) * (7 + 3 * fbm(p * 0.1, 3, 6))
    return h


def pose(x, z, dy=0.0):
    return b(x, sol(x, z) + dy, z)


visibles = []   # exportés
solides = []    # utilisés pour les collisions
familles = {}   # nom de famille -> ratio de simplification


def ranger(o, famille, solide=True, visible=True):
    o["famille"] = famille
    if visible:
        visibles.append(o)
    if solide:
        solides.append(o)
    return o


def variante(fabrique):
    """Fabrique un objet modèle, garde son maillage, retire l'objet."""
    o = fabrique()
    me = o.data
    me.use_fake_user = True
    bpy.data.objects.remove(o)
    return me


al = Alea(2024)

# ---------------- terrain ----------------
bm = bmesh.new()
bmesh.ops.create_grid(bm, x_segments=400, y_segments=400, size=32)
for v in bm.verts:
    v.co.z = sol(v.co.x, -v.co.y)
terrain = ranger(depuis_bmesh("terrain", bm), "terrain")
lisse(terrain)
print(f"terrain {time.time() - t0:.1f} s")

# ---------------- modèles réutilisés ----------------
BLOCS = [variante(lambda k=k: bloc(f"v_bloc_{k}", (1.0, 0.55, 0.5), 100 + k, voxel=0.025)) for k in range(8)]
DALLES = [variante(lambda k=k: bloc(f"v_dalle_{k}", (1.6, 0.8, 0.35), 200 + k, coupes=4, voxel=0.03)) for k in range(5)]


def tambour(nom, graine, casse=False, h=0.62, r=0.42):
    """Tambour de colonne cannelé (20 cannelures)."""
    n_th, n_z = 120, 14
    verts, faces = [], []
    for j in range(n_z):
        z = h * j / (n_z - 1)
        for i in range(n_th):
            th = i / n_th * math.tau
            s = (th / math.tau * 20.0) % 1.0 - 0.5
            rr = r - 0.035 * math.sqrt(max(0.0, 0.25 - s * s)) * 2.0
            verts.append((rr * math.cos(th), rr * math.sin(th), z))
    for j in range(n_z - 1):
        for i in range(n_th):
            a, c = j * n_th + i, j * n_th + (i + 1) % n_th
            faces.append((a, c, c + n_th, a + n_th))
    faces.append(tuple(reversed(range(n_th))))
    faces.append(tuple((n_z - 1) * n_th + i for i in range(n_th)))
    me = bpy.data.meshes.new(nom)
    me.from_pydata(verts, [], faces)
    o = objet(nom, me)
    bm = bmesh.new()
    bm.from_mesh(me)
    if casse:
        fracturer(bm, 3, graine, 0.55, centre=Vector((0, 0, h * 0.3)), haut_seul=True)
    fracturer(bm, 4, graine + 50, 0.06, centre=Vector((0, 0, h * 0.5)))
    bm.to_mesh(me)
    bm.free()
    finir_pierre(o, 0.016, 0.002, 0.004)
    return o


TAMBOURS = [variante(lambda k=k: tambour(f"v_tambour_{k}", 300 + k)) for k in range(5)]
CASSES = [variante(lambda k=k: tambour(f"v_casse_{k}", 400 + k, casse=True)) for k in range(4)]


def echine():
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, segments=64, radius1=0.39, radius2=0.62, depth=0.28)
    bmesh.ops.translate(bm, vec=(0, 0, 0.14), verts=bm.verts)
    fracturer(bm, 3, 77, 0.05)
    o = depuis_bmesh("v_echine", bm)
    finir_pierre(o, 0.018, 0.002, 0.005)
    return o


ECHINE = variante(echine)
ABAQUE = variante(lambda: bloc("v_abaque", (1.3, 1.3, 0.24), 88, voxel=0.025))
ROCHES = [variante(lambda k=k: rocher(f"v_roche_{k}", (1.0, 0.85 + 0.1 * (k % 3), 0.8), 500 + k, voxel=0.05)) for k in range(6)]
CAILLOUX = [variante(lambda k=k: rocher(f"v_caillou_{k}", (1.0, 0.8, 0.55), 600 + k, coupes=9, voxel=0.07)) for k in range(6)]
for me in CAILLOUX:
    me.transform(Matrix.Scale(0.14, 4))
print(f"modèles {time.time() - t0:.1f} s")


def placer(me, nom, p, rz=0.0, echelle=(1, 1, 1), famille="pierre", solide=True, rot=None):
    o = lier(nom, me, p, rz, echelle)
    if rot is not None:
        o.rotation_euler = rot
    return ranger(o, famille, solide)


# ---------------- temple ----------------
tx, tz = TEMPLE
for i in range(3):
    demi = 6.5 - 0.8 * i
    suivant = demi - 0.8
    y = MARCHE_H * i
    # dalles de 1,6 x 0,8 m posées en appareil alterné ; les gradins bas ne gardent que leur pourtour
    for r in range(int(round(2 * demi / 0.8))):
        z = tz - demi + 0.4 + 0.8 * r
        x0 = -demi - (0.8 if r % 2 else 0.0)
        while x0 < demi - 0.05:
            xa, xb = max(x0, -demi), min(x0 + 1.6, demi)
            x0 += 1.6
            if xb - xa < 0.3:
                continue
            xm = (xa + xb) / 2
            if i < 2 and abs(xm) < suivant - 0.6 and abs(z - tz) < suivant - 0.6:
                continue
            me = DALLES[int(al.f() * len(DALLES))]
            placer(me, "dalle", b(tx + xm, y + MARCHE_H * 0.5 - 0.01 + al.entre(-0.012, 0.012), z),
                   al.entre(-0.015, 0.015) + (math.pi if al.f() < 0.5 else 0), ((xb - xa) / 1.6 * 1.01, 1.02, 1.0))
haut = DALLE


def colonne(x, z, tambours, casse, chapiteau=False):
    y = haut
    for k in range(tambours):
        dernier = k == tambours - 1
        me = CASSES[int(al.f() * len(CASSES))] if (dernier and casse) else TAMBOURS[int(al.f() * len(TAMBOURS))]
        placer(me, "tambour", b(x + al.entre(-0.015, 0.015), y, z + al.entre(-0.015, 0.015)), al.entre(0, math.tau))
        y += 0.62
    if chapiteau and not casse:
        placer(ECHINE, "echine", b(x, y, z), 0.0, famille="pierre", solide=False)
        placer(ABAQUE, "abaque", b(x, y + 0.28 + 0.12, z), al.entre(-0.03, 0.03), solide=False)
        y += 0.52
    return y


cols = []
for c in range(4):
    for r in range(4):
        if 0 < c < 3 and 0 < r < 3:
            continue
        cols.append((tx - 4.2 + 2.8 * c, tz - 4.2 + 2.8 * r))
hauteurs_col = {}
for k, (x, z) in enumerate(cols):
    entiere = k in (0, 1, 4)
    n = 7 if entiere else 1 + int(al.f() * 5)
    hauteurs_col[(x, z)] = colonne(x, z, n, casse=not entiere, chapiteau=entiere)
# architrave entre deux colonnes entières (côté ouest, nord)
(xa, za), (xb, zb) = cols[0], cols[1]
y_arch = hauteurs_col[cols[0]]
placer(BLOCS[3], "architrave", b((xa + xb) / 2, y_arch + 0.3, (za + zb) / 2), math.atan2(-(zb - za), xb - xa), (3.4, 1.4, 1.2), solide=False)

# tambours tombés autour du temple
for k in range(9):
    ang = al.entre(0, math.tau)
    d = al.entre(6.8, 9.5)
    x, z = tx + math.cos(ang) * d, tz + math.sin(ang) * d
    me = TAMBOURS[k % len(TAMBOURS)] if k % 3 else CASSES[k % len(CASSES)]
    o = placer(me, "tambour_tombe", pose(x, z, 0.4), rot=(math.pi / 2 + al.entre(-0.1, 0.1), 0, al.entre(0, math.tau)))

# autel et socles
placer(BLOCS[0], "autel", b(tx, haut + 0.45, tz), 0.0, (1.6, 2.9, 1.8))
socles = []
for k in range(5):
    ang = math.radians(-90 + (k - 2) * 38)  # arc ouvert vers le sud
    x, z = tx + math.cos(ang) * 2.5 * -1, tz - math.sin(ang) * 2.5
    x = tx + math.sin(math.radians((k - 2) * 38)) * 2.5
    z = tz + math.cos(math.radians((k - 2) * 38)) * 2.5
    placer(BLOCS[k % 8], "socle", b(x, haut + 0.45, z), 0.0, (0.5, 0.9, 1.8))
    placer(DALLES[k % 5], "socle_dessus", b(x, haut + 0.96, z), 0.0, (0.45, 0.9, 0.35))
    socles.append((x, haut + 1.14, z))

# ---------------- arche-portail (nord du temple) ----------------
za_ = tz - 2.9
for cote in (-1, 1):
    for k in range(4):
        placer(BLOCS[(k + (cote > 0) * 3) % 8], "pilier", b(tx + cote * 1.6, haut + 0.325 + 0.65 * k, za_), al.entre(-0.02, 0.02), (0.8, 1.45, 1.3))
y_naiss = haut + 2.6


def claveau(k, n=9, r1=1.2, r2=2.0, ep=0.8):
    a0, a1 = math.pi * k / n, math.pi * (k + 1) / n
    bm = bmesh.new()
    pts = []
    for (r, s) in ((r1, 1), (r2, -1)):
        arc = [(a0 + (a1 - a0) * t / 4) for t in range(5)]
        if s < 0:
            arc = arc[::-1]
        pts += [(r * math.cos(a), r * math.sin(a)) for a in arc]
    av = [bm.verts.new((x, -ep / 2, y)) for x, y in pts]
    ar = [bm.verts.new((x, ep / 2, y)) for x, y in pts]
    bm.faces.new(av)
    bm.faces.new(list(reversed(ar)))
    m = len(pts)
    for i in range(m):
        bm.faces.new((av[i], ar[i], ar[(i + 1) % m], av[(i + 1) % m]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
    bmesh.ops.bevel(bm, geom=bm.edges[:], offset=0.03, segments=2, affect="EDGES", profile=0.5)
    c = Vector((sum(x for x, _ in pts) / m, 0, sum(y for _, y in pts) / m))
    fracturer(bm, 3, 700 + k, 0.05, centre=c)
    o = depuis_bmesh(f"claveau_{k}", bm)
    finir_pierre(o, 0.02, 0.002, 0.005)
    return o


for k in range(9):
    o = claveau(k)
    o.location = b(tx, y_naiss, za_)
    ranger(o, "claveau", solide=False)
portail = {"centre": [tx, haut + 1.9, za_ + 0.05], "largeur": 2.4, "hauteur": 3.8, "naissance": y_naiss}

# ---------------- maison en ruine (est) ----------------


def mur(x0, z0, x1, z1, assises, graine, portes=(), tomber=0.25):
    """Mur de blocs en appareil alterné, sommet ruiné, quelques blocs tombés au pied."""
    rnd = Alea(graine)
    long = math.hypot(x1 - x0, z1 - z0)
    ux, uz = (x1 - x0) / long, (z1 - z0) / long
    ang = math.atan2(-uz, ux)
    nb = max(1, round(long / 1.0))
    lb = long / nb
    for a in range(assises):
        decal = 0.5 if a % 2 else 0.0
        k = -1 if decal else 0
        while k < nb:
            t0_, t1_ = max(0.0, (k + decal) * lb), min(long, (k + 1 + decal) * lb)
            k += 1
            if t1_ - t0_ < 0.2:
                continue
            tm = (t0_ + t1_) / 2
            if any(p0 <= tm <= p1 for p0, p1 in portes) and a < 4:
                continue
            ruine = 0.35 + 0.65 * (0.5 + 0.5 * fbm(Vector((x0 + ux * tm, z0 + uz * tm, graine)) * 0.35, 2, graine))
            if a >= assises * ruine:
                if rnd.f() < tomber and a < assises * ruine + 2:  # bloc tombé au pied du mur
                    cote = 1 if rnd.f() < 0.5 else -1
                    xf = x0 + ux * tm - uz * cote * rnd.entre(0.8, 1.8)
                    zf = z0 + uz * tm + ux * cote * rnd.entre(0.8, 1.8)
                    placer(BLOCS[int(rnd.f() * 8)], "bloc_tombe", pose(xf, zf, 0.2),
                           rot=(rnd.entre(-0.4, 0.4), rnd.entre(-0.4, 0.4), rnd.entre(0, math.tau)))
                continue
            x, z = x0 + ux * tm, z0 + uz * tm
            base = min(sol(x0 + ux * t0_, z0 + uz * t0_), sol(x0 + ux * t1_, z0 + uz * t1_)) - 0.15
            placer(BLOCS[int(rnd.f() * 8)], "bloc", b(x + rnd.entre(-0.02, 0.02), base + 0.25 + 0.5 * a, z + rnd.entre(-0.02, 0.02)),
                   ang + rnd.entre(-0.03, 0.03), ((t1_ - t0_) * 0.99, 1.0, 1.0))


E = (16.0, 2.0)
mur(11.5, -1.5, 20.5, -1.5, 6, 11, portes=[(3.6, 5.2)])     # nord
mur(20.5, -1.5, 20.5, 5.5, 6, 12)                             # est
mur(20.5, 5.5, 11.5, 5.5, 5, 13, portes=[(3.8, 5.2)])         # sud
mur(11.5, 5.5, 11.5, -1.5, 4, 14, portes=[(2.8, 4.2)])        # ouest
mur(16.0, -1.5, 16.0, 2.2, 5, 15)                             # cloison

# ---------------- forêt morte (ouest) ----------------
arbres = []
for k, (x, z, h, r) in enumerate([(-17, 6, 3.0, 0.42), (-13.5, 2.5, 2.4, 0.3), (-19.5, 1.5, 2.6, 0.33), (-15.5, 10, 2.2, 0.28),
                                   (-21, 8.5, 2.5, 0.3), (-11.5, 7, 2.0, 0.26), (-18.5, -3, 2.7, 0.34), (6.5, 14, 2.3, 0.3),
                                   (-4.5, -14, 2.6, 0.32)]):
    o = arbre(f"arbre_{k}", 40 + k * 7, h, r, 6 if r > 0.3 else 5)
    o.location = pose(x, z)
    o.rotation_euler.z = al.entre(0, math.tau)
    ranger(o, "arbre", solide=False)
    arbres.append((x, z, r))

# ---------------- corniche à escalader (nord-est) ----------------
for k, (x, z, rr, dessus) in enumerate([(11.5, -12.5, (1.7, 1.5, 1.0), 0.8), (13.4, -14.6, (1.9, 1.7, 1.5), 1.6), (15.6, -16.9, (2.3, 2.1, 2.1), 2.4)]):
    frac = 0.78
    o = rocher(f"corniche_{k}", rr, 800 + k, dessus_plat=frac, voxel=0.04)
    haut_local = -rr[2] + 2 * rr[2] * frac
    o.location = pose(x, z, dessus - haut_local)
    ranger(o, "roche")
corniche_dessus = (15.6, sol(15.6, -16.9) + 2.4, -16.9)

# ---------------- alcôve rocheuse (nord-ouest) ----------------
for k in range(6):
    ang = math.radians(60 + k * 52)
    x, z = -15.0 + math.cos(ang) * 3.4, -16.0 + math.sin(ang) * 3.4
    s = al.entre(2.2, 2.9)
    placer(ROCHES[k % 6], "alcove", pose(x, z, s * 0.35), al.entre(0, math.tau), (s, s, s * 1.25), famille="roche")

# ---------------- falaises : grosses roches au pied des parois ----------------
for k in range(44):
    ang = k / 44 * math.tau + al.entre(-0.05, 0.05)
    d = al.entre(24.5, 28.5)
    x, z = math.cos(ang) * d, math.sin(ang) * d
    s = al.entre(2.6, 5.0)
    placer(ROCHES[int(al.f() * 6)], "falaise", pose(x, z, s * 0.15), al.entre(0, math.tau), (s, s * al.entre(0.8, 1.2), s * al.entre(0.9, 1.6)), famille="roche")

# rochers isolés
for k, (x, z, s) in enumerate([(-6, 3, 1.3), (7, 9, 1.0), (-9, -8, 1.6), (9, -6, 0.9), (3, 15, 0.8), (-3, 12, 0.7), (21, 12, 1.4), (-22, -10, 1.8)]):
    placer(ROCHES[k % 6], "rocher", pose(x, z, s * 0.2), al.entre(0, math.tau), (s, s, s * 0.8), famille="roche")

# ---------------- jardin de statues (sud-ouest) ----------------
statues = []
for k, (x, z, rot) in enumerate([(-12.6, 11.2, 110.0), (-6.4, 15.0, -168.0), (-2.4, 6.6, -62.0)]):  # en cercle, tournées vers le Noyau
    y = sol(x, z)
    placer(BLOCS[k], "piedestal", b(x, y + 0.3, z), math.radians(rot), (1.1, 2.0, 1.6))
    statues.append({"position": [x, y + 0.55, z], "rotation": rot})

# ---------------- cailloux ----------------
rnd = Alea(9)
n = 0
while n < 420:
    x, z = rnd.entre(-24, 24), rnd.entre(-24, 24)
    if math.hypot(x, z) > 24 or (abs(x - tx) < 7 and abs(z - tz) < 7):
        continue
    s = rnd.entre(0.4, 1.8) ** 1.5
    placer(CAILLOUX[int(rnd.f() * 6)], "caillou", pose(x, z, 0.02 * s), rnd.entre(0, math.tau), (s, s, s), famille="caillou", solide=s > 1.3)
    n += 1
print(f"placement {time.time() - t0:.1f} s, {len(visibles)} objets")

# ---------------- simplification pour le temps réel ----------------
# La DA thermique lisse ne montre pas le grain de surface : seules les silhouettes comptent.
ratios = {"terrain": 0.22, "roche": 0.25, "pierre": 0.13, "tambour": 0.16, "tambour_tombe": 0.16, "claveau": 0.3,
          "arbre": 0.12, "caillou": 0.07}
faits = set()
for o in visibles:
    if o.data.name in faits:
        continue
    faits.add(o.data.name)
    decimer(o.data, ratios.get(o["famille"], 0.4))
uniques = {o.data.name: o.data for o in visibles}
print(f"simplifié : {sum(tris(m) for m in uniques.values())} triangles uniques, {len(uniques)} maillages")

# ---------------- carte des hauteurs (collisions) ----------------
# Objets de collision invisibles : troncs d'arbres et statues.
invisibles = []
for x, z, r in arbres:
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, segments=12, radius1=r * 1.1, radius2=r * 1.1, depth=2.4)
    o = depuis_bmesh("col_tronc", bm)
    o.location = pose(x, z, 1.0)
    invisibles.append(o)
for s in statues:
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, segments=12, radius1=0.5, radius2=0.5, depth=2.4)
    o = depuis_bmesh("col_statue", bm)
    o.location = b(s["position"][0], s["position"][1] + 1.2, s["position"][2])
    invisibles.append(o)

import numpy as np  # noqa: E402

dg = bpy.context.evaluated_depsgraph_get()
tout_v, tout_t, decal = [], [], 0
for o in solides + invisibles:
    me = o.data
    me.calc_loop_triangles()
    v = np.empty(len(me.vertices) * 3, dtype=np.float64)
    me.vertices.foreach_get("co", v)
    v = v.reshape(-1, 3)
    m = np.array(o.matrix_world)
    v = v @ m[:3, :3].T + m[:3, 3]
    t = np.empty(len(me.loop_triangles) * 3, dtype=np.int64)
    me.loop_triangles.foreach_get("vertices", t)
    tout_v.append(v)
    tout_t.append(t.reshape(-1, 3) + decal)
    decal += len(v)
V = np.concatenate(tout_v)
T = np.concatenate(tout_t)
arbre_bvh = BVHTree.FromPolygons(V.tolist(), T.tolist())
TAILLE, N = 64.0, 513
pas = TAILLE / (N - 1)
h = np.zeros((N, N), dtype=np.float64)
for j in range(N):
    z = -TAILLE / 2 + j * pas
    for i in range(N):
        x = -TAILLE / 2 + i * pas
        depart = sol(x, z) + 6.0
        co, nrm, _, _ = arbre_bvh.ray_cast(b(x, depart, z), Vector((0, 0, -1)), 12.0)
        if co is None:
            h[j, i] = 60.0
        elif nrm.z < 0:  # départ à l'intérieur d'un rocher : infranchissable
            h[j, i] = depart
        else:
            h[j, i] = co.z
for o in invisibles:
    bpy.data.objects.remove(o)
print(f"carte des hauteurs {time.time() - t0:.1f} s")

mm = np.clip(np.round((h + 10.0) * 1000.0), 0, 65535).astype("<u2")
noyaux = [
    (-16.2, 6.9),                  # forêt, entre les racines du grand arbre
    (17.6, 3.4),                   # maison en ruine, pièce est
    None,                          # corniche
    (-15.0, -16.0),                # alcôve
    (-7.6, 9.4),                   # jardin des statues
]
pts_noyaux = []
for k, p in enumerate(noyaux):
    if p is None:
        pts_noyaux.append([corniche_dessus[0], corniche_dessus[1] + 0.6, corniche_dessus[2]])
    else:
        i, j = round((p[0] + 32) / pas), round((p[1] + 32) / pas)
        pts_noyaux.append([p[0], float(h[j, i]) + 0.6, p[1]])
donnees = {
    "carte": {"taille": TAILLE, "n": N, "origine": -TAILLE / 2, "decalage": 10.0, "echelle": 0.001,
              "hauteurs": base64.b64encode(mm.tobytes()).decode()},
    "depart": {"position": [0.0, sol(0, 19.5), 19.5], "cap": 0.0},
    "noyaux": pts_noyaux,
    "autel": [tx, haut, tz],
    "socles": [list(s) for s in socles],
    "portail": portail,
    "statues": statues,
    "gardiens": [
        {"chemin": [[16, 9], [22, -4], [10, -10], [5, 4], [9, 12]]},
        {"chemin": [[-12, 13], [-21, -1], [-14, -10], [-6, -9], [-4, 4]]},
    ],
}
with open(os.path.join("jeu", "assets", "vallee.json"), "w") as f:
    json.dump(donnees, f)

taille = exporter(os.path.join(OUT, "vallee_brut.glb"), visibles)
print(f"fini en {time.time() - t0:.1f} s : {len(visibles)} objets, vallee_brut.glb {taille / 1e6:.1f} Mo")
