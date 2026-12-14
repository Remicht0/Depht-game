"""Le Veilleur : créature bipède voûtée (≈ 2,3 m), riggée et animée en code.

    .venv/bin/python blender/gardien.py [dossier_sortie] [--apercu]

Corps : squelette de sommets + modificateur Skin + Subsurf (peau organique d'un seul tenant),
puis griffes, épines dorsales et cornes en cônes rigides. Poids de peau calculés par distance
aux os (normalisée par l'épaisseur du membre, mélange limité aux os voisins dans la chaîne).
Animations : jambes digitigrades en IK analytique (pieds posés au sol), reste en FK.
Clips : attente, marche, course, attaque, cri. Écrit <sortie>/gardien.glb.
"""
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from outils import *  # noqa: E402,F403

ARGS = [a for a in sys.argv[1:] if not a.startswith("--")]
OUT = ARGS[0] if ARGS else "out"
os.makedirs(OUT, exist_ok=True)
t0 = time.time()
sc = vider()
FPS = 24
sc.render.fps = FPS
V = Vector

# ---------------- squelette (repère Blender : X droite, -Y avant, Z haut) ----------------
# nom, parent, tête, queue, rayon tête, rayon queue, connecté
OS = []


def os_(nom, parent, tete, queue, rt, rq, connecte=True):
    OS.append(dict(nom=nom, parent=parent, tete=V(tete), queue=V(queue), rt=rt, rq=rq, connecte=connecte))


os_("bassin", None, (0, 0.05, 1.06), (0, -0.02, 1.4), 0.2, 0.24)
os_("dos", "bassin", (0, -0.02, 1.4), (0, -0.33, 1.8), 0.24, 0.3)
os_("cou", "dos", (0, -0.33, 1.8), (0, -0.58, 1.9), 0.13, 0.11)
os_("tete", "cou", (0, -0.58, 1.9), (0, -0.98, 1.84), 0.14, 0.06)
os_("machoire", "tete", (0, -0.64, 1.83), (0, -0.93, 1.73), 0.08, 0.04, connecte=False)
os_("queue1", "bassin", (0, 0.14, 1.04), (0, 0.48, 0.86), 0.12, 0.08, connecte=False)
os_("queue2", "queue1", (0, 0.48, 0.86), (0, 0.8, 0.6), 0.08, 0.05)
os_("queue3", "queue2", (0, 0.8, 0.6), (0, 1.05, 0.4), 0.05, 0.02)
for c, s in (("L", 1), ("R", -1)):
    os_(f"cuisse.{c}", "bassin", (0.17 * s, 0.05, 1.0), (0.24 * s, -0.22, 0.62), 0.16, 0.1, connecte=False)
    os_(f"tibia.{c}", f"cuisse.{c}", (0.24 * s, -0.22, 0.62), (0.25 * s, 0.12, 0.24), 0.1, 0.065)
    os_(f"metatarse.{c}", f"tibia.{c}", (0.25 * s, 0.12, 0.24), (0.25 * s, -0.06, 0.045), 0.065, 0.05)
    os_(f"orteils.{c}", f"metatarse.{c}", (0.25 * s, -0.06, 0.045), (0.26 * s, -0.3, 0.03), 0.05, 0.03)
    os_(f"clavicule.{c}", "dos", (0.07 * s, -0.28, 1.72), (0.34 * s, -0.3, 1.72), 0.12, 0.11, connecte=False)
    os_(f"bras.{c}", f"clavicule.{c}", (0.34 * s, -0.3, 1.72), (0.52 * s, -0.38, 1.24), 0.11, 0.065)
    os_(f"avantbras.{c}", f"bras.{c}", (0.52 * s, -0.38, 1.24), (0.6 * s, -0.52, 0.74), 0.065, 0.05)
    os_(f"main.{c}", f"avantbras.{c}", (0.6 * s, -0.52, 0.74), (0.62 * s, -0.58, 0.56), 0.06, 0.06)
PAR_NOM = {o["nom"]: o for o in OS}
ENFANTS = {o["nom"]: [e["nom"] for e in OS if e["parent"] == o["nom"]] for o in OS}

