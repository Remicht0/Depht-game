// Depht — La Vallée des Veilleurs. Jeu d'infiltration à la première personne, rendu en depth map.
// Rapporte les 5 Noyaux à l'autel du temple pour rallumer le portail, puis fuis par l'arche.
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { MeshoptDecoder } from 'three/addons/libs/meshopt_decoder.module.js';
import { DepthMapRenderer, MODES } from './depthmap.js';
import { Carte } from './niveau.js';
import { Joueur } from './joueur.js';
import { Gardien, Statue } from './gardiens.js';
import { Sons } from './sons.js';

// une page hôte peut fournir d'autres adresses de fichiers (window.FICHIERS)
const F = Object.assign({
  vallee: 'assets/vallee.glb', carte: 'assets/vallee.json', gardien: 'assets/gardien.glb', noyau: 'assets/noyau.glb',
}, window.FICHIERS || {});
const SONAR_MAX = 3, SONAR_RECHARGE = 9;
const tactileSeul = matchMedia('(pointer: coarse)').matches;

// ---------- rendu ----------
const renderer = new THREE.WebGLRenderer({ antialias: false, powerPreference: 'high-performance' });
renderer.setPixelRatio(Math.min(devicePixelRatio, 1.5));
document.body.prepend(renderer.domElement);
const canvas = renderer.domElement;
const camera = new THREE.PerspectiveCamera(66, 1, 0.05, 120);
camera.rotation.order = 'YXZ';
const dm = new DepthMapRenderer(renderer, { mode: 'thermique', near: 0.4, far: 40, courbe: 3, porteeChaleur: 34 });
dm.reglages.uVision.value.set(7.5, 12.5); // la nuit tombe entre 7,5 et 12,5 m
const scene = new THREE.Scene();
scene.add(camera);

function taille() {
  renderer.setSize(innerWidth, innerHeight);
  camera.aspect = innerWidth / innerHeight;
  camera.fov = camera.aspect < 1 ? 80 : 66;
  camera.updateProjectionMatrix();
  dm.setSize(innerWidth, innerHeight);
}
addEventListener('resize', taille);
taille();

// ---------- interface ----------
const $ = (id) => document.getElementById(id);
const ui = {
  info: $('info'), message: $('message'), objectif: $('objectif'), sonar: $('sonar'), endurance: $('endurance'),
  oeil: $('oeil'), mode: $('mode'), titre: $('ecran-titre'), pause: $('ecran-pause'), fin: $('ecran-fin'), bilan: $('bilan'),
};
let minuteurMessage = 0;
function message(texte, duree = 3.5) {
  ui.message.textContent = texte;
  ui.message.classList.add('visible');
  minuteurMessage = duree;
}
function changerMode(m) {
  dm.mode = m;
  ui.mode.textContent = `Rendu ${MODES.indexOf(m) + 1}/5 · ${m}`;
  document.body.classList.toggle('thermique', m === 'thermique');
  for (const b of document.querySelectorAll('.b-rendu')) b.textContent = `Rendu : ${m}`;
}
changerMode('thermique');

// ---------- état du jeu ----------
const sons = new Sons();
const etat = { phase: 'chargement', temps: 0, debut: 0, captures: 0, sonars: 0, deposes: 0, t: 0, flash: 0, noir: 0, danger: 0, reapparu: false };
const sonar = { charges: SONAR_MAX, pulses: [] };
let carte, donnees, joueur, portail, tenu;
const gardiens = [], statues = [], noyaux = [];
const monde = {
  joueur: null, carte: null, bruits: [], ruee: false, statuesEveillees: false, eveilDepuis: 0,
  evenement: (type, g) => evenementGardien(type, g),
  capture: (source) => capture(source),
};

// ---------- chargement ----------
const loader = new GLTFLoader().setMeshoptDecoder(MeshoptDecoder);
const progres = {};
function suivre(nom) {
  return (p) => {
    if (p.total) progres[nom] = p.loaded / p.total;
    const v = Object.values(progres);
    ui.info.textContent = `Chargement… ${Math.round((v.reduce((a, b) => a + b, 0) / 3) * 100)} %`;
  };
}
const charger = (nom) => loader.loadAsync(F[nom], suivre(nom));

