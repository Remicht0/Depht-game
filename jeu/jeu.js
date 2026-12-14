// Prototype jouable : exploration à la première personne, rendu en depth map.
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { MeshoptDecoder } from 'three/addons/libs/meshopt_decoder.module.js';
import { DepthMapRenderer, MODES } from './depthmap.js';

const HAUTEUR_YEUX = 1.65;
const MARCHE = 2.2, COURSE = 4.6;
const MARCHE_MAX = 0.45; // plus haute marche franchissable (m)
const LIMITE = 11.3;

const renderer = new THREE.WebGLRenderer({ antialias: false, powerPreference: 'high-performance' });
renderer.setPixelRatio(Math.min(devicePixelRatio, 1.5));
document.body.appendChild(renderer.domElement);
const camera = new THREE.PerspectiveCamera(62, 1, 0.05, 80);
camera.rotation.order = 'YXZ';
const dm = new DepthMapRenderer(renderer, { mode: 'thermique', near: 0.4, far: 28 });
const scene = new THREE.Scene();

function taille() {
  renderer.setSize(innerWidth, innerHeight);
  camera.aspect = innerWidth / innerHeight;
  camera.updateProjectionMatrix();
  dm.setSize(innerWidth, innerHeight);
}
addEventListener('resize', taille);
taille();

// ---------- carte des hauteurs : sol + tout ce qui est à moins de 2 m du sol ----------
const PAS = 0.08, N = Math.ceil(24 / PAS) + 1;
const hauteurs = new Float32Array(N * N).fill(-10);
function marquer(x, y, z) {
  const xi = Math.round((x + 12) / PAS), zi = Math.round((z + 12) / PAS);
  if (xi < 0 || zi < 0 || xi >= N || zi >= N) return;
  const k = zi * N + xi;
  if (y > hauteurs[k]) hauteurs[k] = y;
}
function rasteriser(mesh, filtre, filtrePoint) {
  const g = mesh.geometry, pos = g.attributes.position, idx = g.index;
  const m = mesh.matrixWorld, a = new THREE.Vector3(), b = new THREE.Vector3(), c = new THREE.Vector3();
  const nb = idx ? idx.count : pos.count;
  for (let t = 0; t < nb; t += 3) {
    const i0 = idx ? idx.getX(t) : t, i1 = idx ? idx.getX(t + 1) : t + 1, i2 = idx ? idx.getX(t + 2) : t + 2;
    a.fromBufferAttribute(pos, i0).applyMatrix4(m);
    b.fromBufferAttribute(pos, i1).applyMatrix4(m);
    c.fromBufferAttribute(pos, i2).applyMatrix4(m);
    if (filtrePoint) {
      // parois verticales : invisibles vues du dessus, on échantillonne leurs arêtes
      for (const [p, q] of [[a, b], [b, c], [c, a]]) {
        const n = Math.ceil(p.distanceTo(q) / (PAS * 0.5));
        for (let i = 0; i <= n; i++) {
          const t = i / Math.max(n, 1);
          const x = p.x + (q.x - p.x) * t, y = p.y + (q.y - p.y) * t, z = p.z + (q.z - p.z) * t;
          if (filtrePoint(x, y, z)) marquer(x, y, z);
        }
      }
    }
    if (filtre && !filtre(a, b, c)) continue;
    const x0 = Math.max(0, Math.floor((Math.min(a.x, b.x, c.x) + 12) / PAS)), x1 = Math.min(N - 1, Math.ceil((Math.max(a.x, b.x, c.x) + 12) / PAS));
    const z0 = Math.max(0, Math.floor((Math.min(a.z, b.z, c.z) + 12) / PAS)), z1 = Math.min(N - 1, Math.ceil((Math.max(a.z, b.z, c.z) + 12) / PAS));
    const det = (b.z - c.z) * (a.x - c.x) + (c.x - b.x) * (a.z - c.z);
    if (Math.abs(det) < 1e-9) continue;
    for (let zi = z0; zi <= z1; zi++) {
      const pz = zi * PAS - 12;
      for (let xi = x0; xi <= x1; xi++) {
        const px = xi * PAS - 12;
        const l1 = ((b.z - c.z) * (px - c.x) + (c.x - b.x) * (pz - c.z)) / det;
        const l2 = ((c.z - a.z) * (px - c.x) + (a.x - c.x) * (pz - c.z)) / det;
        const l3 = 1 - l1 - l2;
        if (l1 < -0.02 || l2 < -0.02 || l3 < -0.02) continue;
        const h = l1 * a.y + l2 * b.y + l3 * c.y;
        const k = zi * N + xi;
        if (h > hauteurs[k]) hauteurs[k] = h;
      }
    }
  }
}
function hauteur(x, z) {
  const fx = Math.min(N - 1.001, Math.max(0, (x + 12) / PAS)), fz = Math.min(N - 1.001, Math.max(0, (z + 12) / PAS));
  const xi = Math.floor(fx), zi = Math.floor(fz), u = fx - xi, v = fz - zi;
  const h = (i, j) => hauteurs[j * N + i];
  return (h(xi, zi) * (1 - u) + h(xi + 1, zi) * u) * (1 - v) + (h(xi, zi + 1) * (1 - u) + h(xi + 1, zi + 1) * u) * v;
}

