// Rendu « depth map » : la DA du jeu.
// Passe 1 : chaque pixel reçoit sa distance à la caméra (en mètres).
// Passe 2 : la distance devient une valeur de gris (proche = clair, loin = noir),
// avec un relief qui creuse les fissures et détache les contours, puis un tramage anti-bandes.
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
varying vec3 vView;
varying vec3 vNormalV;
void main() {
  vec3 n = normalize(vNormalV);
  if (!gl_FrontFacing) n = -n;
  gl_FragColor = vec4(length(vView), n.xy, 1.0);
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
varying vec2 vUv;

float distA(vec2 uv) {
  vec4 s = texture2D(tDist, uv);
  return s.a > 0.5 ? s.r : uFar * 4.0;
}
// distance -> gris : « profondeur inverse » douce, comme les depth maps d'IA
float gris(float d) {
  float c = uCourbe;
  float g = (1.0 / (d + c) - 1.0 / (uFar + c)) / (1.0 / (uNear + c) - 1.0 / (uFar + c));
  return clamp(g, 0.0, 1.0);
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

void main() {
  vec4 s = texture2D(tDist, vUv);
  bool fond = s.a < 0.5;
  float d = fond ? uFar * 4.0 : s.r;
  float g = fond ? 0.0 : gris(d);

  // Relief : compare la distance à la moyenne autour (unsharp masking du depth buffer),
  // à deux échelles : fine (détails de surface) et moyenne (formes), écarts bornés pour éviter les halos.
  float relief = 0.0;
  if (!fond && uRelief > 0.0) {
    float rot = hash(floor(gl_FragCoord.xy / 1.0)) * 6.2832;
    float pix = uTaille.y / d;
    float borne = 0.25 + 0.03 * d;
    float fin = 0.0, large = 0.0;
    for (int i = 0; i < 8; i++) {
      float a = float(i) * 2.39996 + rot;
      float k = sqrt((float(i) + 0.5) / 8.0);
      vec2 o = vec2(cos(a), sin(a)) * k / uTaille;
      fin += clamp(distA(vUv + o * clamp(0.05 * pix, 1.5, 12.0)), d - borne * 0.3, d + borne * 0.3);
      large += clamp(distA(vUv + o * clamp(uRayon * pix, 3.0, 40.0)), d - borne, d + borne);
    }
    fin = (fin / 8.0 - d) / (0.006 + d * 0.003);
    large = (large / 8.0 - d) / borne;
    relief = clamp(0.6 * fin + 0.9 * large, -1.0, 1.0);
  }

  vec3 c;
  if (uMode == 3) {
    // caméra thermique : proche = rouge, loin = bleu nuit qui se fond dans le ciel
    vec3 nuit = vec3(0.015, 0.0, 0.035);
    if (fond) c = nuit;
    else {
      c = turbo(0.03 + 0.92 * pow(g, 0.65) + 0.04 * relief);
      c *= clamp(1.0 + 0.25 * relief, 0.7, 1.25);
      c = mix(nuit, c, smoothstep(0.0, 0.07, g));
    }
    c *= 0.96 + 0.04 * step(1.0, mod(gl_FragCoord.y, 3.0)); // lignes de capteur
  } else if (uMode == 4) {
    float b = fond ? 1.0 : 1.0 - g;
    b = clamp(b - 0.22 * relief * (1.0 - b * 0.5), 0.0, 1.0);
    c = vec3(b);
  } else {
    float v = g;
    if (uMode >= 1) v = clamp(v + uRelief * 0.3 * relief * (0.25 + v), 0.0, 1.0);
    if (uMode == 2 && !fond) {
      float t = d / 0.5;
      float l = abs(fract(t + 0.5) - 0.5) / max(fwidth(t), 1e-4);
      v = mix(v, min(1.0, v * 1.6 + 0.08), (1.0 - smoothstep(0.0, 1.2, l)) * 0.7);
    }
    c = vec3(v);
  }
  // grain de film + tramage (évite les bandes dans les dégradés)
  float n = hash(gl_FragCoord.xy + fract(uTemps) * 91.7) - 0.5;
  c += n * (uGrain + 1.5 / 255.0);
  // vignette douce
  vec2 q = vUv - 0.5;
  c *= 1.0 - dot(q, q) * 0.35;
  gl_FragColor = vec4(c, 1.0);
}`;

export class DepthMapRenderer {
  constructor(renderer, options = {}) {
    this.renderer = renderer;
    this.materiau = new THREE.ShaderMaterial({ vertexShader: vertexDistance, fragmentShader: fragmentDistance, side: THREE.DoubleSide });
    const type = renderer.extensions.has('EXT_color_buffer_float') ? THREE.FloatType : THREE.HalfFloatType;
    this.cible = new THREE.WebGLRenderTarget(1, 1, { type, minFilter: THREE.NearestFilter, magFilter: THREE.NearestFilter });
    this.cible.samples = 0;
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
        uGrain: { value: options.grain ?? 0.025 },
        uMode: { value: MODES.indexOf(options.mode ?? 'relief') },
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
    this.ecran.uniforms.uTemps.value = temps;
    r.render(this.sceneEcran, this.cameraEcran);
  }
}
