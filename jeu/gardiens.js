// Les Veilleurs (gardiens animés) et les statues qui bougent quand on ne les regarde pas.
import * as THREE from 'three';
import * as SkeletonUtils from 'three/addons/utils/SkeletonUtils.js';

// vitesses auxquelles les clips ont été animés dans Blender (pieds sans glisser)
const VITESSE_CLIP = { marche: 1.34, course: 4.44 };
const VUE = 14;                          // portée de vue (m), joueur debout sans Noyau
const CHAMP = Math.cos(THREE.MathUtils.degToRad(60));
const V_PATROUILLE = 1.25, V_ENQUETE = 1.7, V_CHASSE = 4.25;
const PORTEE_ATTAQUE = 1.9;

function ecartAngle(a, b) {
  let d = b - a;
  while (d > Math.PI) d -= Math.PI * 2;
  while (d < -Math.PI) d += Math.PI * 2;
  return d;
}

export class Gardien {
  constructor({ modele, clips, chemin, carte }) {
    this.objet = SkeletonUtils.clone(modele);
    this.objet.traverse((o) => {
      if (o.isMesh) {
        o.userData.chaleur = 1;
        o.frustumCulled = false;
      }
    });
    this.mixer = new THREE.AnimationMixer(this.objet);
    this.actions = {};
    for (const c of clips) {
      const a = this.mixer.clipAction(c);
      if (c.name === 'attaque' || c.name === 'cri') {
        a.setLoop(THREE.LoopOnce);
        a.clampWhenFinished = true;
      }
      this.actions[c.name] = a;
    }
    this.chemin = chemin.map(([x, z]) => ({ x, z }));
    this.carte = carte;
    this.reinitialiser();
  }

  reinitialiser() {
    const p = this.chemin[0];
    this.x = p.x;
    this.z = p.z;
    this.y = this.carte.hauteur(p.x, p.z);
    const q = this.chemin[1];
    this.cap = Math.atan2(q.x - p.x, q.z - p.z);
    this.ip = 1;
    this.etat = 'patrouille';
    this.minuteur = 0;
    this.soupcon = 0;
    this.fouille = 0;
    this.bloque = 0;
    this.cote = 1;
    this.v = 0;
    this.cyclePas = 0;
    this.dernier = null;
    this.vuJoueur = false;
    this.perduDepuis = 0;
    this.temps = Math.random() * 10;
    this.mixer.stopAllAction();
    this.courante = null;
    this.jouer('marche', 0);
    this.placer();
  }

  jouer(nom, fondu = 0.3) {
    const a = this.actions[nom];
    if (this.courante === a) return a;
    a.reset().setEffectiveTimeScale(1).setEffectiveWeight(1).play();
    if (this.courante && fondu > 0) this.courante.crossFadeTo(a, fondu, false);
    else if (this.courante) this.courante.stop();
    this.courante = a;
    this.anim = nom;
    return a;
  }

  placer() {
    this.objet.position.set(this.x, this.y, this.z);
    this.objet.rotation.y = this.cap;
  }

  // un pas est-il possible ? (marches de 60 cm au plus, pas de saut dans le vide)
  libre(x, z) {
    const h = this.carte.hauteurMax(x, z, 0.4);
    const ici = this.carte.hauteur(this.x, this.z);
    return h - ici < 0.6 && h > ici - 2.5;
  }

  tourner(vers, dt, vitesse) {
    const d = ecartAngle(this.cap, vers);
    this.cap += Math.sign(d) * Math.min(Math.abs(d), vitesse * dt);
  }

  // marche vers (x, z) en contournant les obstacles ; renvoie la distance restante
  aller(x, z, vitesse, dt, anim) {
    const dx = x - this.x, dz = z - this.z, d = Math.hypot(dx, dz);
    if (d < 0.1) { this.v = 0; return d; }
    const dir = Math.atan2(dx, dz);
    let choisi = null;
    for (const ecart of [0, 0.45, -0.45, 0.9, -0.9, 1.4, -1.4, 2.0, -2.0, 2.6, -2.6]) {
      const a = dir + ecart * this.cote;
      if (this.libre(this.x + Math.sin(a) * 0.9, this.z + Math.cos(a) * 0.9)) { choisi = a; break; }
    }
    if (choisi === null) {
      this.bloque += dt;
      this.cote = -this.cote;
      this.v = 0;
      this.jouer('attente');
      return d;
    }
    this.bloque = choisi === dir ? Math.max(0, this.bloque - dt) : this.bloque + dt * 0.25;
    this.tourner(choisi, dt, vitesse > 2.5 ? 6 : 3);
    const v = vitesse * Math.max(0.25, Math.cos(ecartAngle(this.cap, choisi)));
    const nx = this.x + Math.sin(this.cap) * v * dt, nz = this.z + Math.cos(this.cap) * v * dt;
    if (this.libre(nx, nz)) { this.x = nx; this.z = nz; }
    else if (this.libre(nx, this.z)) this.x = nx;
    else if (this.libre(this.x, nz)) this.z = nz;
    this.v = v;
    const a = this.jouer(anim);
    a.setEffectiveTimeScale(v / VITESSE_CLIP[anim]);
    return d;
  }

