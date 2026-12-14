"""Scène de comparaison « ruines » modélisée avec Blender (bpy, sans interface).

Même recette que examples/ruines.rs : terrain, 3 rochers, 2 colonnes cannelées brisées
sur socle, 2 tambours tombés, un arbre mort, 3 marches. Coordonnées du jeu (glTF, Y en haut) :
un point (x, y, z) du jeu est (x, -z, y) dans Blender (Z en haut).

    python blender/ruines.py [dossier_sortie] [--rendu] [--gros-plans] [--jeu]

Écrit ruines_blender.glb ; avec --rendu, ruines_blender_cycles.png (rendu réaliste Cycles) ;
avec --jeu, ruines_jeu.glb (maillages simplifiés pour le temps réel).
"""
import math
import os
import random
import sys
import time

import bpy  # doit précéder bmesh et mathutils
import bmesh
from mathutils import Matrix, Quaternion, Vector, noise

ARGS = [a for a in sys.argv[1:] if not a.startswith("--")]
OUT = ARGS[0] if ARGS else "out"
RENDU = "--rendu" in sys.argv
os.makedirs(OUT, exist_ok=True)
t0 = time.time()

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene


# ---------- outils ----------
def fbm(p, octaves=4, graine=0):
    """Bruit fractal dans [-1, 1] environ."""
    s, amp, norm, f = 0.0, 0.5, 0.0, 1.0
    off = Vector((graine * 17.3, graine * 31.7, graine * 9.1))
    for _ in range(octaves):
        s += amp * noise.noise(p * f + off, noise_basis="PERLIN_NEW")
        norm += amp
        amp *= 0.5
        f *= 2.0
    return s / norm


def sol(x, y):
    """Hauteur du terrain en (x, y) Blender."""
    p = Vector((x, y, 0.0))
    return 0.45 * fbm(p * 0.12, 5, 1) + 0.04 * fbm(p * 1.3, 4, 2) + 0.008 * fbm(p * 7.0, 3, 3)


def objet(nom, me, mat=None):
    o = bpy.data.objects.new(nom, me)
    scene.collection.objects.link(o)
    if mat:
        me.materials.append(mat)
    return o


def depuis_bmesh(nom, bm, mat=None):
    me = bpy.data.meshes.new(nom)
    bm.to_mesh(me)
    bm.free()
    return objet(nom, me, mat)


def figer(o):
    """Applique tous les modificateurs."""
    dg = bpy.context.evaluated_depsgraph_get()
    me = bpy.data.meshes.new_from_object(o.evaluated_get(dg))
    mats = list(o.data.materials)
    o.modifiers.clear()
    vieux = o.data
    o.data = me
    for m in mats:
        if m.name not in [x.name for x in me.materials if x]:
            me.materials.append(m)
    bpy.data.meshes.remove(vieux)


def lisse(o):
    for p in o.data.polygons:
        p.use_smooth = True


def texture(nom, kind, taille, **reglages):
    t = bpy.data.textures.new(nom, kind)
    t.noise_scale = taille
    for k, v in reglages.items():
        setattr(t, k, v)
    return t


def deplacer(o, tex, force, milieu=0.5, coords="LOCAL", ref=None):
    m = o.modifiers.new("Displace", "DISPLACE")
    m.texture = tex
    m.strength = force
    m.mid_level = milieu
    m.texture_coords = coords
    if ref:
        m.texture_coords_object = ref
    return m