Promise.all([charger('vallee'), fetch(F.carte).then((r) => r.json()), charger('gardien'), charger('noyau')])
  .then(installer)
  .catch((e) => { ui.info.textContent = 'Erreur de chargement : ' + e; console.error(e); });

function chaud(objet, valeur) {
  objet.traverse((o) => { if (o.isMesh) o.userData.chaleur = valeur; });
}

function installer([vallee, json, gardien, noyau]) {
  scene.add(vallee.scene);
  donnees = json;
  carte = new Carte(json.carte);
  monde.carte = carte;
  joueur = new Joueur(carte, sons);
  monde.joueur = joueur;
  const d = json.depart;
  joueur.placer(d.position[0], d.position[2], d.cap);

  for (const g of json.gardiens) {
    const v = new Gardien({ modele: gardien.scene, clips: gardien.animations, chemin: g.chemin, carte });
    gardiens.push(v);
    scene.add(v.objet);
  }
  const poses = [['cri', 0.55], ['attaque', 0.32], ['attaque', 0.5]];
  json.statues.forEach((s, i) => {
    const st = new Statue({
      modele: gardien.scene, clips: gardien.animations, carte,
      position: [s.position[0], s.position[1] + 0.12, s.position[2]], rotation: s.rotation, pose: poses[i % 3],
    });
    statues.push(st);
    scene.add(st.objet);
  });

  // Noyaux : cristal chaud + deux anneaux qui tournent
  json.noyaux.forEach((p, i) => {
    const o = noyau.scene.clone(true);
    const n = {
      i, objet: o, maison: new THREE.Vector3(...p), etat: 'libre', vol: null, socle: null,
      cristal: o.getObjectByName('cristal'), a: o.getObjectByName('anneau_a'), b: o.getObjectByName('anneau_b'),
    };
    o.position.copy(n.maison);
    scene.add(o);
    // panache d'air chaud qui monte au-dessus du Noyau : on le repère de loin dans la nuit
    n.panache = new THREE.Group();
    for (let k = 0; k < 14; k++) {
      const r = 0.055 * (1 - k / 16);
      const seg = new THREE.Mesh(new THREE.CylinderGeometry(r * 0.92, r, 0.5, 7, 1, true));
      seg.position.y = 0.45 + k * 0.46;
      seg.userData.chaleur = 0.8 - k * 0.045;
      n.panache.add(seg);
    }
    n.panache.position.copy(n.maison);
    scene.add(n.panache);
    noyaux.push(n);
  });
  // le Noyau tenu en main (vue à la première personne)
  tenu = noyau.scene.clone(true);
  tenu.scale.setScalar(0.55);
  tenu.position.set(0.3, -0.3, -0.62);
  tenu.visible = false;
  chaud(tenu, 1);
  camera.add(tenu);

  portail = creerPortail(json.portail, json.autel[1]);
  scene.add(portail.mesh);

  document.body.classList.add('pret');
  ui.info.textContent = '';
  ui.titre.classList.add('visible');
  etat.phase = 'titre';
  majObjectif();
  window.PRET = true;
}

// Portail : une membrane en forme d'arche qui ondule (vraie géométrie, donc visible dans la depth map)
function creerPortail(p, base) {
  const L = p.largeur / 2, h1 = p.naissance - base, nx = 24, ny = 40;
  const geo = new THREE.PlaneGeometry(1, 1, nx, ny);
  const pos = geo.attributes.position;
  const repos = [];
  for (let k = 0; k < pos.count; k++) {
    const u = pos.getX(k) + 0.5, v = pos.getY(k) + 0.5;
    const y = v * (h1 + L);
    const larg = y <= h1 ? L : Math.sqrt(Math.max(0, 1 - ((y - h1) / L) ** 2)) * L;
    repos.push([(u - 0.5) * 2 * larg * 0.98, y]);
    pos.setXYZ(k, repos[k][0], y, 0);
  }
  const mesh = new THREE.Mesh(geo);
  mesh.position.set(p.centre[0], base, p.centre[2]);
  mesh.visible = false;
  mesh.userData.chaleur = 0.7;
  return { mesh, repos, actif: false, x: p.centre[0], z: p.centre[2], base, L, h: h1 + L };
}
function animerPortail(t) {
  if (!portail.actif) return;
  const pos = portail.mesh.geometry.attributes.position;
  portail.repos.forEach(([x, y], k) => {
    const r = Math.hypot(x, y - portail.h * 0.45);
    pos.setZ(k, Math.sin(r * 3.2 - t * 4) * 0.22 * Math.min(1, r) + Math.sin(x * 2 + t * 1.7) * 0.05);
  });
  pos.needsUpdate = true;
  portail.mesh.geometry.computeVertexNormals();
  portail.mesh.userData.chaleur = 0.92 + 0.08 * Math.sin(t * 3);
}