# ---------------- peau : squelette Skin ----------------
pts, aretes = [], []


def pt(p, r):
    pts.append((V(p), r if isinstance(r, tuple) else (r, r)))
    return len(pts) - 1


def chaine(ia, liste):
    for p, r in liste:
        ib = pt(p, r)
        aretes.append((ia, ib))
        ia = ib
    return ia


racine = pt((0, 0.04, 1.04), (0.21, 0.17))
dos_bas = chaine(racine, [((0, -0.02, 1.32), (0.23, 0.2))])
poitrine = chaine(dos_bas, [((0, -0.2, 1.62), (0.3, 0.24)), ((0, -0.33, 1.78), (0.25, 0.2))])
nuque = chaine(poitrine, [((0, -0.5, 1.88), 0.105), ((0, -0.6, 1.9), (0.12, 0.13))])
chaine(nuque, [((0, -0.75, 1.9), (0.1, 0.11)), ((0, -0.9, 1.86), (0.065, 0.07)), ((0, -0.99, 1.83), (0.04, 0.045))])  # crâne
chaine(nuque, [((0, -0.72, 1.8), (0.08, 0.05)), ((0, -0.92, 1.74), (0.045, 0.03))])  # mâchoire
chaine(racine, [((0, 0.3, 0.98), 0.11), ((0, 0.55, 0.82), 0.075), ((0, 0.8, 0.6), 0.05), ((0, 1.05, 0.4), 0.018)])  # queue
for s in (1, -1):
    hanche = chaine(racine, [((0.15 * s, 0.05, 1.0), 0.15)])
    chaine(hanche, [((0.21 * s, -0.09, 0.8), (0.13, 0.12)), ((0.24 * s, -0.22, 0.62), 0.085), ((0.25 * s, -0.05, 0.42), 0.07),
                    ((0.25 * s, 0.12, 0.24), 0.055), ((0.25 * s, -0.06, 0.05), 0.05), ((0.26 * s, -0.22, 0.04), (0.06, 0.03)),
                    ((0.26 * s, -0.3, 0.03), (0.04, 0.02))])
    epaule = chaine(poitrine, [((0.2 * s, -0.3, 1.74), 0.12), ((0.34 * s, -0.3, 1.72), 0.11)])
    chaine(epaule, [((0.43 * s, -0.34, 1.48), 0.09), ((0.52 * s, -0.38, 1.24), 0.06), ((0.56 * s, -0.45, 1.0), 0.065),
                    ((0.6 * s, -0.52, 0.74), 0.045), ((0.62 * s, -0.56, 0.62), (0.07, 0.035))])

me = bpy.data.meshes.new("veilleur_peau")
me.from_pydata([p for p, _ in pts], aretes, [])
corps = objet("veilleur_peau", me)
skin = corps.modifiers.new("Skin", "SKIN")
skin.branch_smoothing = 0.8
for i, (_, r) in enumerate(pts):
    sv = me.skin_vertices[0].data[i]
    sv.radius = r
    sv.use_root = i == racine
sub = corps.modifiers.new("Subsurf", "SUBSURF")
sub.levels = sub.render_levels = 2
deplacer(corps, texture("veilleur_bosses", "CLOUDS", 0.12, noise_depth=2), 0.03)
figer(corps)
rem = corps.modifiers.new("Remesh", "REMESH")
rem.mode, rem.voxel_size = "VOXEL", 0.018
lis = corps.modifiers.new("Lisse", "CORRECTIVE_SMOOTH")
lis.iterations, lis.factor, lis.use_only_smooth = 4, 0.5, True
figer(corps)
decimer(corps.data, 0.12)
print(f"peau : {tris(corps.data)} triangles ({time.time() - t0:.1f} s)")

# ---------------- pièces rigides : griffes, épines, cornes ----------------
pieces = []  # (bmesh, os)