def fracturer(bm, coupes, graine, portee=0.55, centre=Vector((0, 0, 0))):
    """Coupe le maillage par des plans aléatoires et rebouche : cassure nette comme de la vraie pierre."""
    rnd = random.Random(graine)
    for _ in range(coupes):
        n = Vector((rnd.uniform(-1, 1), rnd.uniform(-1, 1), rnd.uniform(-0.6, 1))).normalized()
        dmax = max((v.co - centre).dot(n) for v in bm.verts)
        co = centre + n * (dmax * (1.0 - rnd.uniform(0.05, portee)))
        geom = bm.verts[:] + bm.edges[:] + bm.faces[:]
        res = bmesh.ops.bisect_plane(bm, geom=geom, plane_co=co, plane_no=n, clear_outer=True)
        bord = [e for e in res["geom_cut"] if isinstance(e, bmesh.types.BMEdge)]
        if bord:
            bmesh.ops.holes_fill(bm, edges=bord)
    bmesh.ops.triangulate(bm, faces=bm.faces[:])


def finir_pierre(o, voxel, grain, ondulation, graine, fissures=0.0):
    """Remaille uniforme, arêtes légèrement émoussées, fissures, grain fin."""
    rem = o.modifiers.new("Remesh", "REMESH")
    rem.mode, rem.voxel_size = "VOXEL", voxel
    lis = o.modifiers.new("Emousse", "CORRECTIVE_SMOOTH")
    lis.iterations, lis.factor, lis.use_only_smooth = 3, 0.5, True
    deplacer(o, texture(f"{o.name}_ondul", "CLOUDS", 0.35, noise_depth=2), ondulation)
    if fissures:
        erosion = texture(f"{o.name}_erosion", "DISTORTED_NOISE", 0.25, distortion=2.5)
        deplacer(o, erosion, fissures)
        deplacer(o, texture(f"{o.name}_alveoles", "CLOUDS", 0.08, noise_depth=3), fissures * 0.4)
    deplacer(o, texture(f"{o.name}_grain", "STUCCI", 0.03, turbulence=3.0), grain)
    figer(o)
    lisse(o)


def jeu(x, z, dy=0.0):
    """Position du jeu (x, z) posée sur le terrain, en coordonnées Blender."""
    return Vector((x, -z, sol(x, -z) + dy))


# ---------- matériaux (pour le rendu réaliste) ----------
def materiau(nom, c1, c2, echelle, rugo, relief):
    m = bpy.data.materials.new(nom)
    nt = m.node_tree
    bsdf = nt.nodes["Principled BSDF"]
    bruit = nt.nodes.new("ShaderNodeTexNoise")
    bruit.inputs["Scale"].default_value = echelle
    bruit.inputs["Detail"].default_value = 8
    ramp = nt.nodes.new("ShaderNodeValToRGB")
    ramp.color_ramp.elements[0].color = (*c1, 1)
    ramp.color_ramp.elements[1].color = (*c2, 1)
    nt.links.new(bruit.outputs["Fac"], ramp.inputs["Fac"])
    nt.links.new(ramp.outputs["Color"], bsdf.inputs["Base Color"])
    bsdf.inputs["Roughness"].default_value = rugo
    bump = nt.nodes.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = relief
    fin = nt.nodes.new("ShaderNodeTexNoise")
    fin.inputs["Scale"].default_value = echelle * 8
    nt.links.new(fin.outputs["Fac"], bump.inputs["Height"])
    nt.links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])
    return m


PIERRE = materiau("pierre", (0.16, 0.15, 0.13), (0.30, 0.28, 0.25), 3.0, 0.85, 0.35)
ROCHE = materiau("roche", (0.06, 0.06, 0.055), (0.17, 0.16, 0.15), 2.0, 0.9, 0.5)
ECORCE = materiau("ecorce", (0.025, 0.02, 0.016), (0.07, 0.055, 0.04), 6.0, 0.95, 0.6)
TERRE = materiau("terre", (0.06, 0.045, 0.03), (0.09, 0.085, 0.045), 0.8, 0.95, 0.4)


# ---------- terrain ----------
bm = bmesh.new()
bmesh.ops.create_grid(bm, x_segments=320, y_segments=320, size=12)
for v in bm.verts:
    v.co.z = sol(v.co.x, v.co.y)