// ---------- entrées ----------
const touches = new Set();
const entrees = { sauter: false, accroupi: false, courir: false, av: 0, la: 0 };
addEventListener('keydown', (e) => {
  if (e.repeat) return;
  touches.add(e.code);
  if (e.code === 'Space') { entrees.sauter = true; e.preventDefault(); }
  if (e.code === 'KeyC') entrees.accroupi = !entrees.accroupi;
  if (e.code === 'KeyE' || e.code === 'KeyF') lancerSonar();
  if (e.code === 'KeyM') sons.couper(sons.actif);
  const n = parseInt(e.key, 10);
  if (n >= 1 && n <= MODES.length) changerMode(MODES[n - 1]);
});
addEventListener('keyup', (e) => touches.delete(e.code));
addEventListener('blur', () => touches.clear());

let verrouille = false;
canvas.addEventListener('mousedown', (e) => {
  if (etat.phase !== 'jeu') return;
  if (document.pointerLockElement === canvas) { if (e.button === 0) lancerSonar(); }
  else if (!tactileSeul) canvas.requestPointerLock?.();
});
addEventListener('mousemove', (e) => {
  if (!joueur || etat.phase !== 'jeu') return;
  // souris capturée, ou glisser avec le bouton enfoncé si la capture est refusée (iframe)
  if (document.pointerLockElement !== canvas && !(e.buttons & 1)) return;
  joueur.lacet -= e.movementX * 0.0022;
  joueur.tangage = THREE.MathUtils.clamp(joueur.tangage - e.movementY * 0.0022, -1.45, 1.45);
});
document.addEventListener('pointerlockchange', () => {
  const l = document.pointerLockElement === canvas;
  if (verrouille && !l && etat.phase === 'jeu') pause(true);
  verrouille = l;
});

// tactile : moitié gauche = joystick, moitié droite = regard ; boutons à droite
const tactile = { depl: null, regard: null, dx: 0, dz: 0 };
canvas.addEventListener('touchstart', (e) => {
  for (const t of e.changedTouches) {
    if (t.clientX < innerWidth / 2 && !tactile.depl) tactile.depl = { id: t.identifier, x: t.clientX, y: t.clientY };
    else if (!tactile.regard) tactile.regard = { id: t.identifier, x: t.clientX, y: t.clientY };
  }
}, { passive: true });
canvas.addEventListener('touchmove', (e) => {
  for (const t of e.changedTouches) {
    if (tactile.depl && t.identifier === tactile.depl.id) {
      tactile.dx = THREE.MathUtils.clamp((t.clientX - tactile.depl.x) / 55, -1.3, 1.3);
      tactile.dz = THREE.MathUtils.clamp((t.clientY - tactile.depl.y) / 55, -1.3, 1.3);
    } else if (tactile.regard && t.identifier === tactile.regard.id && joueur) {
      joueur.lacet -= (t.clientX - tactile.regard.x) * 0.006;
      joueur.tangage = THREE.MathUtils.clamp(joueur.tangage - (t.clientY - tactile.regard.y) * 0.006, -1.45, 1.45);
      tactile.regard.x = t.clientX;
      tactile.regard.y = t.clientY;
    }
  }
}, { passive: true });
canvas.addEventListener('touchend', (e) => {
  for (const t of e.changedTouches) {
    if (tactile.depl && t.identifier === tactile.depl.id) { tactile.depl = null; tactile.dx = tactile.dz = 0; }
    if (tactile.regard && t.identifier === tactile.regard.id) tactile.regard = null;
  }
});
const appui = (id, f) => $(id).addEventListener('touchstart', (e) => { e.preventDefault(); f(); }, { passive: false });
appui('b-sonar', () => lancerSonar());
appui('b-saut', () => { entrees.sauter = true; });
appui('b-accroupi', () => { entrees.accroupi = !entrees.accroupi; });

