// Carte des hauteurs du niveau (calculée dans Blender par lancer de rayons) :
// collisions du joueur et des gardiens, ligne de vue, hauteur du sol.

export class Carte {
  constructor(c) {
    this.n = c.n;
    this.taille = c.taille;
    this.origine = c.origine;
    this.pas = c.taille / (c.n - 1);
    const octets = Uint8Array.from(atob(c.hauteurs), (ch) => ch.charCodeAt(0));
    const brut = new Uint16Array(octets.buffer, 0, this.n * this.n);
    this.h = new Float32Array(this.n * this.n);
    for (let i = 0; i < brut.length; i++) this.h[i] = brut[i] * c.echelle - c.decalage;
  }

  // hauteur d'une case (hors carte : mur)
  case(i, j) {
    if (i < 0 || j < 0 || i >= this.n || j >= this.n) return 99;
    return this.h[j * this.n + i];
  }

  // hauteur interpolée
  hauteur(x, z) {
    const fx = (x - this.origine) / this.pas, fz = (z - this.origine) / this.pas;
    const i = Math.floor(fx), j = Math.floor(fz), u = fx - i, v = fz - j;
    const a = this.case(i, j), b = this.case(i + 1, j), c = this.case(i, j + 1), d = this.case(i + 1, j + 1);
    return (a * (1 - u) + b * u) * (1 - v) + (c * (1 - u) + d * u) * v;
  }

  // plus haut point dans un disque (corps d'un personnage)
  hauteurMax(x, z, r) {
    let m = this.hauteur(x, z);
    for (let k = 0; k < 8; k++) {
      const a = (k / 8) * Math.PI * 2;
      m = Math.max(m, this.hauteur(x + Math.cos(a) * r, z + Math.sin(a) * r));
    }
    return m;
  }

  // vrai si rien du décor ne coupe le segment a -> b (points {x, y, z})
  visible(a, b) {
    const dx = b.x - a.x, dy = b.y - a.y, dz = b.z - a.z;
    const n = Math.ceil(Math.hypot(dx, dz) / (this.pas * 2));
    for (let k = 1; k < n; k++) {
      const t = k / n;
      if (this.hauteur(a.x + dx * t, a.z + dz * t) > a.y + dy * t) return false;
    }
    return true;
  }
}