terrain = depuis_bmesh("terrain", bm, TERRE)
lisse(terrain)


# ---------- rochers ----------
def rocher(nom, rayons, graine, coupes=14, voxel=0.018):
    """Bloc fracturé : sphère bosselée coupée par des plans, arêtes émoussées, grain."""
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=4, radius=1.0)
    for v in bm.verts:
        v.co *= 1.0 + 0.25 * fbm(v.co * 0.9, 3, graine)
    bmesh.ops.scale(bm, vec=Vector(rayons), verts=bm.verts)
    fracturer(bm, coupes, graine, 0.45)
    fracturer(bm, coupes * 2, graine + 1000, 0.07)  # éclats sur les arêtes
    o = depuis_bmesh(nom, bm, ROCHE)
    finir_pierre(o, voxel, 0.006 * max(rayons) ** 0.5, 0.03 * max(rayons), graine, 0.02 * max(rayons) ** 0.5)
    o.rotation_euler.z = math.radians(graine * 47)
    return o


for nom, x, z, r, g in [
    ("rocher_a", -3.6, -1.2, (1.3, 1.0, 0.9), 1),
    ("rocher_b", 4.2, -3.4, (1.7, 1.4, 1.2), 2),
    ("rocher_c", -1.2, 2.6, (0.55, 0.45, 0.35), 3),
]:
    rocher(nom, r, g).location = jeu(x, z, r[2] * 0.15)


# ---------- colonnes cannelées ----------
def fut(nom, r, h_casse, graine, n_th=180):
    """Fût à 20 cannelures, cassure irrégulière en haut, maillage fermé."""
    def casse(x, y):
        p = Vector((x, y, 0.0))
        return h_casse + 0.3 * fbm(p * 1.3, 3, graine) + 0.05 * fbm(p * 5.0, 3, graine + 1)

    def rayon(th, z):
        s = (th / math.tau * 20.0) % 1.0 - 0.5
        cannelure = math.sqrt(max(0.0, 0.25 - s * s)) * 2.0
        return r * (1.0 - 0.06 * min(z / 4.0, 1.0)) - 0.035 * cannelure

    n_z = max(8, int((h_casse + 0.4) / 0.02))
    verts, faces = [], []
    for j in range(n_z):
        t = j / (n_z - 1)
        for i in range(n_th):
            th = i / n_th * math.tau
            top = casse(r * math.cos(th), r * math.sin(th))
            z = t * top
            rr = rayon(th, z)
            verts.append((rr * math.cos(th), rr * math.sin(th), z))
    for j in range(n_z - 1):
        for i in range(n_th):
            a, b = j * n_th + i, j * n_th + (i + 1) % n_th
            faces.append((a, b, b + n_th, a + n_th))
    # chapeau cassé : anneaux concentriques à la hauteur de la cassure
    n_r = 24
    prev = [(n_z - 1) * n_th + i for i in range(n_th)]
    for k in range(1, n_r):
        rho = 1.0 - k / n_r
        ring = []
        for i in range(n_th):
            th = i / n_th * math.tau
            x, y = rho * r * math.cos(th) * 0.92, rho * r * math.sin(th) * 0.92
            ring.append(len(verts))
            verts.append((x, y, casse(x, y)))
        for i in range(n_th):
            faces.append((prev[i], prev[(i + 1) % n_th], ring[(i + 1) % n_th], ring[i]))
        prev = ring
    centre = len(verts)
    verts.append((0.0, 0.0, casse(0.0, 0.0)))
    for i in range(n_th):
        faces.append((prev[i], prev[(i + 1) % n_th], centre))
    faces.append(tuple(reversed(range(n_th))))  # fond plat
    me = bpy.data.meshes.new(nom)
    me.from_pydata(verts, [], faces)
    me.validate()
    o = objet(nom, me, PIERRE)
    # usure : grain fin + éclats
    bm = bmesh.new()
    bm.from_mesh(me)
    fracturer(bm, 4, graine + 50, 0.08, centre=Vector((0, 0, h_casse * 0.5)))
    bm.to_mesh(me)
    bm.free()
    finir_pierre(o, 0.012, 0.004, 0.006, graine)
    return o


