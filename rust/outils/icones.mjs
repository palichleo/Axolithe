#!/usr/bin/env node
/**
 * Les images fixes du logo, toutes faites de la même forme (public/vivant/forme.js), jamais à la main :
 *
 *   node rust/outils/icones.mjs
 *
 * - l'icône du programme (fenêtre, barre des tâches, menu, installeur), celle du raccourci du bureau, celles de l'onglet d'un navigateur
 *   et du menu de Linux : public/vivant/icone.mjs ;
 * - près de l'horloge : le logo seul, clair sur une barre sombre, sombre sur une barre claire ;
 * - le watermark des films exportés, avec son ombre, et son image dans les Paramètres.
 *
 * tests/icones-du-programme.mjs vérifie que celles du dépôt sont bien celles-là.
 */
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { enSvg, icone, logo } from '../../public/vivant/icone.mjs';
import { ico, png } from './icones/fichiers.mjs';
import { NOM } from './icones/nom.mjs';
import { couverture, ombre, peindre } from './icones/trame.mjs';

const RACINE = fileURLToPath(new URL('../..', import.meta.url)),
  { TONS } = globalThis.AXO,
  // Windows prend la plus proche au-dessus : ses signes à 100, 125, 150, 200 et 250 %, puis les grandes icônes.
  TAILLES = [16, 20, 24, 30, 32, 36, 40, 48, 64, 96, 128, 256],
  HORLOGE = [16, 20, 24, 32, 40, 48],
  BARRES = { sombre: {}, claire: { tete: '#0b0b0b', branchies: '#55524e' } },
  dessiner = (px, options) => png(peindre(icone(px, options), px), px, px, { opaque: options?.plein }),
  jeu = (tailles, options) => ico(tailles.map(px => [px, dessiner(px, options)]));

// ---- le watermark : le logo, seul ou devant son nom ; autour, la place de son ombre (axolithe-media, `Filigrane::image`)
const FILIGRANES = {
    logo: { large: 100, haut: 100, vu: 64, place: 45, couches: logo(100) },
    'logo-nom': { large: 688.6, haut: 112, vu: 40, place: 45, couches: [...logo(112), { trace: NOM, teinte: TONS.tete, place: [1, 150, 106] }] },
  },
  /** Ses deux ombres, pour un film de 1080 de haut : [flou, descente, force]. */
  OMBRES = [[8, 0, 0.3], [1.5, 2, 0.4]],
  OPACITE = 0.85;
function filigrane({ large, haut, vu, place, couches }, k) {
  const e = (k * vu) / haut,
    l = Math.round(large * e + 2 * place * k),
    h = (vu + 2 * place) * k,
    placees = couches.map(({ place: [q, x, y] = [1, 0, 0], ...couche }) => ({ ...couche, place: [q * e, place * k + x * e, place * k + y * e], opacite: OPACITE })),
    dessin = placees.map(couche => couverture(couche, l, h)).reduce((a, b) => a.map((v, i) => Math.min(1, v + b[i]))),
    ombres = OMBRES.map(([flou, bas, force]) => ({ couvert: ombre(dessin, l, h, flou * k, bas * k), teinte: '#000000', opacite: force }));
  return png(peindre([...ombres, ...placees], l, h), l, h);
}

/** Chaque fichier, et ses octets. */
export function fabriquer() {
  const dans = {
    'public/favicon.svg': enSvg(icone(32), 32) + '\n',
    'public/favicon.ico': jeu([16, 32, 48]),
    'public/icon-512.png': dessiner(512),
    'public/apple-touch-icon.png': dessiner(180, { plein: true }),
    'rust/crates/axolithe-app/icons/icon.ico': jeu(TAILLES),
    'rust/crates/axolithe-app/icons/bureau.ico': jeu(TAILLES, { fleche: true }),
    'rust/crates/axolithe-app/icons/icon.png': dessiner(48),
  };
  for (const [barre, tons] of Object.entries(BARRES))
    for (const px of HORLOGE) dans[`rust/crates/axolithe-app/icons/horloge/barre-${barre}-${px}.png`] = png(peindre(logo(px, tons), px), px);
  for (const [nom, un] of Object.entries(FILIGRANES)) {
    dans[`public/assets/watermark-${nom}.svg`] = enSvg(un.couches, un.large, un.haut) + '\n';
    for (const k of [1, 2]) dans[`rust/crates/axolithe-media/filigranes/axolithe-watermark-${nom}-${1080 * k}.png`] = filigrane(un, k);
  }
  return dans;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url))
  for (const [nom, octets] of Object.entries(fabriquer())) {
    mkdirSync(dirname(join(RACINE, nom)), { recursive: true });
    writeFileSync(join(RACINE, nom), octets);
    console.log(nom, octets.length);
  }
