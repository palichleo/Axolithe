/**
 * Ce que la carte graphique exécute pour dessiner la ville. Un seul programme, huit passes : la même tour, donnée une fois, devient son
 * volume, son reflet, son halo, son toit, son point et son fil. La carte fait elle-même le mouvement : une tour dit d'où elle part, où
 * elle va et à quelle heure.
 */

/** Les passes, dans l'ordre où elles se dessinent. */
export const PASSES = { volume: 0, reflet: 1, sol: 2, toit: 3, point: 4, fil: 5, rayon: 6, poussiere: 7 };
/** Ce qui se dit d'une tour (ou d'un grain), en nombres : sa place, sa hauteur, sa lumière, et si elle est montrée. */
export const BLOC = [4, 4, 4, 1];
/** Les valeurs qui changent à chaque image. */
export const VALEURS = ['cible', 'droite', 'dessus', 'vers', 'vue', 'fenetre', 'temps', 'monde', 'passe', 'rayon'];

const TETE = `#version 300 es
precision highp float;
precision highp int;
uniform vec3 cible, droite, dessus, vers;  // ce que l'on regarde, et les trois axes du regard
uniform vec4 vue;      // la focale, le centre à l'écran (x, y), le recul
uniform vec4 fenetre;  // large, haute, le plus près et le plus loin qui se voient
uniform vec4 temps;    // l'heure, la durée d'une hauteur, celle d'une lumière
uniform vec3 monde;    // la hauteur d'un étage, celle de l'original, la portée de la brume
uniform int passe, rayon;`;

export const SOMMETS = `${TETE}
layout(location = 0) in vec4 sol;    // x, z, largeur, profondeur ; d'un grain : x, y, z, taille
layout(location = 1) in vec4 haut;   // hauteur avant, après, heure du départ ; d'un grain : sa force
layout(location = 2) in vec4 jour;   // lumière avant, après, heure du départ
layout(location = 3) in float choix; // sous la souris, ou choisie
out vec3 q;
out vec2 uv;
out float loin;
flat out vec3 taille, normale;
flat out vec3 etat;
flat out vec2 place;

float va(float x) { return x >= 1. ? 1. : x <= 0. ? 0. : 1. - pow(2., -10. * x); }

vec4 poser(vec3 m, vec2 pixels) {
  vec3 r = m - cible;
  float d = vue.w - dot(r, vers);
  loin = d;
  vec2 e = (vec2(vue.y + vue.x * dot(r, droite) / d, vue.z - vue.x * dot(r, dessus) / d) + pixels) / fenetre.xy;
  return vec4((e.x * 2. - 1.) * d, (1. - e.y * 2.) * d, ((fenetre.w + fenetre.z) * d - 2. * fenetre.w * fenetre.z) / (fenetre.w - fenetre.z), d);
}

void main() {
  int s = gl_VertexID % 6;
  vec2 c = vec2(s == 1 || s == 2 || s == 4 ? 1. : 0., s == 2 || s == 4 || s == 5 ? 1. : 0.);
  uv = c * 2. - 1.;
  normale = vec3(0.);
  q = vec3(0.);
  if (passe == ${PASSES.poussiere}) {
    etat = vec3(haut.x, 0., 0.);
    place = vec2(0.);
    taille = vec3(1.);
    gl_Position = poser(sol.xyz, uv * sol.w);
    return;
  }
  float h = mix(haut.x, haut.y, va((temps.x - haut.z) / temps.y));
  etat = vec3(mix(jour.x, jour.y, va((temps.x - jour.z) / temps.z)), 0., choix);
  taille = vec3(sol.z, h, sol.w);
  vec3 pied = vec3(sol.x + sol.z * .5, 0., sol.y + sol.w * .5), toit = pied + vec3(0., h, 0.);
  place = sol.xy;
  if (passe <= ${PASSES.reflet}) {
    int f = gl_VertexID / 6, axe = f / 2;
    float bout = float(f % 2);
    vec3 p;
    p[axe] = bout;
    p[(axe + 1) % 3] = c.x;
    p[(axe + 2) % 3] = c.y;
    normale[axe] = bout * 2. - 1.;
    q = p * taille;
    vec3 m = vec3(sol.x, 0., sol.y) + q;
    if (passe == ${PASSES.reflet}) { m.y = -m.y; normale.y = -normale.y; }
    gl_Position = poser(m, vec2(0.));
    return;
  }
  float cote = max(sol.z, sol.w);
  vec3 original = pied + vec3(0., monde.y, 0.);
  if (passe == ${PASSES.sol}) { gl_Position = poser(pied + vec3(uv.x, 0., uv.y) * (cote * .5 + 1.15), vec2(0.)); return; }
  if (passe == ${PASSES.toit}) { gl_Position = poser(toit + vers * (cote * .75) + (droite * uv.x + dessus * uv.y) * (cote * .8 + .5), vec2(0.)); return; }
  if (passe == ${PASSES.point}) { gl_Position = poser(original, uv * (1.5 + choix)); return; }
  q.y = c.y;
  if (passe == ${PASSES.fil}) { gl_Position = poser(mix(toit, original, c.y), vec2(uv.x * .6, 0.)); return; }
  gl_Position = gl_InstanceID == rayon ? poser(pied + vec3(0., h + c.y * monde.y * 1.15, 0.) + droite * uv.x * cote * .62, vec2(0.)) : vec4(2., 2., 2., 1.);
}`;

