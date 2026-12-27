/** Les icônes d'index.html : nettes sur un écran ordinaire (100 %), et toutes celles que la page demande y sont. */
import assert from 'node:assert/strict';
import { readdir, readFile } from 'node:fs/promises';
import test from 'node:test';
import { DESSINS } from '../public/prises/dessins.mjs';

// La taille (px) où chaque icône sert le plus, quand ce n'est pas celle de sa famille (« k- » : 18 ; « i- » : 16).
const TAILLES = {
  10: 'k-min k-max k-rest k-ferme',
  12: 'k-monte k-descend',
  13: 'i-undo',
  14: 'k-signet k-copie k-moins i-copy i-plus i-minus i-info i-chip i-lock i-boxes',
  15: 'i-warn i-trash i-stop i-reel i-like i-dislike',
  16: 'k-tourne k-recentre',
  17: 'k-regl k-cam i-sliders i-spin i-play i-forward i-previous i-first i-start i-end i-loop i-volume i-volume-off i-fullscreen i-fullscreen-exit i-pause i-mic i-recenter i-act-compare',
  18: 'i-cloud i-file i-folder i-globe i-place',
  20: 'i-dice',
};
const PROPRES = new Map(Object.entries(TAILLES).flatMap(([px, noms]) => noms.split(' ').map(nom => [nom, Number(px)])));
const NOMBRES = { m: 2, l: 2, h: 1, v: 1, c: 6, s: 4, q: 4, t: 2, a: 7, z: 0 };

/**
 * Les bords horizontaux et verticaux d'un dessin : sa place sur l'axe qui le traverse, et s'il borde un aplat.
 * (Courbes et obliques n'ont pas de place nette ; un bout d'une unité ou moins ne se voit pas.)
 */
function bordsDroits(dessin) {
  const bords = [];
  const trait = (x1, y1, x2, y2, aplat) => {
    if (Math.abs(x1 - x2) < 1e-6 && Math.abs(y1 - y2) > 1) bords.push({ ou: 'x', place: x1, aplat });
    else if (Math.abs(y1 - y2) < 1e-6 && Math.abs(x1 - x2) > 1) bords.push({ ou: 'y', place: y1, aplat });
  };
  for (const [, balise, traits] of dessin.matchAll(/<(path|rect)\b([^>]*?)\/?>/g)) {
    const lire = nom => traits.match(new RegExp(`(?:^|\\s)${nom}="([^"]*)"`))?.[1],
      aplat = lire('stroke') === 'none';
    // Une teinte transparente posée sous des traits : ce sont eux qu'on voit.
    if (lire('fill-opacity')) continue;
    if (balise === 'rect') {
      const [x, y, large, haut, rond] = ['x', 'y', 'width', 'height', 'rx'].map(nom => Number(lire(nom) ?? 0));
      trait(x + rond, y, x + large - rond, y, aplat);
      trait(x + rond, y + haut, x + large - rond, y + haut, aplat);
      trait(x, y + rond, x, y + haut - rond, aplat);
      trait(x + large, y + rond, x + large, y + haut - rond, aplat);
      continue;
    }
    const mots = lire('d').match(/[a-zA-Z]|-?(?:\d*\.\d+|\d+)/g);
    let rang = 0, ordre = '', x = 0, y = 0, departX = 0, departY = 0;
    while (rang < mots.length) {
      if (/[a-zA-Z]/.test(mots[rang])) ordre = mots[rang++];
      const sorte = ordre.toLowerCase(), relatif = ordre === sorte, combien = NOMBRES[sorte];
      const valeurs = mots.slice(rang, (rang += combien)).map(Number);
      if (sorte === 'z') {
        trait(x, y, departX, departY, aplat);
        [x, y] = [departX, departY];
        continue;
      }
      let versX = x, versY = y;
      if (sorte === 'h') versX = (relatif ? x : 0) + valeurs[0];
      else if (sorte === 'v') versY = (relatif ? y : 0) + valeurs[0];
      else [versX, versY] = [(relatif ? x : 0) + valeurs[combien - 2], (relatif ? y : 0) + valeurs[combien - 1]];
      if (sorte === 'm') [departX, departY, ordre] = [versX, versY, relatif ? 'l' : 'L'];
      else if ('lhv'.includes(sorte)) trait(x, y, versX, versY, aplat);
      [x, y] = [versX, versY];
    }
  }
  return bords;
}