def bloc(nom, taille, graine):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    bmesh.ops.scale(bm, vec=Vector(taille), verts=bm.verts)
    bmesh.ops.bevel(bm, geom=bm.edges[:], offset=0.03, segments=2, affect="EDGES", profile=0.5)
    fracturer(bm, 5, graine, 0.06)
    o = depuis_bmesh(nom, bm, PIERRE)
    finir_pierre(o, 0.012, 0.004, 0.008, graine)
    return o


for nom, x, z, h, g in [("colonne_1", 1.6, -2.2, 3.4, 5), ("colonne_2", -1.4, -4.6, 1.3, 6)]:
    bloc(f"{nom}_socle", (1.3, 1.3, 0.45), g).location = jeu(x, z, 0.1)
    fut(nom, 0.42, h, g).location = jeu(x, z, 0.32)

for i, (x, z, rot) in enumerate([(3.2, 0.3, 20.0), (4.3, 1.1, 75.0)]):
    t = fut(f"tambour_{i}", 0.42, 0.75, 30 + i)
    t.data.transform(Matrix.Translation((0, 0, -0.4)))
    t.rotation_euler = (0.0, math.radians(90), math.radians(-rot))
    t.location = jeu(x, z, 0.36)


# ---------- arbre mort (squelette + modificateur Skin) ----------
class Alea:
    def __init__(self, s):
        self.s = s

    def f(self):
        self.s = (self.s * 1664525 + 1013904223) & 0xFFFFFFFF
        return (self.s >> 8) / float(1 << 24)


def branches(a, d, long, r, niveau, al, pts, aretes, ia):
    courbe = Vector((al.f() - 0.5, al.f() - 0.5, 0.0)) * 0.35
    m = a + d * long * 0.5 + courbe * long * 0.2
    d2 = (d + courbe * 0.5).normalized()
    b = m + d2 * long * 0.5
    rb = r * 0.62
    im = len(pts); pts.append((m, r * 0.82)); aretes.append((ia, im))
    ib = len(pts); pts.append((b, rb)); aretes.append((im, ib))
    if niveau == 0 or rb < 0.012:
        return
    n = 2 if niveau >= 3 else 2 + int(al.f() * 1.6)
    for i in range(n):
        az = (i + al.f() * 0.6) / n * math.tau
        ecart = 0.45 + al.f() * 0.4
        perp = d2.cross(Vector((0, 0, 1)))
        perp = perp.normalized() if perp.length > 1e-4 else Vector((1, 0, 0))
        perp = Quaternion(d2, az) @ perp
        nd = (d2 * math.cos(ecart) + perp * math.sin(ecart) + Vector((0, 0, 0.15))).normalized()
        branches(b, nd, long * (0.62 + al.f() * 0.15), rb, niveau - 1, al, pts, aretes, ib)


al = Alea(12)
pts = [(Vector((0, 0, -0.3)), 0.32)]
aretes = []
branches(Vector((0, 0, -0.3)), Vector((0.08, -0.05, 1.0)).normalized(), 2.6, 0.32, 6, al, pts, aretes, 0)
racine0 = len(pts)
pts.append((Vector((0, 0, 0.35)), 0.2))
aretes.append((0, racine0))
for i in range(5):
    az = i / 5 * math.tau + al.f() * 0.5
    milieu = Vector((math.cos(az) * 0.65, math.sin(az) * 0.65, 0.05))
    fin = Vector((math.cos(az) * 1.3, math.sin(az) * 1.3, -0.35))
    im = len(pts); pts.append((milieu, 0.11)); aretes.append((racine0, im))
    pts.append((fin, 0.04)); aretes.append((im, len(pts) - 1))