def corne(base, bout, r, courbe=V((0, 0, 0)), segments=8, anneaux=6):
    """Cône courbe (griffe, épine, corne)."""
    bm = bmesh.new()
    axe = bout - base
    ref = V((0, 0, 1)) if abs(axe.normalized().z) < 0.9 else V((1, 0, 0))
    u = axe.cross(ref).normalized()
    w = axe.cross(u).normalized()
    anneaux_v = []
    for k in range(anneaux):
        t = k / anneaux
        c = base + axe * t + courbe * math.sin(t * math.pi * 0.5) * t
        rr = r * (1 - t) ** 0.8
        anneaux_v.append([bm.verts.new(c + (u * math.cos(a) + w * math.sin(a)) * rr)
                          for a in (i / segments * math.tau for i in range(segments))])
    pointe = bm.verts.new(bout + courbe)
    for k in range(anneaux - 1):
        for i in range(segments):
            j = (i + 1) % segments
            bm.faces.new((anneaux_v[k][i], anneaux_v[k][j], anneaux_v[k + 1][j], anneaux_v[k + 1][i]))
    for i in range(segments):
        bm.faces.new((anneaux_v[-1][i], anneaux_v[-1][(i + 1) % segments], pointe))
    bm.faces.new(list(reversed(anneaux_v[0])))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
    return bm


for c, s in (("L", 1), ("R", -1)):
    m = V((0.62 * s, -0.58, 0.58))
    for k, (dx, dy) in enumerate(((-0.05, -0.04), (0.0, -0.06), (0.05, -0.03))):
        base = m + V((dx * s, dy, -0.02))
        pieces.append((corne(base, base + V((dx * s * 0.6, -0.12, -0.3)), 0.028, V((0, -0.08, 0.02))), f"main.{c}"))
    pieces.append((corne(m + V((-0.07 * s, 0.0, 0.03)), m + V((-0.14 * s, -0.08, -0.12)), 0.022, V((0, -0.04, 0))), f"main.{c}"))
    for k, dx in enumerate((-0.04, 0.0, 0.04)):  # griffes des pieds
        base = V((0.26 * s + dx * s, -0.24, 0.04))
        pieces.append((corne(base, base + V((dx * s * 0.5, -0.14, -0.03)), 0.018), f"orteils.{c}"))
    # cornes vers l'arrière
    pieces.append((corne(V((0.07 * s, -0.66, 1.97)), V((0.2 * s, -0.32, 2.1)), 0.045, V((0, 0.05, 0.08))), "tete"))
    pieces.append((corne(V((0.09 * s, -0.78, 1.95)), V((0.17 * s, -0.6, 2.04)), 0.025), "tete"))
    # dents
    for k in range(4):
        y = -0.75 - 0.055 * k
        pieces.append((corne(V((0.04 * s, y, 1.82)), V((0.035 * s, y - 0.01, 1.76)), 0.011, segments=5, anneaux=2), "tete"))
        pieces.append((corne(V((0.035 * s, y + 0.02, 1.76)), V((0.03 * s, y + 0.01, 1.81)), 0.01, segments=5, anneaux=2), "machoire"))
# épines le long du dos : de la nuque au bassin
dos_pts = [(V((0, -0.52, 1.95)), 0.2, "cou"), (V((0, -0.4, 1.95)), 0.3, "dos"), (V((0, -0.26, 1.88)), 0.38, "dos"),
           (V((0, -0.12, 1.78)), 0.4, "dos"), (V((0, 0.0, 1.62)), 0.34, "dos"), (V((0, 0.08, 1.45)), 0.27, "bassin"),
           (V((0, 0.14, 1.27)), 0.2, "bassin"), (V((0, 0.24, 1.1)), 0.14, "queue1")]
for k, (p, long, osn) in enumerate(dos_pts):
    d = V((0, 0.75, 0.66)).normalized()
    pieces.append((corne(p - d * 0.05, p + d * long, 0.055 * (0.6 + long), V((0, 0.06, -0.03))), osn))
    if 1 <= k <= 5:  # rangées latérales plus petites
        for s in (1, -1):
            q = p + V((0.13 * s, 0.03, -0.06))
            pieces.append((corne(q, q + (d + V((0.5 * s, 0, 0))).normalized() * long * 0.45, 0.03), osn))