test('à 100 %, aucun trait droit d’une icône ne tombe entre deux pixels, à la taille où elle sert le plus', async () => {
  const page = await readFile(new URL('../public/index.html', import.meta.url), 'utf8');
  const icones = [...page.matchAll(/<symbol id="([^"]+)" viewBox="0 0 ([\d.]+) [\d.]+">([\s\S]*?)<\/symbol>/g)];
  assert.equal(icones.length, page.split('<symbol ').length - 1, 'chaque symbole est lu');
  const floues = [];
  for (const [, nom, boite, dessin] of icones) {
    assert.doesNotMatch(dessin, /<(line|polyline|polygon)\b/, `${nom} : écrivez-la en « path », cet essai ne lit que lui et « rect »`);
    const taille = PROPRES.get(nom) ?? (nom.startsWith('k-') ? 18 : 16);
    const mauvais = bordsDroits(dessin).filter(({ place, aplat }) => {
      // Le milieu d'un trait tombe au milieu d'un pixel ; le bord d'un aplat, entre deux.
      const pixel = (place * taille) / Number(boite),
        reste = pixel - Math.floor(pixel);
      return (aplat ? Math.min(reste, 1 - reste) : Math.abs(reste - 0.5)) > 0.06;
    });
    if (mauvais.length) floues.push(`${nom} (${taille} px) : ${mauvais.map(({ ou, place }) => `${ou}=${+place.toFixed(2)}`).join(' ')}`);
  }
  assert.deepEqual(floues, []);
  const noms = new Set(icones.map(([, nom]) => nom));
  assert.deepEqual([...PROPRES.keys()].filter(nom => !noms.has(nom)), [], 'une taille dite pour une icône qui n’existe plus');
});
// Un nom d'icône s'écrit de plusieurs façons. `icone('x')` et `icone: 'x'` demandent « k-x » ; `icon` demande « i-x »,
// sauf là où la page lui donne une autre fonction : `dessin` (prises/dessins.mjs, qui traduit) ou `icone`.
const ICON_TRADUIT = /^(take-tile\.mjs|prises\/)/;
const ICON_DE_LA_MAQUETTE = /^(model-choice|output-actions)\.mjs$/;
const maquette = nom => 'k-' + nom,
  ancienne = nom => 'i-' + nom,
  traduite = nom => 'k-' + (DESSINS[nom] ?? nom);
/** Les fonctions qui reçoivent un nom d'icône : à quel rang, ce qu'il vise, et dans quels fichiers (tous sans rien). */
const APPELS = {
  icone: [0, maquette],
  icon: [0, null],
  dessin: [0, traduite],
  symbol: [0, ancienne, /^take-player\.mjs$/],
  button: [3, ancienne],
  press: [3, ancienne],
  withIcon: [1, ancienne],
  title: [1, ancienne, /^distribution\.mjs$/],
  trackName: [1, maquette],
  vitesse: [0, maquette],
};
// Les tables de noms : celles de ces deux-là visent « i- », les autres « k- ».
const TABLES_EN_I = /^(USAGE_ICONS|glyph)$/;

/** Les arguments d'un appel dont la parenthèse ouvre à `debut`, coupés aux virgules qui sont les siennes. */
function argumentsDe(texte, debut) {
  const coupes = [''];
  let profondeur = 0, guillemet = '';
  for (let rang = debut + 1; rang < texte.length; rang++) {
    const signe = texte[rang];
    if (guillemet) {
      if (signe === '\\') coupes[coupes.length - 1] += texte[rang++];
      else if (signe === guillemet) guillemet = '';
    } else if (signe === "'" || signe === '"' || signe === '`') guillemet = signe;
    else if ('([{'.includes(signe)) profondeur++;
    else if (')]}'.includes(signe) && profondeur-- === 0) return coupes;
    else if (signe === ',' && profondeur === 0) {
      coupes.push('');
      continue;
    }
    coupes[coupes.length - 1] += texte[rang];
  }
  return coupes;
}

