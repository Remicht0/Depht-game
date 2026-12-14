"""Boîte à outils commune pour modéliser en code avec Blender (bpy, sans interface).

    import sys; sys.path.insert(0, "blender"); from outils import *

Repère : Blender a Z en haut. Un point du jeu (x, y, z) (glTF, Y en haut) est (x, -z, y) dans Blender ;
`b(x, y, z)` fait la conversion. L'avant d'un modèle est -Y dans Blender, +Z dans le jeu.
"""
import math
import os
import random

import bpy  # doit précéder bmesh et mathutils
import bmesh
from mathutils import Matrix, Quaternion, Vector, noise
from mathutils.bvhtree import BVHTree

__all__ = [
    "math", "random", "bpy", "bmesh", "Matrix", "Quaternion", "Vector", "noise", "BVHTree",
    "scene", "vider", "b", "fbm", "objet", "depuis_bmesh", "figer", "lisse", "texture", "deplacer",
    "fracturer", "finir_pierre", "Alea", "rocher", "bloc", "arbre", "lier", "tris", "decimer", "exporter",
]

scene = None


def vider():
    """Repart d'une scène vide."""
    global scene
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    return scene


def b(x, y, z):
    """Point du jeu -> point Blender."""
    return Vector((x, -z, y))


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


def objet(nom, me, lier_scene=True):
    o = bpy.data.objects.new(nom, me)
    if lier_scene:
        scene.collection.objects.link(o)
    return o


def depuis_bmesh(nom, bm, lier_scene=True):
    me = bpy.data.meshes.new(nom)
    bm.to_mesh(me)
    bm.free()
    return objet(nom, me, lier_scene)


def figer(o):
    """Applique tous les modificateurs (sans contexte d'interface)."""
    dg = bpy.context.evaluated_depsgraph_get()
    me = bpy.data.meshes.new_from_object(o.evaluated_get(dg))
    o.modifiers.clear()
    vieux = o.data
    o.data = me
    if vieux.users == 0:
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


def fracturer(bm, coupes, graine, portee=0.55, centre=Vector((0, 0, 0)), haut_seul=False):
    """Coupe le maillage par des plans aléatoires et rebouche : cassure nette comme de la vraie pierre."""
    rnd = random.Random(graine)
    for _ in range(coupes):
        n = Vector((rnd.uniform(-1, 1), rnd.uniform(-1, 1), rnd.uniform(0.3, 1) if haut_seul else rnd.uniform(-0.6, 1))).normalized()
        dmax = max((v.co - centre).dot(n) for v in bm.verts)
        co = centre + n * (dmax * (1.0 - rnd.uniform(0.05, portee)))
        geom = bm.verts[:] + bm.edges[:] + bm.faces[:]
        res = bmesh.ops.bisect_plane(bm, geom=geom, plane_co=co, plane_no=n, clear_outer=True)
        bord = [e for e in res["geom_cut"] if isinstance(e, bmesh.types.BMEdge)]
        if bord:
            bmesh.ops.holes_fill(bm, edges=bord)
    bmesh.ops.triangulate(bm, faces=bm.faces[:])


def finir_pierre(o, voxel, grain, ondulation, erosion=0.0):
    """Remaille uniforme, arêtes émoussées, ondulation, érosion, grain fin."""
    rem = o.modifiers.new("Remesh", "REMESH")
    rem.mode, rem.voxel_size = "VOXEL", voxel
    lis = o.modifiers.new("Emousse", "CORRECTIVE_SMOOTH")
    lis.iterations, lis.factor, lis.use_only_smooth = 3, 0.5, True
    deplacer(o, texture(f"{o.name}_ondul", "CLOUDS", 0.35, noise_depth=2), ondulation)
    if erosion:
        deplacer(o, texture(f"{o.name}_erosion", "DISTORTED_NOISE", 0.25, distortion=2.5), erosion)
        deplacer(o, texture(f"{o.name}_alveoles", "CLOUDS", 0.08, noise_depth=3), erosion * 0.4)
    if grain:
        deplacer(o, texture(f"{o.name}_grain", "STUCCI", 0.03, turbulence=3.0), grain)
    figer(o)
    lisse(o)


class Alea:
    """Générateur pseudo-aléatoire déterministe (même suite que le Rust)."""

    def __init__(self, s):
        self.s = s

    def f(self):
        self.s = (self.s * 1664525 + 1013904223) & 0xFFFFFFFF
        return (self.s >> 8) / float(1 << 24)

    def entre(self, a, b):
        return a + (b - a) * self.f()


def rocher(nom, rayons, graine, coupes=14, voxel=0.03, dessus_plat=None, lier_scene=True):
    """Bloc de roche fracturé. dessus_plat = hauteur relative (0..1) d'une coupe horizontale (marchable)."""
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=4, radius=1.0)
    for v in bm.verts:
        v.co *= 1.0 + 0.25 * fbm(v.co * 0.9, 3, graine)
    bmesh.ops.scale(bm, vec=Vector(rayons), verts=bm.verts)
    fracturer(bm, coupes, graine, 0.45)
    fracturer(bm, coupes * 2, graine + 1000, 0.07)
    if dessus_plat is not None:
        h = -rayons[2] + 2 * rayons[2] * dessus_plat
        geom = bm.verts[:] + bm.edges[:] + bm.faces[:]
        res = bmesh.ops.bisect_plane(bm, geom=geom, plane_co=(0, 0, h), plane_no=(0, 0, 1), clear_outer=True)
        bmesh.ops.holes_fill(bm, edges=[e for e in res["geom_cut"] if isinstance(e, bmesh.types.BMEdge)])
        bmesh.ops.triangulate(bm, faces=bm.faces[:])
    o = depuis_bmesh(nom, bm, lier_scene)
    r = max(rayons)
    finir_pierre(o, voxel, 0.004 * r ** 0.5, 0.03 * r, 0.02 * r ** 0.5)
    return o


