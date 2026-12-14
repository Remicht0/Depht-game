// Rendu « depth map » : la DA du jeu.
// Passe 1 : chaque pixel reçoit sa distance à la caméra (en mètres).
// Passe 2 : la distance devient une valeur de gris (proche = clair, loin = noir),
// avec un relief qui creuse les fissures et détache les contours, puis un tramage anti-bandes.
// Jeu : rayon de vision (au-delà, la nuit), objets chauds (userData.chaleur, de 0 à 1) visibles
// de loin, ondes de sonar qui révèlent le décor, voile de danger, flash et fondu au noir.
import * as THREE from 'three';

export const MODES = ['pur', 'relief', 'lignes', 'thermique', 'brume'];

const vertexDistance = /* glsl */ `
#include <common>
#include <skinning_pars_vertex>
#include <morphtarget_pars_vertex>
varying vec3 vView;
varying vec3 vNormalV;
void main() {
  #include <beginnormal_vertex>
  #include <morphnormal_vertex>
  #include <skinbase_vertex>
  #include <skinnormal_vertex>
  #include <defaultnormal_vertex>
  #include <begin_vertex>
  #include <morphtarget_vertex>
  #include <skinning_vertex>
  #include <project_vertex>
  vView = mvPosition.xyz;
  vNormalV = normalize(transformedNormal);
}`;

const fragmentDistance = /* glsl */ `
uniform float uChaleur;
varying vec3 vView;
varying vec3 vNormalV;
void main() {
  vec3 n = normalize(vNormalV);
  if (!gl_FrontFacing) n = -n;
  // R : distance, G : chaleur de l'objet, B : face tournée vers la caméra (1) ou rasante (0)
  float face = abs(dot(n, normalize(-vView)));
  gl_FragColor = vec4(length(vView), uChaleur, face, 1.0);
}`;

const vertexEcran = /* glsl */ `
varying vec2 vUv;
void main() { vUv = uv; gl_Position = vec4(position.xy, 0.0, 1.0); }`;