# ---------------- assemblage + poids ----------------
NOMS = [o["nom"] for o in OS]
IDX = {n: i for i, n in enumerate(NOMS)}


def dist_seg(p, o):
    a, bq = o["tete"], o["queue"]
    ab = bq - a
    t = max(0.0, min(1.0, (p - a).dot(ab) / ab.length_squared))
    r = o["rt"] + (o["rq"] - o["rt"]) * t
    return (p - (a + ab * t)).length / r


def poids_peau(p):
    ds = [dist_seg(p, o) for o in OS]
    n = min(range(len(OS)), key=lambda i: ds[i])
    voisins = {n}
    if OS[n]["parent"]:
        voisins.add(IDX[OS[n]["parent"]])
    voisins.update(IDX[e] for e in ENFANTS[NOMS[n]])
    w = {i: math.exp(-(ds[i] - ds[n]) * 5.0) for i in voisins}
    w = {i: v for i, v in w.items() if v > 0.04}
    s = sum(w.values())
    return {i: v / s for i, v in w.items()}


verts, faces, poids = [], [], []
for v in corps.data.vertices:
    verts.append(v.co.copy())
    poids.append(poids_peau(v.co))
for p in corps.data.polygons:
    faces.append(tuple(p.vertices))
for bm, osn in pieces:
    base = len(verts)
    for v in bm.verts:
        verts.append(v.co.copy())
        poids.append({IDX[osn]: 1.0})
    for f in bm.faces:
        faces.append(tuple(base + v.index for v in f.verts))
    bm.free()
bpy.data.objects.remove(corps)
me = bpy.data.meshes.new("veilleur")
me.from_pydata(verts, [], faces)
me.validate()
peau = objet("veilleur", me)
lisse(peau)
groupes = [peau.vertex_groups.new(name=n) for n in NOMS]
for vi, w in enumerate(poids):
    for i, v in w.items():
        groupes[i].add([vi], v, "REPLACE")
print(f"maillage final : {tris(me)} triangles, {len(verts)} sommets")

# ---------------- armature ----------------
arm_d = bpy.data.armatures.new("squelette")
arm = objet("Veilleur", arm_d)
bpy.context.view_layer.objects.active = arm
arm.select_set(True)
bpy.ops.object.mode_set(mode="EDIT")
eb = {}
for o in OS:
    e = arm_d.edit_bones.new(o["nom"])
    e.head, e.tail = o["tete"], o["queue"]
    e.roll = 0.0
    if o["parent"]:
        e.parent = eb[o["parent"]]
        e.use_connect = o["connecte"]
    eb[o["nom"]] = e
bpy.ops.object.mode_set(mode="OBJECT")
peau.parent = arm
mod = peau.modifiers.new("Armature", "ARMATURE")
mod.object = arm
Q_REPOS = {b.name: b.matrix_local.to_quaternion() for b in arm_d.bones}

# ---------------- pose : FK + IK des jambes ----------------
X, Y, Z = V((1, 0, 0)), V((0, 1, 0)), V((0, 0, 1))


def rot(axe, deg):
    return Quaternion(axe, math.radians(deg))