def bloc(nom, taille, graine, coupes=5, voxel=0.02, lier_scene=True):
    """Pierre taillée usée : biseau, coins cassés, grain."""
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    bmesh.ops.scale(bm, vec=Vector(taille), verts=bm.verts)
    bmesh.ops.bevel(bm, geom=bm.edges[:], offset=min(taille) * 0.06, segments=2, affect="EDGES", profile=0.5)
    fracturer(bm, coupes, graine, 0.06)
    o = depuis_bmesh(nom, bm, lier_scene)
    finir_pierre(o, voxel, 0.003, 0.008)
    return o


def arbre(nom, graine, hauteur=2.6, rayon=0.32, niveaux=6, lier_scene=True):
    """Arbre mort : squelette ramifié + modificateur Skin + Subsurf + fibres d'écorce."""
    al = Alea(graine)

    def branches(a, d, long, r, niveau, pts, aretes, ia):
        courbe = Vector((al.f() - 0.5, al.f() - 0.5, 0.0)) * 0.35
        m = a + d * long * 0.5 + courbe * long * 0.2
        d2 = (d + courbe * 0.5).normalized()
        fin = m + d2 * long * 0.5
        rb = r * 0.62
        im = len(pts); pts.append((m, r * 0.82)); aretes.append((ia, im))
        ib = len(pts); pts.append((fin, rb)); aretes.append((im, ib))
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
            branches(fin, nd, long * (0.62 + al.f() * 0.15), rb, niveau - 1, pts, aretes, ib)

    pts = [(Vector((0, 0, -0.3)), rayon)]
    aretes = []
    penche = Vector((al.entre(-0.12, 0.12), al.entre(-0.12, 0.12), 1.0)).normalized()
    branches(Vector((0, 0, -0.3)), penche, hauteur, rayon, niveaux, pts, aretes, 0)
    r0 = len(pts)
    pts.append((Vector((0, 0, 0.35)), rayon * 0.62))
    aretes.append((0, r0))
    for i in range(5):
        az = i / 5 * math.tau + al.f() * 0.5
        milieu = Vector((math.cos(az) * 0.65, math.sin(az) * 0.65, 0.05)) * (rayon / 0.32)
        bout = Vector((math.cos(az) * 1.3, math.sin(az) * 1.3, -0.35)) * (rayon / 0.32)
        im = len(pts); pts.append((milieu, rayon * 0.34)); aretes.append((r0, im))
        pts.append((bout, rayon * 0.12)); aretes.append((im, len(pts) - 1))
    me = bpy.data.meshes.new(nom)
    me.from_pydata([p for p, _ in pts], aretes, [])
    o = objet(nom, me, lier_scene)
    skin = o.modifiers.new("Skin", "SKIN")
    skin.branch_smoothing = 0.6
    for i, (_, r) in enumerate(pts):
        sv = me.skin_vertices[0].data[i]
        sv.radius = (r, r)
        sv.use_root = i == 0
    sub = o.modifiers.new("Subsurf", "SUBSURF")
    sub.levels = sub.render_levels = 2
    fibres = bpy.data.objects.new(f"{nom}_fibres", None)
    fibres.scale = (0.12, 0.12, 0.9)
    deplacer(o, texture(f"{nom}_ecorce", "CLOUDS", 0.25, noise_depth=3), 0.025, coords="OBJECT", ref=fibres)
    figer(o)
    lisse(o)
    bpy.data.objects.remove(fibres)
    return o


def lier(nom, me, position, rotation_z=0.0, echelle=(1, 1, 1), collection=None):
    """Copie qui PARTAGE le maillage `me` (export en instances, fichier léger)."""
    o = bpy.data.objects.new(nom, me)
    (collection or scene.collection).objects.link(o)
    o.location = position
    o.rotation_euler = (0, 0, rotation_z)
    o.scale = echelle
    return o


def tris(me):
    return sum(len(p.vertices) - 2 for p in me.polygons)


def decimer(me, ratio):
    """Simplifie un maillage (partagé ou non) en place."""
    if ratio >= 0.999:
        return me
    tmp = bpy.data.objects.new("_tmp_dec", me)
    scene.collection.objects.link(tmp)
    d = tmp.modifiers.new("Decimate", "DECIMATE")
    d.ratio = ratio
    dg = bpy.context.evaluated_depsgraph_get()
    nouveau = bpy.data.meshes.new_from_object(tmp.evaluated_get(dg))
    bpy.data.objects.remove(tmp)
    me.clear_geometry()
    bm = bmesh.new()
    bm.from_mesh(nouveau)
    bm.to_mesh(me)
    bm.free()
    bpy.data.meshes.remove(nouveau)
    return me


def exporter(chemin, objets, animations=False):
    for o in scene.objects:
        o.select_set(False)
    for o in objets:
        o.select_set(True)
    bpy.ops.export_scene.gltf(
        filepath=chemin, export_format="GLB", export_yup=True, export_apply=True, use_selection=True,
        export_materials="NONE", export_animations=animations, export_skins=animations,
        export_animation_mode="ACTIONS",
    )
    return os.path.getsize(chemin)