for (const b of document.querySelectorAll('.b-rendu')) {
  b.addEventListener('click', (e) => { e.stopPropagation(); changerMode(MODES[(MODES.indexOf(dm.mode) + 1) % MODES.length]); });
}
$('b-jouer').addEventListener('click', () => commencer());
$('b-reprendre').addEventListener('click', () => pause(false));
$('b-rejouer').addEventListener('click', () => { rejouer(); commencer(); });

function commencer() {
  if (!joueur) return;
  sons.demarrer();
  ui.titre.classList.remove('visible');
  ui.fin.classList.remove('visible');
  ui.pause.classList.remove('visible');
  if (etat.phase === 'titre' || etat.phase === 'fin') {
    etat.debut = etat.temps;
    message('Trouve les Noyaux : ils brillent de chaleur dans la nuit', 5);
  }
  etat.phase = 'jeu';
  document.body.classList.add('joue');
  if (!tactileSeul) canvas.requestPointerLock?.();
}
function pause(oui) {
  if (oui) {
    etat.phase = 'pause';
    ui.pause.classList.add('visible');
    document.body.classList.remove('joue');
    touches.clear();
  } else commencer();
}

// ---------- mécaniques ----------
function lancerSonar() {
  if (etat.phase !== 'jeu' || !joueur) return;
  if (sonar.charges < 1) { sons.vide(); message('Sonar en recharge', 1.2); return; }
  sonar.charges -= 1;
  etat.sonars++;
  sonar.pulses.push({ x: joueur.x, y: joueur.yeux - 0.4, z: joueur.z, t0: etat.temps });
  if (sonar.pulses.length > 4) sonar.pulses.shift();
  // l'onde révèle la vallée… et s'entend de loin
  monde.bruits.push({ x: joueur.x, z: joueur.z, rayon: 26, sonar: true });
  sons.sonar();
}

function spatial(x, z) {
  const dx = x - joueur.x, dz = z - joueur.z, d = Math.hypot(dx, dz) || 1;
  const droite = (dx * Math.cos(joueur.lacet) - dz * Math.sin(joueur.lacet)) / d;
  return { pan: droite * 0.85, proche: Math.pow(Math.max(0, 1 - d / 30), 1.6), d };
}

let premierCri = true;
function evenementGardien(type, g) {
  const s = spatial(g.x, g.z);
  if (type === 'pas') sons.pasGardien(s.pan, s.proche);
  else if (type === 'frappe') sons.griffes(s.pan, Math.max(0.3, s.proche));
  else if (type === 'cri') {
    sons.cri(s.pan, Math.max(0.25, s.proche));
    if (!monde.ruee) message(premierCri ? 'Un Veilleur t\'a repéré ! Cours, et casse sa ligne de vue' : 'Repéré !', 3);
    premierCri = false;
  }
}

function capture(source) {
  if (etat.phase !== 'jeu') return;
  etat.phase = 'capture';
  etat.t = 0;
  etat.captures++;
  etat.flash = 1;
  joueur.hors = true;
  sons.capture();
  message(source instanceof Statue ? 'Une statue t\'a rattrapé…' : 'Le Veilleur t\'a attrapé…', 2.5);
}

function reapparaitre() {
  for (const n of noyaux) if (n.etat === 'porte') { n.etat = 'libre'; n.objet.visible = true; n.panache.visible = true; n.objet.position.copy(n.maison); }
  joueur.noyaux.length = 0;
  monde.statuesEveillees = false;
  for (const s of statues) s.reinitialiser();
  const d = donnees.depart;
  for (const g of gardiens) {
    if (monde.ruee || g.etat === 'chasse' || g.etat === 'attaque' || g.etat === 'alerte' || Math.hypot(g.x - d.position[0], g.z - d.position[2]) < 14) g.reinitialiser();
    else { g.etat = 'patrouille'; g.soupcon = 0; }
  }
  joueur.placer(d.position[0], d.position[2], d.cap);
  entrees.accroupi = false;
  sonar.charges = SONAR_MAX;
  majObjectif();
}

