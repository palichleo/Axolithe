/** Les images fixes du logo : celles du dépôt sont celles que l'outil fait, d'une seule forme (public/vivant/forme.js). */
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { fabriquer } from '../rust/outils/icones.mjs';
import { imagesDe, lire } from '../rust/outils/icones/fichiers.mjs';

const RACINE = new URL('../', import.meta.url),
  { TONS, forme, tracer } = globalThis.AXO;

test('chaque icône et chaque watermark du dépôt sort de l’outil : la forme changée, `node rust/outils/icones.mjs` les refait', () => {
  // (Les points, pas les octets : la compression change d'une version de Node à l'autre.)
  const points = (nom, octets) => (nom.endsWith('.ico') ? imagesDe(octets) : [octets]).map(lire);
  for (const [nom, octets] of Object.entries(fabriquer())) {
    const la = readFileSync(new URL(nom, RACINE));
    if (nom.endsWith('.svg')) assert.equal(la.toString().replaceAll('\r\n', '\n'), octets, nom);
    else assert.ok(points(nom, la).every((image, i) => image.equals(points(nom, octets)[i])), nom);
  }
});

test('la fenêtre de panne et l’annonce de l’installeur montrent la même forme', () => {
  const { tete, branchies } = forme(24);
  for (const page of ['panne', 'notice']) {
    const dit = readFileSync(new URL(`rust/crates/axolithe-app/dist/${page}.html`, RACINE), 'utf8');
    assert.ok(dit.includes(`fill="${TONS.tete}" d="${tracer(tete)}"`) && dit.includes(`fill="${TONS.branchie}" d="${branchies.map(tracer).join('')}"`), page);
  }
});
