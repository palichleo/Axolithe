/** Les icônes d'index.html : une seule règle de dessin, nettes à chaque taille et sur chaque écran, et chacune sert. */
import assert from 'node:assert/strict';
import { readdir, readFile } from 'node:fs/promises';
import test from 'node:test';
import { caler, lire } from '../public/icones/caler.mjs';
import { calerLaPlanche } from '../public/icones/planche.mjs';
import { DESSINS } from '../public/prises/dessins.mjs';

/** Les symboles de la page : `[nom, grille, formes]`, chaque forme comme `caler` la prend. */
async function symboles() {
  const page = await readFile(new URL('../public/index.html', import.meta.url), 'utf8');
  return [...page.matchAll(/<symbol id="([^"]+)" viewBox="0 0 (\d+) \d+">([\s\S]*?)<\/symbol>/g)].map(([, nom, grille, dessin]) => {
    const formes = [...dessin.matchAll(/<([a-z]+)\b([^>]*?)\/?>/g)].map(([, balise, traits]) => {
      const lus = Object.fromEntries([...traits.matchAll(/([a-z-]+)="([^"]*)"/g)].map(([, cle, valeur]) => [cle, valeur]));
      const forme = { balise, aplat: lus.stroke === 'none', attributs: Object.keys(lus) };
      for (const [cle, valeur] of Object.entries(lus)) forme[cle] = cle === 'd' ? valeur : Number(valeur);
      return forme;
    });
    return [nom, Number(grille), formes];
  });
}

/** Les bords droits de formes : `[axe, place, aplat]`. Un bout de moins de deux unités, une courbe ou une oblique ne comptent pas. */
function bords(formes) {
  const trouves = [];
  for (const { balise, aplat, ...forme } of formes) {
    if (balise === 'rect') trouves.push(['x', forme.x, aplat], ['x', forme.x + forme.width, aplat], ['y', forme.y, aplat], ['y', forme.y + forme.height, aplat]);
    if (balise !== 'path') continue;
    let ici = null, debut = null;
    for (const [ordre, ...n] of lire(forme.d)) {
      const la = ordre === 'Z' ? debut : n.slice(-2);
      if (ordre === 'M') debut = la;
      else if (ordre !== 'A' && ordre !== 'C')
        for (const axe of [0, 1])
          if (Math.abs(la[axe] - ici[axe]) < 0.005 && Math.abs(la[1 - axe] - ici[1 - axe]) >= 2) trouves.push(['xy'[axe], ici[axe], aplat]);
      ici = la;
    }
  }
  return trouves;
}
/** L'écart d'une place à la plus proche de celles qui sont nettes : au milieu d'un point pour un trait impair, entre deux sinon. */
const flou = (place, trait, aplat) => Math.abs((((place - (aplat || trait % 2 === 0 ? 0 : 0.5) + 0.5) % 1) + 1) % 1 - 0.5);

test('chaque dessin suit la règle écrite au-dessus de la planche', async () => {
  const fautes = [];
  for (const [nom, grille, formes] of await symboles()) {
    if (grille !== (/^k-(min|max|rest|ferme)$/.test(nom) ? 10 : 18)) fautes.push(`${nom} : grille de ${grille}`);
    for (const { balise, attributs } of formes) {
      if (!['path', 'rect', 'circle'].includes(balise)) fautes.push(`${nom} : <${balise}>`);
      for (const attribut of attributs) if (/^(stroke-|class|style|transform)/.test(attribut)) fautes.push(`${nom} : ${attribut}`);
    }
    for (const [axe, place, aplat] of bords(formes)) if (flou(place, 1, aplat) > 0.001) fautes.push(`${nom} : ${axe}=${place}`);
  }
  assert.deepEqual(fautes, []);
});

