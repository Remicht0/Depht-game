// Sons fabriqués en code (Web Audio) : aucun fichier audio.
// Vent, pas, sonar, noyaux, battements de cœur, cris et pas des Veilleurs, pierre qui frotte, portail.

export class Sons {
  constructor() {
    this.ctx = null;
    this.actif = true;
  }

  // à appeler sur un geste du joueur (règle des navigateurs)
  demarrer() {
    if (this.ctx) { this.ctx.resume(); return; }
    const AC = window.AudioContext || window.webkitAudioContext;
    if (!AC) return;
    const ctx = (this.ctx = new AC());
    this.sortie = ctx.createGain();
    this.sortie.gain.value = 0.8;
    const comp = ctx.createDynamicsCompressor();
    this.sortie.connect(comp).connect(ctx.destination);
    // réverbération courte (vallée de pierre)
    this.reverb = ctx.createConvolver();
    this.reverb.buffer = this.reponse(2.2, 2.5);
    const retour = ctx.createGain();
    retour.gain.value = 0.35;
    this.reverb.connect(retour).connect(this.sortie);
    this.bruitBuf = this.bruit(2);
    this.vent();
    this.pierreVoix = this.boucleBruit(260, 0, 'lowpass', 0.9);
    this.portailVoix = null;
  }

  couper(oui) {
    this.actif = !oui;
    if (this.sortie) this.sortie.gain.setTargetAtTime(oui ? 0 : 0.8, this.ctx.currentTime, 0.05);
  }

  bruit(sec) {
    const b = this.ctx.createBuffer(1, this.ctx.sampleRate * sec, this.ctx.sampleRate);
    const d = b.getChannelData(0);
    for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;
    return b;
  }

  reponse(sec, decroissance) {
    const n = this.ctx.sampleRate * sec;
    const b = this.ctx.createBuffer(2, n, this.ctx.sampleRate);
    for (let c = 0; c < 2; c++) {
      const d = b.getChannelData(c);
      for (let i = 0; i < n; i++) d[i] = (Math.random() * 2 - 1) * Math.pow(1 - i / n, decroissance);
    }
    return b;
  }

  // envoie un nœud vers la sortie, avec panoramique et part de réverbération
  brancher(noeud, pan = 0, rev = 0.3) {
    const p = this.ctx.createStereoPanner();
    p.pan.value = Math.max(-1, Math.min(1, pan));
    noeud.connect(p);
    p.connect(this.sortie);
    if (rev > 0) {
      const g = this.ctx.createGain();
      g.gain.value = rev;
      p.connect(g).connect(this.reverb);
    }
  }

  boucleBruit(freq, gain, type = 'bandpass', q = 1) {
    const src = this.ctx.createBufferSource();
    src.buffer = this.bruitBuf;
    src.loop = true;
    const f = this.ctx.createBiquadFilter();
    f.type = type;
    f.frequency.value = freq;
    f.Q.value = q;
    const g = this.ctx.createGain();
    g.gain.value = gain;
    src.connect(f).connect(g);
    this.brancher(g, 0, 0.2);
    src.start();
    return { src, f, g };
  }

  vent() {
    const v = this.boucleBruit(420, 0.05, 'bandpass', 0.7);
    // le vent monte et retombe
    const lfo = this.ctx.createOscillator();
    lfo.frequency.value = 0.07;
    const prof = this.ctx.createGain();
    prof.gain.value = 180;
    lfo.connect(prof).connect(v.f.frequency);
    const lfo2 = this.ctx.createOscillator();
    lfo2.frequency.value = 0.045;
    const prof2 = this.ctx.createGain();
    prof2.gain.value = 0.025;
    lfo2.connect(prof2).connect(v.g.gain);
    lfo.start();
    lfo2.start();
    // bourdon grave
    for (const f of [55, 55.4, 82.6]) {
      const o = this.ctx.createOscillator();
      o.frequency.value = f;
      const g = this.ctx.createGain();
      g.gain.value = 0.012;
      o.connect(g);
      this.brancher(g, 0, 0.5);
      o.start();
    }
  }

  // enveloppe percussive sur un son de bruit filtré
  coup(freq, duree, gain, { pan = 0, rev = 0.3, type = 'lowpass', q = 1, retard = 0 } = {}) {
    if (!this.ctx || !this.actif) return;
    const t = this.ctx.currentTime + retard;
    const src = this.ctx.createBufferSource();
    src.buffer = this.bruitBuf;
    src.playbackRate.value = 0.7 + Math.random() * 0.6;
    const f = this.ctx.createBiquadFilter();
    f.type = type;
    f.frequency.value = freq;
    f.Q.value = q;
    const g = this.ctx.createGain();
    g.gain.setValueAtTime(0, t);
    g.gain.linearRampToValueAtTime(gain, t + 0.005);
    g.gain.exponentialRampToValueAtTime(0.0005, t + duree);
    src.connect(f).connect(g);
    this.brancher(g, pan, rev);
    src.start(t, Math.random());
    src.stop(t + duree + 0.05);
  }

  ton(freq, duree, gain, { type = 'sine', pan = 0, rev = 0.4, fin = null, retard = 0, attaque = 0.01 } = {}) {
    if (!this.ctx || !this.actif) return;
    const t = this.ctx.currentTime + retard;
    const o = this.ctx.createOscillator();
    o.type = type;
    o.frequency.setValueAtTime(freq, t);
    if (fin) o.frequency.exponentialRampToValueAtTime(fin, t + duree);
    const g = this.ctx.createGain();
    g.gain.setValueAtTime(0, t);
    g.gain.linearRampToValueAtTime(gain, t + attaque);
    g.gain.exponentialRampToValueAtTime(0.0005, t + duree);
    o.connect(g);
    this.brancher(g, pan, rev);
    o.start(t);
    o.stop(t + duree + 0.05);
  }