export const COULEURS = `${TETE}
in vec3 q;
in vec2 uv;
in float loin;
flat in vec3 taille, normale;
flat in vec3 etat;  // sa lumière, rien, si elle est montrée
flat in vec2 place;
out vec4 couleur;
const vec3 IVOIRE = vec3(.955, .925, .875);

vec3 irise(float x) { return .5 + .5 * cos(6.283 * (x + vec3(0., .30, .58))); }

void main() {
  float brume = exp(-max(0., loin - vue.w * .55) / monde.z), l = etat.x;
  vec3 teinte = mix(IVOIRE, .60 + .50 * irise(place.x * .045 + place.y * .05 + q.y * .10 + .62), etat.z * .8);
  if (passe == ${PASSES.poussiere}) { couleur = vec4(vec3(.80, .84, .92) * l * max(0., 1. - dot(uv, uv)), 0.); return; }
  float r = length(uv);
  if (passe == ${PASSES.sol}) { couleur = vec4(teinte * l * l * .20 * pow(max(0., 1. - r), 2.2) * brume, 0.); return; }
  if (passe == ${PASSES.toit}) { couleur = vec4(teinte * (l * l * .34 + etat.z * .22) * pow(max(0., 1. - r), 2.6) * brume, 0.); return; }
  if (passe == ${PASSES.point}) { couleur = vec4(IVOIRE * (.34 + .6 * etat.z) * smoothstep(1., .3, r) * brume, 0.); return; }
  if (passe == ${PASSES.fil}) { couleur = vec4(IVOIRE * (.055 + .5 * etat.z) * (1. - abs(uv.x) * .6) * brume, 0.); return; }
  if (passe == ${PASSES.rayon}) { couleur = vec4((.4 + .7 * irise(q.y * .7 + .2)) * .55 * pow(1. - abs(uv.x), 2.2) * (1. - q.y * .92), 0.); return; }

  bool toit = abs(normale.y) > .5, cote = abs(normale.x) > .5;
  vec2 f = toit ? q.xz : cote ? q.zy : q.xy, g = toit ? taille.xz : cote ? taille.zy : taille.xy, e = min(f, g - f);
  float px = max(fwidth(f.x), fwidth(f.y)), arete = 1. - smoothstep(px * .3, px * 1.6, min(e.x, toit ? e.y : g.y - f.y));
  vec3 c;
  if (toit) {
    float dedans = smoothstep(.05 * g.x, .05 * g.x + px * 1.5, min(e.x, e.y));
    c = teinte * (.055 + 1.02 * l * mix(.45, 1., dedans)) + teinte * arete * (.10 + .25 * l);
  } else {
    // Un trait par étage, tant que l'œil peut les séparer.
    float y = q.y / max(taille.y, 1e-3), n = q.y / monde.x, dn = fwidth(n), face = abs(normale.z) > .5 ? 1. : .62,
      etage = (1. - smoothstep(0., 1.3 * dn, abs(fract(n + .5) - .5))) * (1. - smoothstep(.22, .55, dn)) * step(.5, n);
    vec3 ciel = irise(dot(normale, vers) * .35 + place.x * .012 + y * .12 + .55) * .030;
    c = (vec3(.020, .020, .023) + ciel + teinte * l * (.035 + .46 * pow(y, 2.6))) * face;
    c += teinte * etage * (.035 + .20 * l * (.35 + y)) * face + teinte * arete * (.10 + .42 * l);
  }
  couleur = passe == ${PASSES.reflet} ? vec4(c * .30 * exp(-q.y * 1.15) * brume, 0.) : vec4(c * brume, 1.);
}`;
