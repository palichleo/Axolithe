/**
 * La toile et sa carte graphique : rien d'autre ici ne parle WebGL. Les tours sont un seul cube répété, posé une fois dans la mémoire de la
 * carte ; une image coûte huit appels.
 *
 *   const dessin = ouvrirLeDessin(toile);   // null quand ce navigateur ne sait pas (WebGL2)
 *   dessin.suivre({ perdu, rendu });
 *   dessin.poserLesTours(nombres, combien); dessin.poserLesGrains(nombres, combien); dessin.image({ … }); dessin.fermer();
 */
import { BLOC, COULEURS, PASSES, SOMMETS, VALEURS } from './nuanceurs.mjs';

const LONG = BLOC.reduce((somme, combien) => somme + combien, 0),
  /** Un cube : six faces de deux triangles. Le reste est un carré, tourné vers l'œil. */
  CUBE = 36,
  CARRE = 6;

function programme(gl) {
  const morceau = (genre, source) => {
    const objet = gl.createShader(genre);
    gl.shaderSource(objet, source);
    gl.compileShader(objet);
    return objet;
  };
  const p = gl.createProgram();
  gl.attachShader(p, morceau(gl.VERTEX_SHADER, SOMMETS));
  gl.attachShader(p, morceau(gl.FRAGMENT_SHADER, COULEURS));
  gl.linkProgram(p);
  if (!gl.getProgramParameter(p, gl.LINK_STATUS) && !gl.isContextLost()) throw new Error('Lab, la scène : ' + gl.getProgramInfoLog(p));
  gl.useProgram(p);
  return Object.fromEntries(VALEURS.map(nom => [nom, gl.getUniformLocation(p, nom)]));
}
/** Une suite de tours, ou de grains : une ligne de `BLOC` nombres chacun, lue une fois par exemplaire. */
function rayonnage(gl) {
  const objet = gl.createVertexArray(),
    memoire = gl.createBuffer();
  gl.bindVertexArray(objet);
  gl.bindBuffer(gl.ARRAY_BUFFER, memoire);
  let debut = 0;
  BLOC.forEach((combien, i) => {
    gl.enableVertexAttribArray(i);
    gl.vertexAttribPointer(i, combien, gl.FLOAT, false, LONG * 4, debut * 4);
    gl.vertexAttribDivisor(i, 1);
    debut += combien;
  });
  let place = 0,
    combien = 0;
  return {
    get combien() {
      return combien;
    },
    ouvrir: () => gl.bindVertexArray(objet),
    remplir(nombres) {
      combien = nombres.length / LONG;
      gl.bindBuffer(gl.ARRAY_BUFFER, memoire);
      if (place === nombres.length) return void gl.bufferSubData(gl.ARRAY_BUFFER, 0, nombres);
      place = nombres.length;
      gl.bufferData(gl.ARRAY_BUFFER, nombres, gl.DYNAMIC_DRAW);
    },
  };
}

export function ouvrirLeDessin(toile) {
  let gl = null;
  try {
    // Sans carte utilisable, le navigateur calculerait tout au processeur : autant montrer les bits à plat.
    gl = toile.getContext('webgl2', { antialias: true, alpha: true, premultipliedAlpha: true, powerPreference: 'low-power', failIfMajorPerformanceCaveat: true });
  } catch {
    // Refusé : comme s'il n'existait pas.
  }
  if (!gl || gl.isContextLost()) return null;
  let valeurs, ville, poussiere;
  function preparer() {
    valeurs = programme(gl);
    [ville, poussiere] = [rayonnage(gl), rayonnage(gl)];
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    gl.enable(gl.DEPTH_TEST);
    gl.clearColor(0, 0, 0, 0);
  }
  preparer();
  let ferme = false,
    suite = {};
  toile.addEventListener('webglcontextlost', evenement => {
    evenement.preventDefault();
    if (!ferme) suite.perdu?.();
  });
  toile.addEventListener('webglcontextrestored', () => {
    if (ferme) return;
    preparer();
    suite.rendu?.();
  });
  const passer = (passe, sommets, combien) => {
    gl.uniform1i(valeurs.passe, passe);
    gl.drawArraysInstanced(gl.TRIANGLES, 0, sommets, combien);
  };
  return {
    /** `perdu()` : la carte a repris sa mémoire (un pilote redémarre). `rendu()` : elle est revenue, tout est à reposer. */
    suivre: neuve => (suite = neuve),
    /** Faux quand la carte a repris le dessin : rien ne sert de dessiner. */
    get pret() {
      return !gl.isContextLost();
    },
    poserLesTours: nombres => ville.remplir(nombres),
    poserLesGrains: nombres => poussiere.remplir(nombres),
    /**
     * Une image. `large`, `haut` : la toile, en pixels de la page ; `finesse` : ceux de l'écran pour un de la page. `oeil`, `axes`,
     * `focale` : la caméra. `temps` : l'heure, puis les deux durées. `monde` : un étage, l'original, la brume. `rayon` : la tour essayée.
     */
    image({ large, haut, finesse, oeil, axes, focale, bornes, temps, monde, rayon }) {
      const [l, h] = [Math.round(large * finesse), Math.round(haut * finesse)],
        n = ville.combien;
      if (toile.width !== l || toile.height !== h) Object.assign(toile, { width: l, height: h });
      gl.viewport(0, 0, l, h);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      gl.uniform3f(valeurs.cible, oeil.x, oeil.y, oeil.z);
      for (const axe of ['droite', 'dessus', 'vers']) gl.uniform3fv(valeurs[axe], axes[axe]);
      gl.uniform4f(valeurs.vue, focale, oeil.cx, oeil.cy, oeil.dist);
      gl.uniform4f(valeurs.fenetre, large, haut, ...bornes);
      gl.uniform4f(valeurs.temps, ...temps, 0);
      gl.uniform3f(valeurs.monde, ...monde);
      gl.uniform1i(valeurs.rayon, rayon);
      ville.ouvrir();
      gl.depthMask(true);
      passer(PASSES.volume, CUBE, n);
      // Le reste n'est que lumière : il s'ajoute, sans rien cacher.
      gl.depthMask(false);
      passer(PASSES.reflet, CUBE, n);
      for (const passe of [PASSES.sol, PASSES.toit, PASSES.point, PASSES.fil]) passer(passe, CARRE, n);
      if (rayon >= 0) passer(PASSES.rayon, CARRE, n);
      poussiere.ouvrir();
      passer(PASSES.poussiere, CARRE, poussiere.combien);
      gl.depthMask(true);
    },
    /** Rend tout à la carte, tout de suite. */
    fermer() {
      ferme = true;
      gl.getExtension('WEBGL_lose_context')?.loseContext();
    },
  };
}