test('un trait droit reste sur les points de l’écran, à chaque taille : 100, 125, 150, 175 et 200 %', async () => {
  const fautes = [];
  for (const [nom, boite, formes] of await symboles())
    for (const finesse of [1, 1.25, 1.5, 1.75, 2])
      for (const taille of boite === 18 ? [18, 14] : []) {
        const points = Math.round(taille * finesse),
          trait = Math.max(1, Math.round(points / boite)),
          calees = caler(formes, { boite, points, trait });
        for (const [axe, place, aplat] of bords(calees)) if (flou(place, trait, aplat) > 0.01) fautes.push(`${nom} à ${points} : ${axe}=${place}`);
        // Rien ne sort de la boîte.
        for (const [, place] of bords(calees)) if (place < 0 || place > points) fautes.push(`${nom} à ${points} : ${place} dépasse`);
      }
  assert.deepEqual(fautes, []);
});

test('caler garde un dessin tel quel à 18 points, et le garde symétrique ailleurs', async () => {
  const plus = [{ balise: 'path', d: 'M9.5 3.5v12M3.5 9.5h12' }];
  assert.equal(caler(plus, { boite: 18, points: 18, trait: 1 })[0].d, 'M9.5 3.5L9.5 15.5M3.5 9.5L15.5 9.5');
  for (const [points, trait] of [[14, 1], [21, 1], [23, 1], [27, 2]]) {
    const [, haut, , bas] = caler(plus, { boite: 18, points, trait })[0].d.match(/[\d.]+/g).map(Number),
      milieu = Number(caler(plus, { boite: 18, points, trait })[0].d.match(/[\d.]+/)[0]);
    assert.equal(Math.round((milieu - haut) * 100), Math.round((bas - milieu) * 100), `à ${points} points`);
  }
  // Un point (« v.01 ») et le trait au-dessus de lui restent sur la même colonne.
  const info = lire(caler([{ balise: 'path', d: 'M9.5 8.5v4M9.5 6.5v.01' }], { boite: 18, points: 14, trait: 1 })[0].d);
  assert.equal(info[0][1], info[2][1]);
});