// ---------- chargement ----------
const info = document.getElementById('info');
const loader = new GLTFLoader().setMeshoptDecoder(MeshoptDecoder);
function charger(fichier, secours) {
  loader.load(fichier, installer, (p) => {
    if (p.total) info.textContent = `Chargement… ${Math.round(p.loaded / p.total * 100)} %`;
  }, (e) => {
    if (secours) charger(secours, null); // décodeur compressé indisponible : version simple
    else info.textContent = 'Erreur de chargement : ' + e;
  });
}
function installer(g) {
  scene.add(g.scene);
  g.scene.updateMatrixWorld(true);
  let terrain = null;
  const autres = [];
  // le terrain est le seul maillage de plus de 20 m de large (les noms sont retirés à la compression)
  g.scene.traverse((o) => {
    if (!o.isMesh) return;
    const bb = new THREE.Box3().setFromObject(o);
    if (bb.max.x - bb.min.x > 20) terrain = o;
    else autres.push(o);
  });
  rasteriser(terrain);
  const sol = hauteurs.slice();
  const solA = (x, z) => {
    const xi = Math.round((x + 12) / PAS), zi = Math.round((z + 12) / PAS);
    return sol[Math.min(N - 1, Math.max(0, zi)) * N + Math.min(N - 1, Math.max(0, xi))];
  };
  for (const o of autres) rasteriser(o, (a, b, c) => Math.max(a.y, b.y, c.y) < solA(a.x, a.z) + 2.0, (x, y, z) => y < solA(x, z) + 2.0);
  joueur.y = hauteur(joueur.x, joueur.z);
  document.body.classList.add('pret');
  info.textContent = 'Cliquer pour explorer';
  window.PRET = true;
}
// une page hôte peut fournir d'autres adresses de fichiers (window.FICHIERS)
const fichiers = window.FICHIERS || {};
charger(fichiers.principal || 'assets/ruines.glb', fichiers.secours || 'assets/ruines_simple.glb');

// ---------- contrôles ----------
const joueur = { x: 0.3, z: 6.5, y: 0, lacet: 0.03, tangage: -0.04, oeil: HAUTEUR_YEUX, pas: 0 };
const touches = new Set();
addEventListener('keydown', (e) => {
  touches.add(e.code);
  const n = parseInt(e.key, 10);
  if (n >= 1 && n <= MODES.length) changerMode(MODES[n - 1]);
});
addEventListener('keyup', (e) => touches.delete(e.code));
const canvas = renderer.domElement;
canvas.addEventListener('click', () => { if (matchMedia('(pointer: fine)').matches) canvas.requestPointerLock?.(); });
addEventListener('mousemove', (e) => {
  if (document.pointerLockElement !== canvas) return;
  joueur.lacet -= e.movementX * 0.0022;
  joueur.tangage = THREE.MathUtils.clamp(joueur.tangage - e.movementY * 0.0022, -1.4, 1.4);
});
document.addEventListener('pointerlockchange', () => document.body.classList.toggle('joue', document.pointerLockElement === canvas));