function rejouer() {
  for (const n of noyaux) { n.etat = 'libre'; n.vol = null; n.objet.visible = true; n.objet.position.copy(n.maison); }
  joueur.noyaux.length = 0;
  monde.ruee = false;
  monde.statuesEveillees = false;
  portail.actif = false;
  portail.mesh.visible = false;
  for (const s of statues) s.reinitialiser();
  for (const g of gardiens) g.reinitialiser();
  Object.assign(etat, { captures: 0, sonars: 0, deposes: 0, flash: 0, noir: 0 });
  sonar.charges = SONAR_MAX;
  sonar.pulses.length = 0;
  const d = donnees.depart;
  joueur.placer(d.position[0], d.position[2], d.cap);
  premierCri = true;
  majObjectif();
}

function majObjectif() {
  const portes = joueur ? joueur.noyaux.length : 0;
  let html = `<b>Noyaux</b> ${'◆'.repeat(etat.deposes)}${'◇'.repeat(5 - etat.deposes)} <span>${etat.deposes}/5 sur l'autel</span>`;
  if (portes) html += `<br><span class="chaud">En main : ${portes} · tu es plus chaud, donc plus visible</span>`;
  if (portail?.actif) html = '<b>Le portail est ouvert</b><br><span class="chaud">Fuis par l\'arche, au nord du temple !</span>';
  ui.objectif.innerHTML = html;
  if (tenu) tenu.visible = portes > 0;
}

function majNoyaux(dt, t) {
  const autel = donnees.autel;
  for (const n of noyaux) {
    const o = n.objet;
    if (n.etat === 'libre' || n.etat === 'pose') {
      const base = n.etat === 'libre' ? n.maison : n.socle;
      if (n.vol) {
        n.vol.t += dt / 0.9;
        const k = Math.min(1, n.vol.t), e = k * k * (3 - 2 * k);
        o.position.lerpVectors(n.vol.de, base, e);
        o.position.y += Math.sin(k * Math.PI) * 1.2;
        if (k >= 1) n.vol = null;
      } else o.position.set(base.x, base.y + Math.sin(t * 1.6 + n.i) * 0.06, base.z);
      n.cristal.rotation.z = t * 0.6 + n.i;
      n.a.rotation.set(t * 1.3 + n.i, t * 0.7, 0);
      n.b.rotation.set(0.6, t * -1.1 + n.i, t * 0.5);
      chaud(n.cristal, 0.85 + 0.15 * Math.sin(t * 3 + n.i));
      n.panache.visible = n.etat === 'libre' && !n.vol;
      n.panache.position.set(base.x, base.y, base.z);
      n.panache.children.forEach((seg, k) => {
        seg.position.x = Math.sin(t * 1.3 - k * 0.35 + n.i) * 0.025 * k;
        seg.position.z = Math.cos(t * 1.1 - k * 0.45 + n.i) * 0.025 * k;
      });
      chaud(n.a, n.etat === 'pose' ? 0.9 : 0.55);
      chaud(n.b, n.etat === 'pose' ? 0.9 : 0.55);
    }
    // ramasser
    if (n.etat === 'libre' && !n.vol && etat.phase === 'jeu') {
      const d = Math.hypot(o.position.x - joueur.x, o.position.z - joueur.z);
      if (d < 1.35 && Math.abs(o.position.y - (joueur.y + 1)) < 1.5) {
        n.etat = 'porte';
        o.visible = false;
        n.panache.visible = false;
        joueur.noyaux.push(n);
        sons.ramasser();
        etat.flash = Math.max(etat.flash, 0.25);
        const reste = noyaux.filter((m) => m.etat === 'libre').length;
        if (n.i === 4) {
          monde.statuesEveillees = true;
          monde.eveilDepuis = 0;
          sons.capture();
          message('Les statues se sont éveillées… Ne les quitte pas des yeux', 5);
        } else message(`Noyau récupéré : rapporte-le à l'autel du temple${reste ? ` (encore ${reste} à trouver)` : ''}`, 4);
        majObjectif();
      }
    }
  }
  // déposer à l'autel
  if (joueur.noyaux.length && etat.phase === 'jeu' && Math.hypot(joueur.x - autel[0], joueur.z - autel[2]) < 3.6 && joueur.y > autel[1] - 0.4) {
    for (const n of joueur.noyaux) {
      const s = donnees.socles[etat.deposes++];
      n.etat = 'pose';
      n.socle = new THREE.Vector3(s[0], s[1] + 0.32, s[2]);
      n.vol = { t: 0, de: new THREE.Vector3(joueur.x, joueur.yeux - 0.3, joueur.z) };
      n.objet.visible = true;
      if (n.i === 4) monde.statuesEveillees = false;
    }
    joueur.noyaux.length = 0;
    sons.deposer();
    if (etat.deposes >= 5) {
      message('Les cinq Noyaux brûlent sur l\'autel…', 2);
      setTimeout(ouvrirPortail, 1400);
    } else message(`Noyau déposé : ${etat.deposes}/5`, 3);
    majObjectif();
  }
}

