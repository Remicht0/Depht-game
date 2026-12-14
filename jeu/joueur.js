// Le joueur : marche, course (endurance), saut, accroupi, collisions sur la carte des hauteurs.

const RAYON = 0.3;
const MARCHE_MAX = 0.45;   // plus haute marche franchie sans sauter
const GRAVITE = 13;
const SAUT = 4.9;          // ≈ 0,9 m de saut : de quoi escalader la corniche
const V_MARCHE = 2.6, V_COURSE = 4.9, V_ACCROUPI = 1.35;
const LIMITE = 24.5;       // rayon de la vallée (au-delà : les falaises)

export class Joueur {
  constructor(carte, sons) {
    this.carte = carte;
    this.sons = sons;
    this.noyaux = [];
    this.placer(0, 19.5, 0);
  }

  placer(x, z, lacet) {
    this.x = x;
    this.z = z;
    this.y = this.carte.hauteurMax(x, z, 0.12);
    this.yCam = this.y;
    this.vx = this.vz = this.vy = 0;
    this.auSol = true;
    this.lacet = lacet;
    this.tangage = -0.05;
    this.accroupi = false;
    this.court = false;
    this.endurance = 100;
    this.essouffle = false;
    this.repos = 0;
    this.oeil = 1.62;
    this.cyclePas = 0;
    this.balance = 0;
    this.hors = false;
  }

  libre(x, z) {
    if (x * x + z * z > LIMITE * LIMITE) return false;
    return this.carte.hauteurMax(x, z, RAYON) <= this.y + MARCHE_MAX;
  }

  // e : { av, la, courir, sauter, accroupi } ; renvoie le bruit produit ce pas-ci (ou null)
  maj(dt, e) {
    let bruit = null;
    this.accroupi = e.accroupi && this.auSol ? true : e.accroupi && this.accroupi;
    let av = e.av, la = e.la;
    const n = Math.hypot(av, la);
    if (n > 1) { av /= n; la /= n; }
    const bouge = n > 0.05;
    const courir = e.courir && bouge && !this.accroupi && !this.essouffle && this.endurance > 0;
    if (courir) {
      this.endurance = Math.max(0, this.endurance - 19 * dt);
      this.repos = 0;
      if (this.endurance === 0) this.essouffle = true;
    } else {
      this.repos += dt;
      if (this.repos > 0.7) this.endurance = Math.min(100, this.endurance + 15 * dt);
      if (this.endurance > 30) this.essouffle = false;
    }
    this.court = courir;
    const vmax = this.accroupi ? V_ACCROUPI : courir ? V_COURSE : V_MARCHE;
    const s = Math.sin(this.lacet), c = Math.cos(this.lacet);
    const cx = (-s * av + c * la) * vmax, cz = (-c * av - s * la) * vmax;
    const k = Math.min(1, dt * (this.auSol ? 12 : 2.5));
    this.vx += (cx - this.vx) * k;
    this.vz += (cz - this.vz) * k;

    // déplacement horizontal : on glisse le long des obstacles
    const dx = this.vx * dt, dz = this.vz * dt;
    if (this.libre(this.x + dx, this.z + dz)) { this.x += dx; this.z += dz; }
    else if (this.libre(this.x + dx, this.z)) { this.x += dx; this.vz *= 0.5; }
    else if (this.libre(this.x, this.z + dz)) { this.z += dz; this.vx *= 0.5; }
    else { this.vx = this.vz = 0; }

    // vertical : marches, saut, chute
    const sol = this.carte.hauteurMax(this.x, this.z, 0.12);
    if (this.auSol) {
      if (e.sauter && !this.accroupi) {
        this.vy = SAUT;
        this.auSol = false;
        this.sons.pas(0.6);
      } else if (sol < this.y - 0.4) {
        this.auSol = false;
        this.vy = 0;
      } else {
        this.y = sol;
      }
    }
    if (!this.auSol) {
      this.vy -= GRAVITE * dt;
      this.y += this.vy * dt;
      if (this.y <= sol) {
        const choc = -this.vy;
        this.y = sol;
        this.vy = 0;
        this.auSol = true;
        if (choc > 4.5) {
          this.sons.atterrir();
          bruit = { x: this.x, z: this.z, rayon: 7 };
        } else this.sons.pas(0.5);
      }
    }

    // caméra : hauteur des yeux, marches lissées, balancement
    this.oeil += ((this.accroupi ? 0.95 : 1.62) - this.oeil) * Math.min(1, dt * 10);
    this.yCam += (this.y - this.yCam) * Math.min(1, dt * (this.auSol ? 14 : 60));
    const vh = Math.hypot(this.vx, this.vz);
    if (this.auSol && vh > 0.4) {
      const foulee = courir ? 1.45 : this.accroupi ? 0.6 : 0.95;
      this.cyclePas += (vh * dt) / foulee;
      if (this.cyclePas >= 1) {
        this.cyclePas -= 1;
        this.sons.pas(courir ? 1.3 : this.accroupi ? 0.2 : 0.65);
        const rayon = courir ? 11 : this.accroupi ? 0 : 3.5;
        if (rayon > 0 && !bruit) bruit = { x: this.x, z: this.z, rayon };
      }
      this.balance = Math.sin(this.cyclePas * Math.PI * 2) * (courir ? 0.045 : 0.022);
    } else {
      this.balance *= 1 - Math.min(1, dt * 8);
    }
    return bruit;
  }

  get yeux() {
    return this.yCam + this.oeil + this.balance;
  }
}