const fragmentEcran = /* glsl */ `
precision highp float;
uniform sampler2D tDist;
uniform vec2 uTaille;
uniform float uNear, uFar, uCourbe, uRelief, uRayon, uTemps, uGrain;
uniform int uMode;
uniform vec2 uVision;          // la vue s'éteint entre ces deux distances
uniform float uPorteeChaleur;  // distance max à laquelle on voit un objet chaud
uniform mat4 uInvProj, uCamMonde;
uniform vec4 uPulses[4];       // origine (monde) + âge en secondes (< 0 : inactive)
uniform float uPulseVitesse, uPulseDuree, uPulsePortee;
uniform float uDanger, uFlash, uNoir;
varying vec2 vUv;

// Avec l'anticrénelage, un pixel de bord mélange objet et ciel : a = part couverte, r = distance × a.
float distA(vec2 uv) {
  vec4 s = texture2D(tDist, uv);
  return s.a > 0.02 ? s.r / s.a : uFar * 4.0;
}
// distance -> gris : « profondeur inverse » douce, comme les depth maps d'IA
float gris(float d) {
  float c = uCourbe;
  float g = (1.0 / (d + c) - 1.0 / (uFar + c)) / (1.0 / (uNear + c) - 1.0 / (uFar + c));
  return clamp(g, 0.0, 1.0);
}
float grisLoin(float d) {
  float c = uCourbe, f = uPulsePortee + 8.0;
  return clamp((1.0 / (d + c) - 1.0 / (f + c)) / (1.0 / (uNear + c) - 1.0 / (f + c)), 0.0, 1.0);
}
// chaleur : rouge sombre -> orange -> blanc
vec3 chaud(float t) {
  vec3 a = mix(vec3(0.55, 0.02, 0.08), vec3(1.0, 0.32, 0.08), smoothstep(0.0, 0.45, t));
  return mix(a, vec3(1.0, 0.97, 0.86), smoothstep(0.45, 1.0, t));
}
float hash(vec2 p) { return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }
vec3 turbo(float x) {
  const vec4 kR = vec4(0.13572138, 4.61539260, -42.66032258, 132.13108234);
  const vec4 kG = vec4(0.09140261, 2.19418839, 4.84296658, -14.18503333);
  const vec4 kB = vec4(0.10667330, 12.64194608, -60.58204836, 110.36276771);
  const vec2 kR2 = vec2(-152.94239396, 59.28637943);
  const vec2 kG2 = vec2(4.27729857, 2.82956604);
  const vec2 kB2 = vec2(-89.90310912, 27.34824973);
  x = clamp(x, 0.0, 1.0);
  vec4 v4 = vec4(1.0, x, x * x, x * x * x);
  vec2 v2 = v4.zw * v4.z;
  return vec3(dot(v4, kR) + dot(v2, kR2), dot(v4, kG) + dot(v2, kG2), dot(v4, kB) + dot(v2, kB2));
}

vec3 couleur(float d, float g, float relief) {
  if (uMode == 3) {
    // caméra thermique : proche = rouge, loin = bleu nuit qui se fond dans le ciel
    vec3 c = turbo(0.03 + 0.92 * pow(g, 0.65));
    return mix(vec3(0.015, 0.0, 0.035), c, smoothstep(0.0, 0.07, g));
  }
  if (uMode == 4) return vec3(clamp(1.0 - g - 0.2 * relief * (0.5 + g * 0.5), 0.0, 1.0));
  float v = g;
  if (uMode >= 1) v = clamp(v + uRelief * 0.3 * relief * (0.25 + v), 0.0, 1.0);
  if (uMode == 2) {
    float t = d / 0.5;
    float l = abs(fract(t + 0.5) - 0.5) / max(fwidth(t), 1e-4);
    v = mix(v, min(1.0, v * 1.6 + 0.08), (1.0 - smoothstep(0.0, 1.2, l)) * 0.7);
  }
  return vec3(v);
}

void main() {
  vec4 s = texture2D(tDist, vUv);
  float couverture = clamp(s.a, 0.0, 1.0);
  vec3 nuit = uMode == 4 ? vec3(1.0) : (uMode == 3 ? vec3(0.015, 0.0, 0.035) : vec3(0.0));
  vec3 c = nuit;
  if (couverture > 0.02) {
    float d = s.r / couverture;
    float chaleur = s.g / couverture;
    float face = s.b / couverture;
    float g = gris(d);
    // Relief : compare la distance à la moyenne autour (unsharp masking du depth buffer),
    // à deux échelles, écarts bornés contre les halos. Motif d'échantillons fixe : pas de bruit.
    float relief = 0.0;
    // « pur » et « thermique » : dégradé de distance seul, parfaitement lisse (pas de relief)
    if (uRelief > 0.0 && uMode != 0 && uMode != 3) {
      float pix = uTaille.y / d;
      float borne = 0.25 + 0.03 * d;
      float fin = 0.0, large = 0.0;
      for (int i = 0; i < 12; i++) {
        float a = float(i) * 2.39996;
        float k = sqrt((float(i) + 0.5) / 12.0);
        vec2 o = vec2(cos(a), sin(a)) * k / uTaille;
        fin += clamp(distA(vUv + o * clamp(0.06 * pix, 2.0, 14.0)), d - borne * 0.3, d + borne * 0.3);
        large += clamp(distA(vUv + o * clamp(uRayon * pix, 3.0, 40.0)), d - borne, d + borne);
      }
      fin = (fin / 12.0 - d) / (0.008 + d * 0.004);
      large = (large / 12.0 - d) / borne;
      relief = clamp(0.35 * fin + 0.9 * large, -1.0, 1.0);
    }
    float vue = 1.0 - smoothstep(uVision.x, uVision.y, d);
    vec3 col = mix(nuit, couleur(d, g, relief), vue);

    // sonar : position du pixel dans le monde, puis distance à chaque origine d'onde
    vec4 v = uInvProj * vec4(vUv * 2.0 - 1.0, 1.0, 1.0);
    vec3 P = (uCamMonde * vec4(normalize(v.xyz / v.w) * d, 1.0)).xyz;
    float revele = 0.0, front = 0.0, iso = 0.0;
    for (int i = 0; i < 4; i++) {
      vec4 p = uPulses[i];
      if (p.w < 0.0 || p.w > uPulseDuree) continue;
      float R = p.w * uPulseVitesse;
      float r = distance(P, p.xyz);
      float bord = 1.0 - smoothstep(uPulsePortee * 0.75, uPulsePortee, r);
      float age = p.w / uPulseDuree;
      float dedans = (1.0 - smoothstep(R - 1.2, R, r)) * bord * (1.0 - smoothstep(0.35, 1.0, age));
      revele = max(revele, dedans);
      front = max(front, exp(-pow((r - R) / 0.45, 2.0)) * bord * (1.0 - age));
      float t = r / 1.6;
      float ligne = 1.0 - smoothstep(0.0, 1.3, abs(fract(t + 0.5) - 0.5) / max(fwidth(t), 1e-4));
      iso = max(iso, ligne * dedans);
    }
    if (revele > 0.0) {
      vec3 loin = couleur(d, grisLoin(d), relief);
      col = mix(col, max(col, loin), revele);
      col += vec3(0.35, 0.75, 1.0) * iso * 0.22 * (1.0 - vue);
    }
    // objets chauds : blancs au cœur, rouges sur les bords rasants, visibles de loin
    float vuChaud = chaleur * (1.0 - smoothstep(uPorteeChaleur * 0.7, uPorteeChaleur, d));
    col = mix(col, chaud(chaleur * (0.45 + 0.55 * face)), clamp(vuChaud * 1.4, 0.0, 1.0));
    col += vec3(0.55, 0.9, 1.0) * front;
    c = mix(nuit, col, couverture);
  }
  // grain optionnel (0 par défaut) + tramage fixe invisible contre les bandes de dégradé
  float n = hash(gl_FragCoord.xy) - 0.5;
  c += n * (uGrain + 1.0 / 255.0);
  // vignette douce, voile rouge de danger qui bat, flash et fondu au noir
  vec2 q = vUv - 0.5;
  float r2 = dot(q, q);
  c *= 1.0 - r2 * 0.35;
  float bat = 0.75 + 0.25 * sin(uTemps * 9.0);
  c = mix(c, vec3(0.75, 0.0, 0.06), uDanger * smoothstep(0.05, 0.42, r2) * bat);
  c = mix(c, vec3(1.0), uFlash);
  c *= 1.0 - uNoir;
  gl_FragColor = vec4(c, 1.0);
}`;