def resoudre(extra, racine_t=V((0, 0, 0)), pieds=None):
    """extra : rotations par os, axes du repère de repos (s'ajoutent à celle du parent).
    pieds : {'L': (boule, angle_metatarse, angle_orteils)} -> IK. Renvoie {os: (q_monde, tete_posee)}."""
    q, tete, queue = {}, {}, {}
    for o in OS:
        n = o["nom"]
        if n.startswith(("cuisse", "tibia", "metatarse", "orteils")) and pieds:
            continue
        p = o["parent"]
        qp = q[p] if p else Quaternion()
        q[n] = qp @ extra.get(n, Quaternion())
        if p:
            tete[n] = tete[p] + q[p] @ (o["tete"] - PAR_NOM[p]["tete"])
        else:
            tete[n] = o["tete"] + racine_t
        queue[n] = tete[n] + q[n] @ (o["queue"] - o["tete"])
    if pieds:
        for c, s in (("L", 1), ("R", -1)):
            boule, a_meta, a_ort = pieds[c]
            cu, ti, me_, ort = (PAR_NOM[f"{k}.{c}"] for k in ("cuisse", "tibia", "metatarse", "orteils"))
            h = tete["bassin"] + q["bassin"] @ (cu["tete"] - PAR_NOM["bassin"]["tete"])
            dir_meta = rot(X, a_meta) @ (me_["tete"] - me_["queue"])
            cheville = boule + dir_meta
            l1, l2 = (cu["queue"] - cu["tete"]).length, (ti["queue"] - ti["tete"]).length
            d = cheville - h
            dl = max(abs(l1 - l2) + 1e-3, min(l1 + l2 - 1e-3, d.length))
            u = d.normalized()
            cheville = h + u * dl
            a = (l1 * l1 - l2 * l2 + dl * dl) / (2 * dl)
            hh = math.sqrt(max(0.0, l1 * l1 - a * a))
            pole = q["bassin"] @ V((0.12 * s, -1, 0))
            nrm = (pole - u * pole.dot(u)).normalized()
            genou = h + u * a + nrm * hh
            qb = q["bassin"]

            def viser(qp, o, cible):
                r = qp @ (o["queue"] - o["tete"])
                return r.rotation_difference(cible) @ qp

            q[cu["nom"]] = viser(qb, cu, genou - h)
            q[ti["nom"]] = viser(q[cu["nom"]], ti, cheville - genou)
            q[me_["nom"]] = viser(q[ti["nom"]], me_, boule - cheville)
            dir_ort = rot(X, a_ort) @ (ort["queue"] - ort["tete"])
            q[ort["nom"]] = viser(q[me_["nom"]], ort, dir_ort)
            tete[cu["nom"]], tete[ti["nom"]], tete[me_["nom"]], tete[ort["nom"]] = h, genou, cheville, boule
    return q, tete


def poser(extra, racine_t, pieds, frame):
    q, _ = resoudre(extra, racine_t, pieds)
    for o in OS:
        n = o["nom"]
        pb = arm.pose.bones[n]
        qp = q[o["parent"]] if o["parent"] else Quaternion()
        pb.rotation_mode = "QUATERNION"
        pb.rotation_quaternion = Q_REPOS[n].inverted() @ qp.inverted() @ q[n] @ Q_REPOS[n]
        pb.keyframe_insert("rotation_quaternion", frame=frame)
        if o["parent"] is None:
            pb.location = Q_REPOS[n].inverted() @ racine_t
            pb.keyframe_insert("location", frame=frame)


BOULE = {c: V((0.25 * s, -0.06, 0.045)) for c, s in (("L", 1), ("R", -1))}


def lisse01(x):
    x = max(0.0, min(1.0, x))
    return x * x * (3 - 2 * x)


def onde(t, a=1.0):
    return a * math.sin(t * math.tau)


def queue_ondule(extra, t, amp=8.0, vert=0.0):
    for k, n in enumerate(("queue1", "queue2", "queue3")):
        extra[n] = rot(Z, onde(t - 0.12 * k, amp * (1 + 0.4 * k))) @ rot(X, vert)


def clip(nom, duree, fonction, boucle=True):
    act = bpy.data.actions.new(nom)
    act.use_fake_user = True
    arm.animation_data_create()
    arm.animation_data.action = act
    n = round(duree * FPS)
    for f in range(n + 1):
        t = f / n
        extra, rt, pieds = fonction(t if not boucle or f < n else 0.0)
        poser(extra, rt, pieds, f + 1)
    piste = arm.animation_data.nla_tracks.new()
    piste.name = nom
    piste.strips.new(nom, 1, act)
    arm.animation_data.action = None
    return act


def pieds_poses(dl=V((0, 0, 0)), dr=V((0, 0, 0))):
    return {"L": (BOULE["L"] + dl, 0.0, 0.0), "R": (BOULE["R"] + dr, 0.0, 0.0)}