me = bpy.data.meshes.new("arbre_mort")
me.from_pydata([p for p, _ in pts], aretes, [])
arbre = objet("arbre_mort", me, ECORCE)
skin = arbre.modifiers.new("Skin", "SKIN")
skin.branch_smoothing = 0.6
for i, (_, r) in enumerate(pts):
    sv = me.skin_vertices[0].data[i]
    sv.radius = (r, r)
    sv.use_root = i == 0
sub = arbre.modifiers.new("Subsurf", "SUBSURF")
sub.levels = sub.render_levels = 2
fibres = bpy.data.objects.new("fibres", None)  # étire le bruit verticalement : fibres d'écorce
fibres.scale = (0.12, 0.12, 0.9)
scene.collection.objects.link(fibres)
deplacer(arbre, texture("ecorce", "CLOUDS", 0.25, noise_depth=3), 0.025, coords="OBJECT", ref=fibres)
figer(arbre)
lisse(arbre)
arbre.location = jeu(-5.0, -5.5)
bpy.data.objects.remove(fibres)


# ---------- marches ----------
for i in range(3):
    z = -7.0 - i * 0.55
    bloc(f"marche_{i}", (4.5 - i * 0.3, 0.6, 0.3), 40 + i).location = jeu(0.5, z, 0.05 + i * 0.28)

modeles = []
for k in range(6):
    c = rocher(f"caillou_{k}", (1.0, 0.8 + 0.1 * (k % 3), 0.55), 100 + k, coupes=9, voxel=0.04)
    c.data.transform(Matrix.Scale(0.12, 4))
    scene.collection.objects.unlink(c)
    modeles.append(c.data)
rnd = random.Random(7)
n_cailloux = 0
while n_cailloux < 260:
    x, z = rnd.uniform(-11, 11), rnd.uniform(-11, 9)
    if abs(x - 0.3) < 0.6 and z > 3.0:
        continue  # garde la place de la caméra
    k = rnd.randrange(6)
    s_ = rnd.uniform(0.3, 1.6) ** 1.5
    o = objet(f"caillou.{n_cailloux:03d}", modeles[k])
    o.scale = (s_, s_, s_)
    o.rotation_euler = (rnd.uniform(-0.3, 0.3), rnd.uniform(-0.3, 0.3), rnd.uniform(0, math.tau))
    o.location = jeu(x, z, 0.02 * s_)
    n_cailloux += 1

t_model = time.time() - t0

# ---------- export ----------
for o in scene.objects:
    o.select_set(True)
tris = sum(sum(len(p.vertices) - 2 for p in o.data.polygons) for o in scene.objects if o.type == "MESH")
glb = os.path.join(OUT, "ruines_blender.glb")
bpy.ops.export_scene.gltf(filepath=glb, export_format="GLB", export_yup=True, export_apply=True)
print("matériaux:", sorted({(o.name.split('.')[0], o.data.materials[0].name if o.data.materials else None) for o in scene.objects if o.type == 'MESH'})[:8])
uniques = {o.data.name: o.data for o in scene.objects if o.type == "MESH"}
tris_u = sum(sum(len(p.vertices) - 2 for p in me.polygons) for me in uniques.values())
print(f"triangles uniques (sans les copies) : {tris_u}")
print(f"modélisation {t_model:.1f} s, {tris} triangles, export {glb} ({os.path.getsize(glb) / 1e6:.1f} Mo)")