  percevoir(dt, monde) {
    const j = monde.joueur;
    const dx = j.x - this.x, dz = j.z - this.z, dist = Math.hypot(dx, dz);
    this.distJoueur = dist;
    let voit = false;
    if (!j.hors) {
      const cos = (dx * Math.sin(this.cap) + dz * Math.cos(this.cap)) / Math.max(dist, 1e-3);
      // chaque Noyau porté rend le joueur plus chaud, donc visible de plus loin ; accroupi, il se fait petit
      let portee = (VUE + 3.5 * j.noyaux.length) * (j.accroupi ? 0.55 : 1);
      if (this.etat === 'chasse' || this.etat === 'attaque') portee = Math.max(portee * 1.7, 22);
      const champ = this.etat === 'chasse' ? -0.3 : CHAMP;
      if (dist < portee && (cos > champ || dist < 2.4)) {
        voit = this.carte.visible({ x: this.x, y: this.y + 1.95, z: this.z }, { x: j.x, y: j.y + (j.accroupi ? 0.75 : 1.35), z: j.z });
      }
      if (monde.ruee) voit = true; // portail ouvert : ils sentent le joueur partout
      if (voit) {
        const vitesse = 0.95 * (1.7 - dist / portee) * (j.court ? 1.5 : 1);
        this.soupcon = Math.min(1, this.soupcon + dt * vitesse);
        this.dernier = { x: j.x, z: j.z };
      }
    }
    if (!voit) this.soupcon = Math.max(0, this.soupcon - dt * (this.etat === 'patrouille' ? 0.2 : 0.06));
    this.vuJoueur = voit;
    return voit;
  }

  enqueter(x, z, fouille = 5) {
    if (this.etat === 'chasse' || this.etat === 'attaque' || this.etat === 'alerte') return;
    this.etat = 'enquete';
    this.cible = { x, z };
    this.fouille = 0;
    this.dureeFouille = fouille;
    this.bloque = 0;
  }

  alerter(monde) {
    this.etat = 'alerte';
    this.minuteur = 1.35;
    this.v = 0;
    this.jouer('cri', 0.15);
    monde.evenement('cri', this);
  }

  attaquer(monde) {
    this.etat = 'attaque';
    this.frappe = false;
    this.v = 0;
    this.jouer('attaque', 0.12);
    monde.evenement('attaque', this);
  }

  pointProche() {
    let m = 0, md = Infinity;
    this.chemin.forEach((p, i) => {
      const d = Math.hypot(p.x - this.x, p.z - this.z);
      if (d < md) { md = d; m = i; }
    });
    return m;
  }

