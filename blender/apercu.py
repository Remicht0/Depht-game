"""Aperçu Cycles (CPU) d'un .glb, pour vérifier un modèle ou un niveau.

    .venv/bin/python blender/apercu.py fichier.glb sortie.png [cam_x cam_y cam_z cible_x cible_y cible_z] [--spp 16] [--ortho 60]

Les coordonnées de caméra sont celles du jeu (Y en haut).
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from outils import *  # noqa: E402,F403
import addon_utils  # noqa: E402

args = sys.argv[1:]


def option(nom, defaut):
    if nom in args:
        i = args.index(nom)
        v = args[i + 1]
        del args[i:i + 2]
        return float(v)
    return defaut


spp = int(option("--spp", 16))
ortho = option("--ortho", 0)
largeur = int(option("--largeur", 1280))
hauteur = int(option("--hauteur", 720))
src, dst = args[0], args[1]
cam = [float(v) for v in args[2:8]] if len(args) >= 8 else [0, 40, 40, 0, 0, 0]

sc = vider()
bpy.ops.import_scene.gltf(filepath=src)
addon_utils.enable("cycles")
sc.render.engine = "CYCLES"
sc.cycles.device = "CPU"
sc.cycles.samples = spp
sc.cycles.use_denoising = True
sc.render.resolution_x, sc.render.resolution_y = largeur, hauteur
sc.render.filepath = dst
mat = bpy.data.materials.new("pierre")
mat.use_nodes = True
mat.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.18, 0.17, 0.16, 1)
mat.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.9
for o in sc.objects:
    if o.type == "MESH" and not o.data.materials:
        o.data.materials.append(mat)
monde = bpy.data.worlds.new("ciel")
monde.use_nodes = True
monde.node_tree.nodes["Background"].inputs["Color"].default_value = (0.35, 0.4, 0.5, 1)
monde.node_tree.nodes["Background"].inputs["Strength"].default_value = 0.35
sc.world = monde
soleil = bpy.data.objects.new("soleil", bpy.data.lights.new("soleil", "SUN"))
soleil.data.energy = 3.0
soleil.rotation_euler = (math.radians(50), math.radians(10), math.radians(35))
sc.collection.objects.link(soleil)
c = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
sc.collection.objects.link(c)
sc.camera = c
c.location = b(*cam[:3])
d = b(*cam[3:6]) - c.location
c.rotation_euler = d.to_track_quat("-Z", "Y").to_euler()
c.data.clip_end = 500
if ortho:
    c.data.type = "ORTHO"
    c.data.ortho_scale = ortho
else:
    c.data.lens = 24
bpy.ops.render.render(write_still=True)
print("aperçu écrit :", dst)