if RENDU:
    import addon_utils

    addon_utils.enable("cycles", default_set=True)
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 96
    scene.cycles.use_denoising = True
    scene.render.resolution_x, scene.render.resolution_y = 1280, 720
    monde = bpy.data.worlds.new("ciel")
    scene.world = monde
    ciel = monde.node_tree.nodes.new("ShaderNodeTexSky")
    ciel.sky_type = "MULTIPLE_SCATTERING"
    ciel.sun_elevation = math.radians(18)
    ciel.sun_rotation = math.radians(140)
    ciel.sun_disc = False
    monde.node_tree.nodes["Background"].inputs["Strength"].default_value = 0.35
    monde.node_tree.links.new(ciel.outputs["Color"], monde.node_tree.nodes["Background"].inputs["Color"])
    soleil = bpy.data.lights.new("soleil", "SUN")
    soleil.energy, soleil.angle = 3.0, math.radians(1.5)
    so = bpy.data.objects.new("soleil", soleil)
    so.rotation_euler = (math.radians(72), 0, math.radians(140))
    scene.collection.objects.link(so)
    cam = bpy.data.cameras.new("camera")
    cam.sensor_fit = "VERTICAL"
    co = bpy.data.objects.new("camera", cam)
    scene.collection.objects.link(co)
    scene.camera = co

    def rendu(oeil_jeu, cible_jeu, fov, fichier, echantillons):
        oeil = Vector((oeil_jeu[0], -oeil_jeu[2], oeil_jeu[1]))
        cible = Vector((cible_jeu[0], -cible_jeu[2], cible_jeu[1]))
        cam.angle = math.radians(fov)
        co.location = oeil
        co.rotation_euler = (cible - oeil).to_track_quat("-Z", "Y").to_euler()
        scene.cycles.samples = echantillons
        scene.render.filepath = os.path.join(OUT, fichier)
        t1 = time.time()
        bpy.ops.render.render(write_still=True)
        print(f"rendu Cycles {fichier} {time.time() - t1:.1f} s")

    rendu((0.3, 1.65, 6.5), (0.0, 1.3, -3.0), 55, "ruines_blender_cycles.png", 96)
    if "--gros-plans" in sys.argv:
        scene.render.resolution_x, scene.render.resolution_y = 640, 480
        rendu((2.0, 1.2, -0.5), (4.2, 0.6, -3.4), 40, "gp_rocher.png", 48)
        rendu((0.4, 1.4, 0.2), (1.6, 0.8, -2.2), 40, "gp_colonne.png", 48)

if "--jeu" in sys.argv:
    # Version temps réel : on simplifie chaque maillage (les détails < 1 cm ne se voient pas en jeu).
    ratios = {"terrain": 0.35, "rocher": 0.2, "colonne": 0.25, "tambour": 0.25, "marche": 0.2, "arbre": 0.45, "caillou": 0.25}
    par_maillage = {}
    for o in scene.objects:
        if o.type == "MESH":
            par_maillage.setdefault(o.data.name, o)
    for o in par_maillage.values():
        ratio = next((r for k, r in ratios.items() if o.name.startswith(k)), 0.3)
        dec = o.modifiers.new("Decimate", "DECIMATE")
        dec.ratio = ratio
        if o.data.users > 1:  # maillage partagé (cailloux) : on modifie les données directement
            dg = bpy.context.evaluated_depsgraph_get()
            me = bpy.data.meshes.new_from_object(o.evaluated_get(dg))
            o.modifiers.clear()
            vieux = o.data
            for autre in [x for x in scene.objects if x.data == vieux]:
                autre.data = me
            me.materials.append(vieux.materials[0])
        else:
            figer(o)
    for o in scene.objects:
        o.select_set(o.type == "MESH")
    uniques = {o.data.name: o.data for o in scene.objects if o.type == "MESH"}
    tris_u = sum(sum(len(p.vertices) - 2 for p in me.polygons) for me in uniques.values())
    glb = os.path.join(OUT, "ruines_jeu.glb")
    bpy.ops.export_scene.gltf(filepath=glb, export_format="GLB", export_yup=True, export_apply=True, use_selection=True, export_materials="NONE")
    print(f"version jeu : {tris_u} triangles uniques, {glb} ({os.path.getsize(glb) / 1e6:.1f} Mo)")