  maj(dt, monde) {
    this.temps += dt;
    this.minuteur -= dt;
    const j = monde.joueur;
    const voit = this.percevoir(dt, monde);
    // bruits entendus (pas de course, atterrissages, sonar)
    if (this.etat === 'patrouille' || this.etat === 'enquete') {
      for (const b of monde.bruits) {
        if (Math.hypot(b.x - this.x, b.z - this.z) < b.rayon) {
          this.enqueter(b.x, b.z, b.sonar ? 6 : 4);
          this.soupcon = Math.max(this.soupcon, 0.35);
        }
      }
    }
    if (monde.ruee && this.etat !== 'chasse' && this.etat !== 'attaque' && this.etat !== 'alerte') this.alerter(monde);

    switch (this.etat) {
      case 'patrouille': {
        if (this.soupcon >= 1) { this.alerter(monde); break; }
        if (voit && this.soupcon > 0.45) { this.enqueter(j.x, j.z); break; }
        if (this.minuteur > 0) {
          this.v = 0;
          this.jouer('attente');
          break;
        }
        const p = this.chemin[this.ip];
        if (this.aller(p.x, p.z, V_PATROUILLE, dt, 'marche') < 0.7 || this.bloque > 3) {
          this.ip = (this.ip + 1) % this.chemin.length;
          this.minuteur = 1.2 + Math.random() * 2;
          this.bloque = 0;
        }
        break;
      }
      case 'enquete': {
        if (this.soupcon >= 1) { this.alerter(monde); break; }
        if (voit && this.soupcon > 0.3) this.cible = { x: j.x, z: j.z };
        if (this.fouille <= 0) {
          if (this.aller(this.cible.x, this.cible.z, V_ENQUETE, dt, 'marche') < 1.0 || this.bloque > 2.5) {
            this.fouille = this.dureeFouille;
          }
        } else {
          // regarde autour de lui
          this.v = 0;
          this.jouer('attente');
          this.cap += Math.sin(this.temps * 0.9) * dt * 1.6;
          this.fouille -= dt;
          if (this.fouille <= 0) {
            this.etat = 'patrouille';
            this.ip = this.pointProche();
            this.minuteur = 0;
            this.fouille = 0;
          }
        }
        break;
      }
      case 'alerte': {
        this.v = 0;
        this.tourner(Math.atan2(j.x - this.x, j.z - this.z), dt, 5);
        if (this.minuteur <= 0) { this.etat = 'chasse'; this.perduDepuis = 0; this.bloque = 0; }
        break;
      }
      case 'chasse': {
        if (voit) { this.perduDepuis = 0; this.dernier = { x: j.x, z: j.z }; } else this.perduDepuis += dt;
        const c = this.dernier || { x: j.x, z: j.z };
        const d = this.aller(c.x, c.z, V_CHASSE, dt, 'course');
        if (voit && this.distJoueur < PORTEE_ATTAQUE && Math.abs(j.y - this.y) < 1.3) { this.attaquer(monde); break; }
        if (!voit && (d < 1.2 || this.perduDepuis > 6 || this.bloque > 2)) {
          this.etat = 'patrouille';
          this.soupcon = 0.5;
          this.enqueter(c.x, c.z, 6);
          this.fouille = 6;
        }
        break;
      }
      case 'attaque': {
        this.v = 0;
        this.tourner(Math.atan2(j.x - this.x, j.z - this.z), dt, 3);
        const a = this.actions.attaque;
        if (!this.frappe && a.time > 0.5) {
          this.frappe = true;
          const dx = j.x - this.x, dz = j.z - this.z, dist = Math.hypot(dx, dz);
          const cos = (dx * Math.sin(this.cap) + dz * Math.cos(this.cap)) / Math.max(dist, 1e-3);
          monde.evenement('frappe', this);
          if (!j.hors && dist < 2.4 && cos > 0.2 && Math.abs(j.y - this.y) < 1.4) monde.capture(this);
        }
        if (a.time >= a.getClip().duration - 0.05) {
          this.etat = 'chasse';
          this.perduDepuis = 0;
        }
        break;
      }
    }

    // pas lourds (son), hauteur du sol, animation
    if (this.v > 0.3) {
      this.cyclePas += this.v * dt;
      const pas = this.anim === 'course' ? 1.55 : 0.8;
      if (this.cyclePas > pas) { this.cyclePas -= pas; monde.evenement('pas', this); }
    }
    const sol = this.carte.hauteur(this.x, this.z);
    this.y += (sol - this.y) * Math.min(1, dt * 10);
    this.mixer.update(dt);
    this.placer();
  }

  // 0 = calme, 1 = te poursuit
  get menace() {
    if (this.etat === 'chasse' || this.etat === 'attaque') return 1;
    if (this.etat === 'alerte') return 0.9;
    return this.soupcon * 0.7;
  }
}

// Statue : un Veilleur pétrifié. Froide (invisible à la chaleur). Une fois éveillée,
// elle avance vers le joueur dès qu'il ne la regarde plus.
export class Statue {
  constructor({ modele, clips, position, rotation, pose, carte }) {
    this.objet = SkeletonUtils.clone(modele);
    this.objet.traverse((o) => {
      if (o.isMesh) {
        o.userData.chaleur = 0;
        o.frustumCulled = false;
      }
    });
    const mixer = new THREE.AnimationMixer(this.objet);
    const clip = clips.find((c) => c.name === pose[0]);
    mixer.clipAction(clip).play();
    mixer.setTime(pose[1]); // pose figée, jamais mise à jour ensuite
    this.carte = carte;
    this.maison = { x: position[0], y: position[1], z: position[2], cap: THREE.MathUtils.degToRad(rotation) };
    this.reinitialiser();
  }

  reinitialiser() {
    Object.assign(this, { x: this.maison.x, y: this.maison.y, z: this.maison.z, cap: this.maison.cap, bouge: 0 });
    this.placer();
  }

  placer() {
    this.objet.position.set(this.x, this.y, this.z);
    this.objet.rotation.y = this.cap;
  }

  // vue : la statue est-elle dans le champ de la caméra et non cachée ?
  maj(dt, monde, regardee) {
    this.bouge = 0;
    const j = monde.joueur;
    const dx = j.x - this.x, dz = j.z - this.z, dist = Math.hypot(dx, dz);
    this.dist = dist;
    if (!monde.statuesEveillees || monde.eveilDepuis < 1.5 || regardee || j.hors || dist > 22) return;
    this.cap = Math.atan2(dx, dz); // se tourne vers toi quand tu as le dos tourné
    if (dist < 1.25) { monde.capture(this); return; }
    const v = 2.3 * dt;
    const nx = this.x + (dx / dist) * v, nz = this.z + (dz / dist) * v;
    const prochePiedestal = Math.hypot(nx - this.maison.x, nz - this.maison.z) < 0.9;
    const h = prochePiedestal ? this.maison.y : this.carte.hauteur(nx, nz);
    if (prochePiedestal || h - this.y < 0.9) {
      this.x = nx;
      this.z = nz;
      this.y = h;
      this.bouge = 1;
    }
    this.placer();
  }
}