def attente(t):
    e = {}
    souffle = onde(t * 2)
    e["bassin"] = rot(Y, onde(t, 2.0))
    e["dos"] = rot(X, 4 + souffle * 2.5)
    e["cou"] = rot(X, -6 - souffle * 1.5)
    e["tete"] = rot(Z, onde(t, 28) * (0.6 + 0.4 * abs(math.sin(t * math.pi)))) @ rot(X, -4 + onde(t * 3, 3))
    e["machoire"] = rot(X, -3 - max(0.0, onde(t * 2 + 0.3)) * 6)
    for c, s in (("L", 1), ("R", -1)):
        e[f"clavicule.{c}"] = rot(X, souffle * 2) @ rot(Y, -s * souffle * 2)
        e[f"bras.{c}"] = rot(X, onde(t + 0.25 * s, 3)) @ rot(Y, -s * 4)
        e[f"avantbras.{c}"] = rot(X, -6 + onde(t + 0.35 * s, 3))
        e[f"main.{c}"] = rot(X, onde(t * 2 + 0.1 * s, 6))
    queue_ondule(e, t, 10, 3)
    return e, V((onde(t, 0.02), 0, -0.04 + souffle * 0.012)), pieds_poses()


def cycle(t, foulee, appui, levee, penche, balancement, rebond, course=False):
    e = {}
    pieds = {}
    for c, s, dec in (("L", 1, 0.0), ("R", -1, 0.5)):
        ph = (t + dec) % 1.0
        if ph < appui:  # au sol : recule sous le corps
            u = ph / appui
            y = -foulee / 2 + foulee * u
            z = 0.0
            a_meta = 25 * lisse01((u - 0.6) / 0.4)  # le talon se lève en fin d'appui
            a_ort = -a_meta
        else:  # en l'air : revient devant
            u = (ph - appui) / (1 - appui)
            y = foulee / 2 - foulee * lisse01(u)
            z = levee * math.sin(math.pi * u)
            a_meta = 25 * (1 - lisse01(u * 2.2)) - 10 * math.sin(math.pi * u)
            a_ort = 30 * math.sin(math.pi * u)
        pieds[c] = (BOULE[c] + V((0, y, z)), a_meta, a_ort)
    pas = t * 2
    e["bassin"] = rot(Z, onde(t, 6)) @ rot(Y, onde(t, 3)) @ rot(X, penche * 0.3)
    e["dos"] = rot(X, penche) @ rot(Z, -onde(t, 9))
    e["cou"] = rot(X, -penche * 0.6)
    e["tete"] = rot(X, -penche * 0.5 + onde(pas + 0.1, 4)) @ rot(Z, onde(t, 4))
    e["machoire"] = rot(X, -6 - (8 if course else 0) * (0.5 + 0.5 * onde(pas)))
    for c, s, dec in (("L", 1, 0.5), ("R", -1, 0.0)):
        bal = onde(t + dec + 0.05)
        e[f"clavicule.{c}"] = rot(Z, -bal * 6 * s)
        e[f"bras.{c}"] = rot(X, bal * balancement) @ rot(Y, -s * 8)
        e[f"avantbras.{c}"] = rot(X, -10 - (40 if course else 8) * (0.5 + 0.5 * onde(t + dec + 0.15)))
        e[f"main.{c}"] = rot(X, onde(t + dec + 0.25, 15))
    queue_ondule(e, t, 12 if course else 8, -10 if course else 0)
    rt = V((0, 0, -rebond * (0.5 + 0.5 * math.cos(pas * math.tau)) - (0.1 if course else 0.03)))
    return e, rt, pieds


MARCHE = dict(foulee=1.0, appui=0.62, levee=0.16, penche=10, balancement=22, rebond=0.05)
COURSE = dict(foulee=1.4, appui=0.45, levee=0.3, penche=28, balancement=55, rebond=0.1, course=True)
DUREE_MARCHE, DUREE_COURSE = 1.2, 0.7