function ouvrirPortail() {
  portail.actif = true;
  portail.mesh.visible = true;
  monde.ruee = true;
  sons.portail();
  message('Le portail s\'ouvre ! Les Veilleurs accourent : fuis par l\'arche !', 5);
  majObjectif();
}

// la statue est-elle vue ? (dans le cadre et pas cachée derrière le décor)
const v3 = new THREE.Vector3();
function regardee(s) {
  const oeil = { x: joueur.x, y: joueur.yeux, z: joueur.z };
  // la ligne de vue s'arrête 0,8 m avant la statue (sa propre emprise dans la carte des hauteurs)
  const dx = joueur.x - s.x, dz = joueur.z - s.z, d = Math.hypot(dx, dz) || 1;
  const bx = s.x + (dx / d) * Math.min(0.8, d * 0.5), bz = s.z + (dz / d) * Math.min(0.8, d * 0.5);
  for (const h of [0.6, 1.5, 2.1]) {
    v3.set(s.x, s.y + h, s.z).project(camera);
    if (v3.z < 1 && Math.abs(v3.x) < 1.08 && Math.abs(v3.y) < 1.12 && carte.visible(oeil, { x: bx, y: s.y + h, z: bz })) return true;
  }
  return false;
}

let coeurDans = 0;
function majDanger(dt) {
  let d = 0;
  for (const g of gardiens) d = Math.max(d, g.menace * Math.max(0.35, 1 - g.distJoueur / 40));
  if (monde.statuesEveillees) for (const s of statues) d = Math.max(d, 0.25 + 0.6 * Math.max(0, 1 - s.dist / 12));
  if (monde.ruee) d = Math.max(d, 0.5);
  etat.danger += (d - etat.danger) * Math.min(1, dt * 3);
  ui.oeil.style.setProperty('--n', etat.danger.toFixed(3));
  ui.oeil.classList.toggle('chasse', gardiens.some((g) => g.etat === 'chasse' || g.etat === 'attaque'));
  coeurDans -= dt;
  if (etat.danger > 0.3 && coeurDans <= 0) {
    sons.coeur(Math.min(1, etat.danger));
    coeurDans = 1.15 - 0.65 * etat.danger;
  }
}

function victoire() {
  etat.phase = 'fin';
  etat.flash = 1;
  sons.victoire();
  document.body.classList.remove('joue');
  if (document.pointerLockElement) document.exitPointerLock();
  const s = Math.round(etat.temps - etat.debut);
  ui.bilan.innerHTML = `Temps <b>${Math.floor(s / 60)} min ${String(s % 60).padStart(2, '0')} s</b> · Captures <b>${etat.captures}</b> · Sonars <b>${etat.sonars}</b>`;
  ui.fin.classList.add('visible');
}