// Un nom d'icône s'écrit de plusieurs façons : `#k-x`, `icone('x')`, `icon('x')`, `icone: 'x'`… ; les prises traduisent encore les leurs.
const symbole = nom => 'k-' + (DESSINS[nom] ?? nom);
/** Les fonctions qui reçoivent un nom d'icône : à quel rang, et dans quels fichiers (tous sans rien). */
const APPELS = {
  icone: [0],
  icon: [0],
  dessin: [0],
  symbol: [0, /^take-player\.mjs$/],
  button: [3],
  press: [3],
  withIcon: [1],
  title: [1, /^distribution\.mjs$/],
  trackName: [1],
  vitesse: [0],
};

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
  const demander = (nom, place) => trouvees.push([symbole(nom), place]);
  for (const trouve of texte.matchAll(/#k-([a-z0-9-]*[a-z0-9])(?![-a-z0-9])/g)) demander(trouve[1], trouve.index);
  for (const trouve of texte.matchAll(new RegExp(`\\b(${Object.keys(APPELS).join('|')})\\(`, 'g'))) {
    const [rang, ou] = APPELS[trouve[1]];
    if (ou && !ou.test(fichier)) continue;
    const donnes = argumentsDe(texte, trouve.index + trouve[0].length - 1);
    // (Un `dessin` à deux arguments n'est pas celui des icônes.)
    if (trouve[1] === 'dessin' && donnes.length > 1) continue;
    for (const nom of nomsEcrits(donnes[rang] ?? '')) demander(nom, trouve.index);
  }
  for (const trouve of texte.matchAll(/\b(?:icone|icon|picto): *([^,}\n]*)/g))
    for (const nom of nomsEcrits(trouve[1])) demander(nom, trouve.index);
  // Les tables, et le nom qu'on y lit : le premier de chaque ligne ; dans celle des gestes d'un choix, le second.
  const apresDeuxPoints = /: *\[? *'([a-z0-9-]+)'/g;
  const tables = [[/\bconst (\w*ICON\w*|DRAWINGS|PICTO|glyph)\b[^{;]*\{([^}]*)\}/g, apresDeuxPoints]];
  if (fichier === 'chat/trace/etapes.mjs') tables.push([/\bconst (GENRES) = \{([\s\S]*?)\n\};/g, apresDeuxPoints]);
  if (fichier === 'take-choice.mjs') tables.push([/\bconst (CHOICE_ACTS) = \[([\s\S]*?)\n\];/g, /\['[a-z]+', *'([a-z0-9-]+)'/g]);
  for (const [forme, noms] of tables)
    for (const trouve of texte.matchAll(forme))
      for (const [, nom] of trouve[2].matchAll(noms))
        demander(nom, trouve.index);
  return trouvees;
}

test('toute icône demandée par un nom écrit en toutes lettres existe dans index.html, et chacune sert', async () => {
  const racine = new URL('../public/', import.meta.url);
  const noms = new Set((await symboles()).map(([nom]) => nom)),
    jamais = new Set(noms);
  const fichiers = (await readdir(racine, { recursive: true }))
    .map(nom => nom.replaceAll('\\', '/'))
    .filter(nom => /\.(mjs|js|html)$/.test(nom) && !/^(vendor|fonts)\//.test(nom))
    .sort();
  let lues = 0;
  // La table qui traduit les anciens noms (prises/dessins.mjs).
  const absentes = Object.values(DESSINS)
    .filter(nom => !noms.has('k-' + nom))
    .map(nom => `prises/dessins.mjs : k-${nom}`);
  for (const fichier of fichiers) {
    const texte = await readFile(new URL(fichier, racine), 'utf8');
    for (const [symbole, place] of demandes(fichier, texte)) {
      lues++;
      jamais.delete(symbole);
      if (!noms.has(symbole)) absentes.push(`${fichier}, ligne ${texte.slice(0, place).split('\n').length} : ${symbole}`);
    }
  }
  assert.ok(lues > 200, `seulement ${lues} demandes lues : les formes cherchées ne sont plus celles de la page`);
  assert.deepEqual(absentes, []);
  assert.deepEqual([...jamais], [], 'plus personne ne les demande : enlevez-les');
});

test('la planche porte chaque dessin en deux tailles, et se recale quand l’écran change', () => {
  const element = (localName, attributs = {}) => ({
    localName,
    children: [],
    get attributes() {
      return Object.entries(attributs).map(([name, value]) => ({ name, value }));
    },
    getAttribute: nom => attributs[nom] ?? null,
    setAttribute: (nom, valeur) => void (attributs[nom] = valeur),
    cloneNode: () => element(localName, { ...attributs }),
    append(enfant) {
      this.children.push(enfant);
    },
    replaceChildren(...enfants) {
      this.children = enfants;
    },
  });
  const plus = element('symbol'), mesures = {}, demandes = [];
  plus.append(element('path', { d: 'M9.5 3.5v12M3.5 9.5h12' }));
  const page = {
    querySelectorAll: () => [plus],
    createElementNS: (_, nom) => element(nom),
    documentElement: { style: { setProperty: (nom, valeur) => void (mesures[nom] = valeur) } },
  };
  let redimensionner = null;
  const vue = { devicePixelRatio: 1, addEventListener: (_, suite) => (redimensionner = suite), matchMedia: demande => ({ addEventListener: (_, suite) => demandes.push([demande, suite]) }) };
  const vus = () => plus.children.map(taille => [taille.getAttribute('class'), taille.children[0].getAttribute('d')]);
  calerLaPlanche(page, vue);
  assert.deepEqual(vus(), [['icone-normale', 'M9.5 3.5L9.5 15.5M3.5 9.5L15.5 9.5'], ['icone-petite', 'M7.5 2.5L7.5 12.5M2.5 7.5L12.5 7.5']]);
  assert.deepEqual(mesures, { '--icone': '18px', '--icone-petite': '14px' });
  vue.devicePixelRatio = 1.25;
  demandes[0][1]();
  assert.equal(demandes[1][0], '(resolution: 1.25dppx)');
  assert.deepEqual([plus.children.length, mesures['--icone'], plus.children[0].getAttribute('transform')], [2, '18.4px', `scale(${18 / 23})`]);
  // La fenêtre change de taille sur le même écran : rien n'est refait. Sur un autre : elle se recale aussi.
  const avant = plus.children[0];
  redimensionner();
  assert.equal(plus.children[0], avant);
  vue.devicePixelRatio = 2;
  redimensionner();
  assert.equal(plus.children[0].getAttribute('transform'), 'scale(0.5)');
});