export class DepthMapRenderer {
  constructor(renderer, options = {}) {
    this.renderer = renderer;
    this.materiau = new THREE.ShaderMaterial({
      vertexShader: vertexDistance, fragmentShader: fragmentDistance, side: THREE.DoubleSide,
      uniforms: { uChaleur: { value: 0 } },
    });
    // chaleur propre à chaque objet (userData.chaleur), envoyée juste avant son rendu
    this.materiau.onBeforeRender = (r, s, c, g, objet) => {
      this.materiau.uniforms.uChaleur.value = objet.userData.chaleur || 0;
      this.materiau.uniformsNeedUpdate = true;
    };
    // Distances en flottants 32 bits si possible, avec anticrénelage MSAA si la carte le permet.
    const gl = renderer.getContext();
    const f32 = renderer.extensions.has('EXT_color_buffer_float');
    const type = f32 ? THREE.FloatType : THREE.HalfFloatType;
    let msaa = 0;
    try {
      const fmt = f32 ? gl.RGBA32F : gl.RGBA16F;
      const choix = gl.getInternalformatParameter(gl.RENDERBUFFER, fmt, gl.SAMPLES) || [];
      msaa = Math.min(options.msaa ?? 4, Math.max(0, ...choix));
    } catch (e) { msaa = 0; }
    const filtre = renderer.extensions.has(f32 ? 'OES_texture_float_linear' : 'OES_texture_half_float_linear') ? THREE.LinearFilter : THREE.NearestFilter;
    this.cible = new THREE.WebGLRenderTarget(1, 1, { type, minFilter: filtre, magFilter: filtre, samples: msaa });
    this.msaa = msaa;
    this.ecran = new THREE.ShaderMaterial({
      vertexShader: vertexEcran,
      fragmentShader: fragmentEcran,
      depthTest: false,
      depthWrite: false,
      uniforms: {
        tDist: { value: this.cible.texture },
        uTaille: { value: new THREE.Vector2(1, 1) },
        uNear: { value: options.near ?? 0.4 },
        uFar: { value: options.far ?? 30 },
        uCourbe: { value: options.courbe ?? 3.0 },
        uRelief: { value: options.relief ?? 1.0 },
        uRayon: { value: options.rayon ?? 0.25 },
        uTemps: { value: 0 },
        uGrain: { value: options.grain ?? 0.0 },
        uMode: { value: MODES.indexOf(options.mode ?? 'relief') },
        uVision: { value: new THREE.Vector2(options.vision ?? 1e4, (options.vision ?? 1e4) + 1) },
        uPorteeChaleur: { value: options.porteeChaleur ?? 30 },
        uInvProj: { value: new THREE.Matrix4() },
        uCamMonde: { value: new THREE.Matrix4() },
        uPulses: { value: [0, 1, 2, 3].map(() => new THREE.Vector4(0, 0, 0, -1)) },
        uPulseVitesse: { value: 20 },
        uPulseDuree: { value: 4.5 },
        uPulsePortee: { value: 42 },
        uDanger: { value: 0 },
        uFlash: { value: 0 },
        uNoir: { value: 0 },
      },
    });
    this.quad = new THREE.Mesh(new THREE.PlaneGeometry(2, 2), this.ecran);
    this.quad.frustumCulled = false;
    this.sceneEcran = new THREE.Scene();
    this.sceneEcran.add(this.quad);
    this.cameraEcran = new THREE.OrthographicCamera(-1, 1, 1, -1, 0, 1);
  }

  set mode(nom) { this.ecran.uniforms.uMode.value = Math.max(0, MODES.indexOf(nom)); }
  get mode() { return MODES[this.ecran.uniforms.uMode.value]; }
  get reglages() { return this.ecran.uniforms; }

  setSize(w, h) {
    const pr = this.renderer.getPixelRatio();
    this.cible.setSize(Math.round(w * pr), Math.round(h * pr));
    this.ecran.uniforms.uTaille.value.set(Math.round(w * pr), Math.round(h * pr));
  }

  render(scene, camera, temps = 0) {
    const r = this.renderer;
    const fond = scene.background, surcharge = scene.overrideMaterial;
    scene.background = null;
    scene.overrideMaterial = this.materiau;
    r.setRenderTarget(this.cible);
    r.setClearColor(0x000000, 0);
    r.clear();
    r.render(scene, camera);
    scene.background = fond;
    scene.overrideMaterial = surcharge;
    r.setRenderTarget(null);
    const u = this.ecran.uniforms;
    u.uTemps.value = temps;
    u.uInvProj.value.copy(camera.projectionMatrixInverse);
    u.uCamMonde.value.copy(camera.matrixWorld);
    r.render(this.sceneEcran, this.cameraEcran);
  }
}