// ---------- boucle ----------
const horloge = new THREE.Clock();
let dernierHUD = '';
function boucle() {
  const dt = Math.min(horloge.getDelta(), 0.05);
  etat.temps += dt;
  const t = etat.temps;
  if (joueur) {
    if (etat.phase === 'jeu') {
      let av = 0, la = 0;
      if (touches.has('KeyW') || touches.has('ArrowUp')) av += 1;
      if (touches.has('KeyS') || touches.has('ArrowDown')) av -= 1;
      if (touches.has('KeyA') || touches.has('ArrowLeft')) la -= 1;
      if (touches.has('KeyD') || touches.has('ArrowRight')) la += 1;
      av = THREE.MathUtils.clamp(av - tactile.dz + entrees.av, -1, 1);
      la = THREE.MathUtils.clamp(la + tactile.dx + entrees.la, -1, 1);
      const courir = touches.has('ShiftLeft') || touches.has('ShiftRight') || Math.hypot(tactile.dx, tactile.dz) > 1.1 || entrees.courir;
      const bruit = joueur.maj(dt, { av, la, courir, sauter: entrees.sauter, accroupi: entrees.accroupi });
      if (bruit) monde.bruits.push(bruit);
      sonar.charges = Math.min(SONAR_MAX, sonar.charges + dt / SONAR_RECHARGE);
    }
    entrees.sauter = false;
    if (etat.phase === 'jeu' || etat.phase === 'capture') {
      for (const g of gardiens) g.maj(dt, monde);
      monde.eveilDepuis += dt;
      let pierre = 0;
      for (const s of statues) {
        s.maj(dt, monde, regardee(s));
        pierre = Math.max(pierre, s.bouge * Math.max(0, 1 - s.dist / 20));
      }
      sons.pierre(pierre);
      monde.bruits.length = 0;
      majNoyaux(dt, t);
      majDanger(dt);
      // victoire : franchir l'arche quand le portail est ouvert
      if (portail.actif && etat.phase === 'jeu' && Math.abs(joueur.x - portail.x) < 1.15 && Math.abs(joueur.z - portail.z) < 0.45 && joueur.y < portail.base + 1) victoire();
    }
    if (etat.phase === 'capture') {
      etat.t += dt;
      etat.noir = etat.t < 0.5 ? 0 : etat.t < 1.4 ? (etat.t - 0.5) / 0.9 : etat.t < 1.8 ? 1 : Math.max(0, 1 - (etat.t - 1.8) / 0.9);
      if (etat.t >= 1.4 && !etat.reapparu) { reapparaitre(); etat.reapparu = true; }
      if (etat.t >= 2.7) { etat.phase = 'jeu'; etat.noir = 0; etat.reapparu = false; joueur.hors = false; }
    }
    animerPortail(t);
    if (tenu.visible) {
      tenu.rotation.set(0.3, t * 0.8, 0);
      tenu.position.y = -0.3 + Math.sin(t * 2) * 0.012 + joueur.balance * 0.4;
    }
    camera.position.set(joueur.x, joueur.yeux, joueur.z);
    camera.rotation.set(joueur.tangage, joueur.lacet, 0);
    // sonar et effets plein écran
    const u = dm.reglages;
    sonar.pulses.forEach((p, i) => u.uPulses.value[i].set(p.x, p.y, p.z, t - p.t0));
    for (let i = sonar.pulses.length; i < 4; i++) u.uPulses.value[i].w = -1;
    etat.flash = Math.max(0, etat.flash - dt * 1.6);
    u.uFlash.value = etat.flash * 0.85;
    u.uNoir.value = etat.noir;
    u.uDanger.value = etat.phase === 'jeu' ? Math.max(0, etat.danger - 0.15) * 0.9 : 0;
    // ATH (on ne touche au DOM que si quelque chose change)
    const hud = `${Math.floor(sonar.charges)}|${Math.round(joueur.endurance / 4)}|${joueur.accroupi}`;
    if (hud !== dernierHUD) {
      dernierHUD = hud;
      ui.sonar.innerHTML = 'Sonar ' + [0, 1, 2].map((k) => `<i class="${k < Math.floor(sonar.charges) ? 'plein' : ''}"></i>`).join('');
      ui.endurance.style.setProperty('--n', (joueur.endurance / 100).toFixed(2));
      ui.endurance.classList.toggle('pleine', joueur.endurance >= 99.5);
      document.body.classList.toggle('accroupi', joueur.accroupi);
    }
  }
  if (minuteurMessage > 0) {
    minuteurMessage -= dt;
    if (minuteurMessage <= 0) ui.message.classList.remove('visible');
  }
  dm.render(scene, camera, t);
  requestAnimationFrame(boucle);
}
boucle();

// accès pour les tests automatiques
window.JEU = {
  get joueur() { return joueur; }, get carte() { return carte; }, get portail() { return portail; }, get donnees() { return donnees; },
  gardiens, statues, noyaux, monde, etat, sonar, dm, touches, entrees, camera, commencer, lancerSonar, changerMode, ouvrirPortail,
};