// tactile : moitié gauche = déplacement, moitié droite = regard
const tactile = { depl: null, regard: null, dx: 0, dz: 0 };
canvas.addEventListener('touchstart', (e) => {
  document.body.classList.add('joue');
  for (const t of e.changedTouches) {
    if (t.clientX < innerWidth / 2 && !tactile.depl) tactile.depl = { id: t.identifier, x: t.clientX, y: t.clientY };
    else if (!tactile.regard) tactile.regard = { id: t.identifier, x: t.clientX, y: t.clientY };
  }
}, { passive: true });
canvas.addEventListener('touchmove', (e) => {
  for (const t of e.changedTouches) {
    if (tactile.depl && t.identifier === tactile.depl.id) {
      tactile.dx = THREE.MathUtils.clamp((t.clientX - tactile.depl.x) / 60, -1, 1);
      tactile.dz = THREE.MathUtils.clamp((t.clientY - tactile.depl.y) / 60, -1, 1);
    } else if (tactile.regard && t.identifier === tactile.regard.id) {
      joueur.lacet -= (t.clientX - tactile.regard.x) * 0.005;
      joueur.tangage = THREE.MathUtils.clamp(joueur.tangage - (t.clientY - tactile.regard.y) * 0.005, -1.4, 1.4);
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

const nomMode = document.getElementById('mode');
function changerMode(m) {
  dm.mode = m;
  nomMode.textContent = `${MODES.indexOf(m) + 1} · ${m}`;
  document.body.classList.toggle('thermique', m === 'thermique');
}
document.getElementById('suivant').addEventListener('click', (e) => {
  e.stopPropagation();
  changerMode(MODES[(MODES.indexOf(dm.mode) + 1) % MODES.length]);
});
changerMode('thermique');

// ---------- boucle ----------
const horloge = new THREE.Clock();
function deplacer(dt) {
  let av = 0, la = 0;
  if (touches.has('KeyW') || touches.has('ArrowUp')) av += 1;
  if (touches.has('KeyS') || touches.has('ArrowDown')) av -= 1;
  if (touches.has('KeyA') || touches.has('ArrowLeft')) la -= 1;
  if (touches.has('KeyD') || touches.has('ArrowRight')) la += 1;
  av -= tactile.dz; la += tactile.dx;
  const n = Math.hypot(av, la);
  if (n < 0.05) return 0;
  if (n > 1) { av /= n; la /= n; }
  const v = (touches.has('ShiftLeft') || touches.has('ShiftRight') ? COURSE : MARCHE) * dt;
  const s = Math.sin(joueur.lacet), c = Math.cos(joueur.lacet);
  const dx = (-s * av + c * la) * v, dz = (-c * av - s * la) * v;
  const essai = (x, z) => {
    if (Math.abs(x) > LIMITE || Math.abs(z) > LIMITE) return false;
    return hauteur(x, z) - joueur.y < MARCHE_MAX;
  };
  // glisse le long des obstacles : on tente le mouvement complet, puis chaque axe
  if (essai(joueur.x + dx, joueur.z + dz)) { joueur.x += dx; joueur.z += dz; }
  else if (essai(joueur.x + dx, joueur.z)) joueur.x += dx;
  else if (essai(joueur.x, joueur.z + dz)) joueur.z += dz;
  return v / dt;
}

function boucle() {
  const dt = Math.min(horloge.getDelta(), 0.05);
  if (window.PRET) {
    const vitesse = deplacer(dt);
    const cible = hauteur(joueur.x, joueur.z);
    joueur.y += (cible - joueur.y) * Math.min(1, dt * (cible > joueur.y ? 14 : 8));
    joueur.pas += vitesse * dt * 1.9;
    const balancement = vitesse > 0 ? Math.sin(joueur.pas * 2) * 0.025 : 0;
    camera.position.set(joueur.x, joueur.y + joueur.oeil + balancement, joueur.z);
    camera.rotation.set(joueur.tangage, joueur.lacet, 0);
  }
  dm.render(scene, camera, horloge.elapsedTime);
  requestAnimationFrame(boucle);
}
boucle();

// accès pour les tests automatiques
window.JEU = { joueur, touches, hauteur, changerMode, dm };