  pas(fort = 1) {
    this.coup(700 + Math.random() * 400, 0.12, 0.11 * fort, { rev: 0.1 });
    this.coup(180, 0.09, 0.12 * fort, { rev: 0.05 });
  }

  atterrir() {
    this.coup(260, 0.25, 0.3, { rev: 0.2 });
  }

  sonar() {
    this.ton(1250, 1.4, 0.22, { fin: 620, rev: 0.9 });
    this.ton(2500, 0.5, 0.06, { fin: 1240, rev: 0.9 });
    for (let k = 1; k <= 3; k++) this.ton(1250 * Math.pow(0.85, k), 0.9, 0.06 / k, { fin: 600, retard: k * 0.32, rev: 1 });
  }

  vide() {
    this.ton(220, 0.25, 0.08, { type: 'square', rev: 0.1 });
  }

  ramasser() {
    [880, 1108, 1318, 1760].forEach((f, k) => this.ton(f, 1.2, 0.1, { retard: k * 0.07, rev: 0.8 }));
  }

  deposer() {
    [330, 415, 494, 660].forEach((f, k) => this.ton(f, 2.2, 0.12, { retard: k * 0.12, rev: 1 }));
    this.ton(110, 2.5, 0.15, { rev: 0.8 });
  }

  coeur(force) {
    this.ton(58, 0.18, 0.5 * force, { rev: 0 });
    this.ton(52, 0.2, 0.35 * force, { retard: 0.17, rev: 0 });
  }

  // cri du Veilleur : grincement grave qui descend, avec un grain de gorge
  cri(pan, proche) {
    if (!this.ctx || !this.actif) return;
    const t = this.ctx.currentTime;
    for (const [f, type, g0] of [[190, 'sawtooth', 0.22], [287, 'square', 0.08], [133, 'sawtooth', 0.15]]) {
      const o = this.ctx.createOscillator();
      o.type = type;
      o.frequency.setValueAtTime(f * 1.4, t);
      o.frequency.exponentialRampToValueAtTime(f, t + 0.25);
      o.frequency.exponentialRampToValueAtTime(f * 0.55, t + 1.3);
      const vib = this.ctx.createOscillator();
      vib.frequency.value = 23;
      const pv = this.ctx.createGain();
      pv.gain.value = f * 0.06;
      vib.connect(pv).connect(o.frequency);
      const filtre = this.ctx.createBiquadFilter();
      filtre.type = 'bandpass';
      filtre.frequency.value = 900;
      filtre.Q.value = 1.5;
      const g = this.ctx.createGain();
      g.gain.setValueAtTime(0, t);
      g.gain.linearRampToValueAtTime(g0 * proche, t + 0.06);
      g.gain.setValueAtTime(g0 * proche, t + 0.9);
      g.gain.exponentialRampToValueAtTime(0.0005, t + 1.45);
      o.connect(filtre).connect(g);
      this.brancher(g, pan, 0.7);
      o.start(t);
      vib.start(t);
      o.stop(t + 1.5);
      vib.stop(t + 1.5);
    }
    this.coup(1800, 1.2, 0.12 * proche, { pan, type: 'bandpass', q: 2, rev: 0.6 });
  }

  pasGardien(pan, proche) {
    this.ton(62, 0.22, 0.4 * proche, { fin: 40, pan, rev: 0.3 });
    this.coup(400, 0.1, 0.1 * proche, { pan, rev: 0.2 });
  }

  griffes(pan, proche) {
    this.coup(3500, 0.25, 0.25 * proche, { pan, type: 'highpass', rev: 0.2 });
    this.coup(900, 0.35, 0.25 * proche, { pan, type: 'bandpass', q: 3, rev: 0.3, retard: 0.05 });
  }

  capture() {
    this.coup(120, 1.8, 0.9, { rev: 0.6 });
    this.ton(80, 2.2, 0.5, { fin: 30, type: 'sawtooth', rev: 0.5 });
    this.ton(1900, 1.0, 0.1, { fin: 300, type: 'sawtooth', rev: 0.8 });
  }

  // pierre qui frotte (statues), 0 = silence
  pierre(force) {
    if (!this.ctx) return;
    this.pierreVoix.g.gain.setTargetAtTime(0.5 * force, this.ctx.currentTime, 0.05);
    if (force > 0.05 && Math.random() < 0.3) this.coup(1500 + Math.random() * 2500, 0.04, 0.15 * force, { type: 'bandpass', q: 4, rev: 0.2 });
  }

  portail() {
    if (!this.ctx || this.portailVoix) return;
    const t = this.ctx.currentTime;
    this.portailVoix = [];
    for (const f of [110, 164.8, 220.5, 329.6]) {
      const o = this.ctx.createOscillator();
      o.type = 'triangle';
      o.frequency.value = f;
      const g = this.ctx.createGain();
      g.gain.setValueAtTime(0, t);
      g.gain.linearRampToValueAtTime(0.05, t + 4);
      o.connect(g);
      this.brancher(g, 0, 0.9);
      o.start();
      this.portailVoix.push(o);
    }
    this.ton(55, 4, 0.4, { fin: 110, attaque: 1, rev: 1 });
  }

  victoire() {
    [523, 659, 784, 1046, 1318].forEach((f, k) => this.ton(f, 3, 0.12, { retard: k * 0.18, rev: 1 }));
    for (const o of this.portailVoix || []) o.stop(this.ctx.currentTime + 2);
    this.portailVoix = null;
  }
}
