/**
 * Une seule toile WebGL, cachée ; chaque vue (la grande image, les vignettes, la boule) y est dessinée puis recopiée.
 */
import { BULLE, BUSTE, PLEIN } from './nuanceurs.mjs';

// Le sol sous le mannequin, dans l'unité du sujet.
export const SOL = -0.62;

/** Le décor. `perdu()` : la carte graphique l'a repris. Rend null quand ce navigateur ne sait pas dessiner en 3D, ou trop lentement. */
export function creerDecor({ perdu = () => {} } = {}) {
  const toile = Object.assign(document.createElement('canvas'), { width: 8, height: 8 });
  let gl = null,
    ferme = false;
  try {
    // (Dessinée par le processeur, faute de carte graphique, chaque image prendrait des secondes : refusée, la photo seule la remplace.)
    gl = toile.getContext('webgl2', {
      alpha: true,
      premultipliedAlpha: true,
      antialias: true,
      preserveDrawingBuffer: true,
      powerPreference: 'low-power',
      failIfMajorPerformanceCaveat: true,
    });
  } catch {}
  if (!gl) return null;
  const partie = (genre, source) => {
    const s = gl.createShader(genre);
    gl.shaderSource(s, '#version 300 es\nprecision highp float;\n' + source);
    gl.compileShader(s);
    return s;
  };
  const programme = fragment => {
    const p = gl.createProgram();
    gl.attachShader(p, partie(gl.VERTEX_SHADER, PLEIN));
    gl.attachShader(p, partie(gl.FRAGMENT_SHADER, fragment));
    gl.bindAttribLocation(p, 0, 'p');
    gl.linkProgram(p);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error('Caméra : ' + gl.getProgramInfoLog(p));
    const u = {};
    for (let i = 0; i < gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS); i++) {
      const { name } = gl.getActiveUniform(p, i);
      u[name] = gl.getUniformLocation(p, name);
    }
    return { p, u };
  };
  const buste = programme(BUSTE),
    peau = programme(BULLE),
    ecran = gl.createVertexArray();
  gl.bindVertexArray(ecran);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 0, 3, -1, 0, -1, 3, 0]), gl.STATIC_DRAW);
  gl.enableVertexAttribArray(0);
  gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 0, 0);
  toile.addEventListener('webglcontextlost', evenement => {
    evenement.preventDefault();
    if (!ferme) perdu();
  });

  function preparer({ p, u }, l, h) {
    if (toile.width < l || toile.height < h) {
      toile.width = Math.max(toile.width, l);
      toile.height = Math.max(toile.height, h);
    }
    gl.viewport(0, 0, l, h);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    gl.useProgram(p);
    return u;
  }
  return {
    /**
     * Le mannequin vu par `vue` ({ o, d, r, u }) avec l'optique `K` (x, y), en `l` × `h`. `fond` : avec le sien. `venue` : la
     * part de lui qui est là, de 0 à 1, par carrés de `cote` points. `monde` : 1 avec un décor autour de lui, qui a filé de `defile` ;
     * `pas` : de combien il monte en marchant.
     */
    mannequin(vue, K, l, h, { fond = true, venue = 1, cote = 8, monde = 0, defile = 0, pas = 0 } = {}) {
      const u = preparer(buste, l, h);
      for (const n of ['o', 'r', 'u', 'd']) gl.uniform3fv(u[n], vue[n]);
      gl.uniform3f(u.K, K[0], K[1], 0);
      gl.uniform2f(u.R, l, h);
      gl.uniform1f(u.mon, fond ? 1 : 0);
      gl.uniform1f(u.sol, SOL);
      gl.uniform1f(u.venue, venue);
      gl.uniform1f(u.cote, cote);
      gl.uniform1f(u.monde, monde);
      gl.uniform1f(u.defile, defile);
      gl.uniform1f(u.pas, pas);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    },
    /** La peau d'une boule de centre (x, y) et de ce rayon. */
    bulle(l, h, x, y, rayon, phase, vive) {
      const u = preparer(peau, l, h);
      gl.uniform2f(u.C, x, h - y);
      gl.uniform1f(u.A, rayon);
      gl.uniform1f(u.phase, phase);
      gl.uniform1f(u.vive, vive);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    },
    /** Recopie la dernière vue dessinée. */
    verser: (c, l, h) => c.drawImage(toile, 0, toile.height - h, l, h, 0, 0, l, h),
    fermer() {
      ferme = true;
      gl.getExtension('WEBGL_lose_context')?.loseContext();
    },
  };
}