/** Les noms écrits dans un argument ou une valeur : le texte lui-même, ou les deux côtés d'un choix (« a ? 'x' : 'y' »). */
function nomsEcrits(valeur) {
  const choix = valeur.indexOf('?');
  const cotes = choix < 0 ? (valeur.match(/^\s*'[a-z0-9-]*'/)?.[0] ?? '') : valeur.slice(choix);
  return [...cotes.matchAll(/(?<![=!]== *)'([a-z0-9-]+)'/g)].map(([, nom]) => nom);
}

/** Les symboles que demande un fichier de la page : `[symbole, place dans le texte]`. */
function demandes(fichier, texte) {
  const trouvees = [];
  const demander = (symbole, place) => trouvees.push([symbole, place]);
  const icon = ICON_TRADUIT.test(fichier) ? traduite : ICON_DE_LA_MAQUETTE.test(fichier) ? maquette : ancienne;
  for (const trouve of texte.matchAll(/#([ik]-[a-z0-9-]*[a-z0-9])(?![-a-z0-9])/g)) demander(trouve[1], trouve.index);
  for (const trouve of texte.matchAll(new RegExp(`\\b(${Object.keys(APPELS).join('|')})\\(`, 'g'))) {
    const [rang, vise, ou] = APPELS[trouve[1]];
    if (ou && !ou.test(fichier)) continue;
    const donnes = argumentsDe(texte, trouve.index + trouve[0].length - 1);
    // (Un `dessin` à deux arguments n'est pas celui des icônes.)
    if (trouve[1] === 'dessin' && donnes.length > 1) continue;
    for (const nom of nomsEcrits(donnes[rang] ?? '')) demander((vise ?? icon)(nom), trouve.index);
  }
  for (const trouve of texte.matchAll(/\b(icone|icon): *([^,}\n]*)/g))
    for (const nom of nomsEcrits(trouve[2])) demander((trouve[1] === 'icone' ? maquette : icon)(nom), trouve.index);
  // Les tables, et le nom qu'on y lit : le premier de chaque ligne ; dans celle des gestes d'un choix, le second.
  const apresDeuxPoints = /: *\[? *'([a-z0-9-]+)'/g;
  const tables = [[/\bconst (\w*ICON\w*|DRAWINGS|glyph)\b[^{;]*\{([^}]*)\}/g, apresDeuxPoints]];
  if (fichier === 'chat/trace/etapes.mjs') tables.push([/\bconst (GENRES) = \{([\s\S]*?)\n\};/g, apresDeuxPoints]);
  if (fichier === 'take-choice.mjs') tables.push([/\bconst (CHOICE_ACTS) = \[([\s\S]*?)\n\];/g, /\['[a-z]+', *'([a-z0-9-]+)'/g]);
  for (const [forme, noms] of tables)
    for (const trouve of texte.matchAll(forme))
      for (const [, nom] of trouve[2].matchAll(noms))
        demander((trouve[1] === 'CHOICE_ACTS' || TABLES_EN_I.test(trouve[1]) ? ancienne : maquette)(nom), trouve.index);
  return trouvees;
}

test('toute icône demandée par un nom écrit en toutes lettres existe dans index.html', async () => {
  const racine = new URL('../public/', import.meta.url);
  const page = await readFile(new URL('index.html', racine), 'utf8');
  const symboles = new Set([...page.matchAll(/<symbol id="([^"]+)"/g)].map(([, nom]) => nom));
  const fichiers = (await readdir(racine, { recursive: true }))
    .map(nom => nom.replaceAll('\\', '/'))
    .filter(nom => /\.(mjs|js|html)$/.test(nom) && !/^(vendor|fonts)\//.test(nom))
    .sort();
  let lues = 0;
  // La table qui traduit les anciens noms (prises/dessins.mjs).
  const absentes = Object.values(DESSINS)
    .filter(nom => !symboles.has(maquette(nom)))
    .map(nom => `prises/dessins.mjs : ${maquette(nom)}`);
  for (const fichier of fichiers) {
    const texte = await readFile(new URL(fichier, racine), 'utf8');
    for (const [symbole, place] of demandes(fichier, texte)) {
      lues++;
      if (!symboles.has(symbole)) absentes.push(`${fichier}, ligne ${texte.slice(0, place).split('\n').length} : ${symbole}`);
    }
  }
  assert.ok(lues > 200, `seulement ${lues} demandes lues : les formes cherchées ne sont plus celles de la page`);
  assert.deepEqual(absentes, []);
});