def attaque(t):
    e = {}
    a = lisse01(t / 0.38)            # armer
    f = lisse01((t - 0.38) / 0.14)   # frapper
    r = lisse01((t - 0.62) / 0.38)   # revenir
    dos = (-14 * a + 48 * f) * (1 - r)
    bras = (-165 * a + 120 * f) * (1 - r)
    e["bassin"] = rot(X, (-6 * a + 14 * f) * (1 - r))
    e["dos"] = rot(X, 4 + dos)
    e["cou"] = rot(X, (-6 * a - 12 * f) * (1 - r))
    e["tete"] = rot(X, (-12 * a + 2 * f) * (1 - r))
    e["machoire"] = rot(X, -4 - 32 * (a * (1 - r)))
    for c, s in (("L", 1), ("R", -1)):
        e[f"clavicule.{c}"] = rot(X, -15 * a * (1 - r)) @ rot(Y, -s * 18 * a * (1 - r))
        e[f"bras.{c}"] = rot(X, bras) @ rot(Y, -s * (10 + 15 * a * (1 - f)) * (1 - r))
        e[f"avantbras.{c}"] = rot(X, (-35 * a + 25 * f) * (1 - r) - 6)
        e[f"main.{c}"] = rot(X, (-30 * a + 50 * f) * (1 - r))
    queue_ondule(e, t * 0.5, 6, (25 * a - 10 * f) * (1 - r))
    rt = V((0, -0.3 * f * (1 - r), (-0.1 * a + 0.05 * f) * (1 - r) - 0.04))
    return e, rt, pieds_poses(V((0, -0.12 * f * (1 - r), 0)))


def cri(t):
    e = {}
    a = lisse01(t / 0.25)
    r = lisse01((t - 0.75) / 0.25)
    k = a * (1 - r)
    tremble = math.sin(t * 70) * 2.5 * k
    e["bassin"] = rot(X, -6 * k)
    e["dos"] = rot(X, 4 - 16 * k)
    e["cou"] = rot(X, -14 * k + tremble)
    e["tete"] = rot(X, -18 * k) @ rot(Z, tremble)
    e["machoire"] = rot(X, -4 - 40 * k)
    for c, s in (("L", 1), ("R", -1)):
        e[f"clavicule.{c}"] = rot(X, -10 * k) @ rot(Y, -s * 20 * k)
        e[f"bras.{c}"] = rot(Y, -s * 38 * k) @ rot(X, -30 * k)
        e[f"avantbras.{c}"] = rot(X, -40 * k)
        e[f"main.{c}"] = rot(X, -40 * k + tremble * 3)
    queue_ondule(e, t * 2, 14 * k + 4, 30 * k)
    return e, V((0, 0.06 * k, -0.04 + 0.03 * k)), pieds_poses()


clip("attente", 3.0, attente)
clip("marche", DUREE_MARCHE, lambda t: cycle(t, **MARCHE))
clip("course", DUREE_COURSE, lambda t: cycle(t, **COURSE))
clip("attaque", 1.2, attaque, boucle=False)
clip("cri", 1.5, cri, boucle=False)
v_marche = MARCHE["foulee"] / (MARCHE["appui"] * DUREE_MARCHE)
v_course = COURSE["foulee"] / (COURSE["appui"] * DUREE_COURSE)
print(f"vitesses des clips : marche {v_marche:.2f} m/s, course {v_course:.2f} m/s")

for b_ in arm.pose.bones:
    b_.rotation_quaternion = Quaternion()
    b_.location = V((0, 0, 0))
arm["vitesse_marche"] = round(v_marche, 3)
arm["vitesse_course"] = round(v_course, 3)
chemin = os.path.join(OUT, "gardien.glb")
for o in sc.objects:
    o.select_set(False)
arm.select_set(True)
peau.select_set(True)
bpy.ops.export_scene.gltf(
    filepath=chemin, export_format="GLB", export_yup=True, use_selection=True, export_materials="NONE",
    export_animations=True, export_skins=True, export_animation_mode="NLA_TRACKS", export_extras=True,
    export_def_bones=False, export_optimize_animation_size=True,
)
print(f"gardien.glb {os.path.getsize(chemin) / 1e6:.2f} Mo en {time.time() - t0:.1f} s")
