/** Les images fixes du logo : celles du dépôt sont celles que l'outil fait, d'une seule forme (public/vivant/forme.js). */
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { fabriquer } from '../rust/outils/icones.mjs';
import { imagesDe, lire } from '../rust/outils/icones/fichiers.mjs';

const RACINE = new URL('../', import.meta.url),
  { TONS, forme, tracer } = globalThis.AXO;

/** Les mêmes points, à un cran près ; la couleur d’un point invisible ne compte pas : d’un processeur à l’autre, le dernier chiffre change. */
function pareilles(a, b) {
  if (a.length !== b.length || !a.subarray(0, 13).equals(b.subarray(0, 13))) return false;
  const n = a[9] === 2 ? 3 : 4,
    ligne = 1 + n * a.readUInt32BE(0);
  for (let debut = 13; debut < a.length; debut += ligne)
    for (let ici = debut + 1; ici < debut + ligne; ici += n) {
      if (n === 4 && a[ici + 3] === 0 && b[ici + 3] === 0) continue;
      for (let z = ici; z < ici + n; z++) if (Math.abs(a[z] - b[z]) > 1) return false;
    }
  return true;
}

test('chaque icône et chaque watermark du dépôt sort de l’outil : la forme changée, `node rust/outils/icones.mjs` les refait', () => {
  // (Les points, pas les octets : la compression change d'une version de Node à l'autre.)
  const points = (nom, octets) => (nom.endsWith('.ico') ? imagesDe(octets) : [octets]).map(lire);
  for (const [nom, octets] of Object.entries(fabriquer())) {
    const la = readFileSync(new URL(nom, RACINE));
    if (nom.endsWith('.svg')) assert.equal(la.toString().replaceAll('\r\n', '\n'), octets, nom);
    else {
      const [ici, faites] = [points(nom, la), points(nom, octets)];
      assert.ok(ici.length === faites.length && ici.every((image, i) => pareilles(image, faites[i])), nom);
    }
  }
});

test('la fenêtre de panne et l’annonce de l’installeur montrent la même forme', () => {
  const { tete, branchies } = forme(24);
  for (const page of ['panne', 'notice']) {
    const dit = readFileSync(new URL(`rust/crates/axolithe-app/dist/${page}.html`, RACINE), 'utf8');
    assert.ok(dit.includes(`fill="${TONS.tete}" d="${tracer(tete)}"`) && dit.includes(`fill="${TONS.branchie}" d="${branchies.map(tracer).join('')}"`), page);
  }
});
