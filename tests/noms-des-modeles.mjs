/**
 * Aucun modèle de création n'est connu du programme par son nom : ce qu'il décide pour un modèle est écrit dans sa fiche
 * (runner/families/*.json), et un modèle inconnu est traité comme les autres. Chaque nom et chaque identifiant des fiches
 * présentes est cherché dans le code du serveur (rust/crates/<paquet>/src) et dans celui de la page (public/), hors
 * essais et commentaires. Aucun nom n'est écrit ici.
 */
import test from 'node:test';
import assert from 'node:assert/strict';
import { readdir, readFile } from 'node:fs/promises';

const RACINE = new URL('../', import.meta.url);
const lire = chemin => readFile(new URL(chemin, RACINE), 'utf8');

/** Les fichiers sous `dossier` dont le nom convient, sans descendre dans ceux que `ecarte` nomme. */
async function fichiers(dossier, convient, ecarte = () => false) {
  const trouves = [];
  for (const entree of await readdir(new URL(dossier, RACINE), { withFileTypes: true })) {
    if (ecarte(entree.name)) continue;
    const chemin = dossier + entree.name;
    if (entree.isDirectory()) trouves.push(...(await fichiers(chemin + '/', convient, ecarte)));
    else if (convient(entree.name)) trouves.push(chemin);
  }
  return trouves;
}

/** Ce par quoi une fiche peut se nommer : son identifiant, son module, ses noms montrés, ceux de ses IC-LoRA. */
async function nomsDesFiches() {
  const noms = new Set();
  for (const chemin of await fichiers('runner/families/', nom => nom.endsWith('.json'))) {
    const fiche = JSON.parse(await lire(chemin));
    for (const nom of [fiche.family, fiche.module, fiche.label, fiche.model.name, fiche.model.section])
      if (nom) noms.add(nom);
    for (const { name } of fiche.icLoras ?? []) noms.add(name);
  }
  return [...noms];
}

/**
 * Le code sans ses commentaires, ligne pour ligne. Les chaînes restent ; en JavaScript une barre oblique ouvre une
 * expression régulière là où rien ne peut être divisé.
 */
export function sansCommentaires(code, langue) {
  let sortie = '',
    i = 0,
    avant = '';
  const blanc = texte => texte.replace(/[^\n]/g, ' ');
  const jusqu_a = fin => {
    const ou = code.indexOf(fin, i + 2);
    return ou < 0 ? code.length : ou + (fin === '\n' ? 0 : fin.length);
  };
  const chaine = fin => {
    let j = i + 1,
      classe = false;
    while (j < code.length && (classe || code[j] !== fin)) {
      if (code[j] === '\\') j++;
      else if (fin === '/' && code[j] === '[') classe = true;
      else if (classe && code[j] === ']') classe = false;
      j++;
    }
    return j + 1;
  };
  while (i < code.length) {
    const deux = code.slice(i, i + 2);
    let fin = i + 1,
      garde = true;
    if (deux === '/*' && langue !== 'html') [fin, garde] = [jusqu_a('*/'), false];
    else if (deux === '//' && (langue === 'js' || langue === 'rust')) [fin, garde] = [jusqu_a('\n'), false];
    else if (langue === 'html' && code.startsWith('<!--', i)) [fin, garde] = [jusqu_a('-->'), false];
    else if (langue === 'rust' && /^b?r#*"/.test(code.slice(i, i + 12)) && !/\w/.test(code[i - 1] ?? '')) {
      const [ouverture, diese] = code.slice(i).match(/^b?r(#*)"/),
        ou = code.indexOf('"' + diese, i + ouverture.length);
      fin = ou < 0 ? code.length : ou + 1 + diese.length;
    } else if (langue === 'rust' && code[i] === "'") {
      // Un caractère (« 'x' », « '\n' ») ou le nom d'une durée de vie, qui n'ouvre rien.
      const lu = code.slice(i).match(/^'(\\.[^']*|[^\\'])'/);
      if (lu) fin = i + lu[0].length;
    } else if (code[i] === '"' && langue !== 'html') fin = chaine('"');
    else if (langue === 'js' && (code[i] === "'" || code[i] === '`')) fin = chaine(code[i]);
    else if (langue === 'js' && code[i] === '/' && /(^|[(,=:[!&|?{};+*%<>~^-]|\b(return|typeof|case))$/.test(avant))
      fin = chaine('/');
    const bout = code.slice(i, fin);
    sortie += garde ? bout : blanc(bout);
    if (garde && bout.trim()) avant = (avant + bout.trim()).slice(-8);
    i = fin;
  }
  return sortie;
}

/** Le code Rust sans ses essais : chaque élément sous `#[cfg(test)]`, jusqu'à son `;` ou son accolade fermante. */
function sansEssais(code) {
  for (let ou; (ou = code.indexOf('#[cfg(test)]')) >= 0; ) {
    let i = ou + 12,
      ouvertes = 0;
    for (; i < code.length; i++) {
      if (code[i] === '{') ouvertes++;
      else if (code[i] === '}' && --ouvertes === 0) break;
      else if (code[i] === ';' && ouvertes === 0) break;
    }
    code = code.slice(0, ou) + code.slice(ou, i + 1).replace(/[^\n]/g, ' ') + code.slice(i + 1);
  }
  return code;
}

test('aucun nom de modèle d’une fiche n’est écrit dans le code du serveur ni dans celui de la page', async () => {
  const noms = await nomsDesFiches();
  assert.ok(noms.length > 0, 'aucune fiche lue');
  const motifs = noms.map(nom => [
    nom,
    new RegExp(`(?<![\\p{L}\\p{N}_])${nom.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}(?![\\p{L}\\p{N}_])`, 'iu'),
  ]);
  // Les bancs ne sont pas livrés (axolithe-essais), ni les fichiers d'essais ; public/vendor est le code d'autrui.
  const tous = [];
  for (const paquet of await readdir(new URL('rust/crates/', RACINE)))
    if (paquet !== 'axolithe-essais')
      tous.push(
        ...(await fichiers(`rust/crates/${paquet}/src/`, nom => nom.endsWith('.rs') && !/^essais/.test(nom), nom => nom === 'essais')),
      );
  // Un module déclaré sous `#[cfg(test)]` (`effacement/mot_rare.rs`) est un essai, quel que soit son nom.
  const essais = new Set();
  for (const chemin of tous)
    for (const [, module] of (await lire(chemin)).matchAll(/#\[cfg\(test\)\]\s*mod (\w+);/g)) {
      const dossier = chemin.replace(/(?:\/(?:mod|lib|main))?\.rs$/, '');
      essais.add(`${dossier}/${module}.rs`).add(`${dossier}/${module}/mod.rs`);
    }
  const rust = tous.filter(chemin => !essais.has(chemin));
  const page = await fichiers('public/', nom => /\.(mjs|js|html|css)$/.test(nom), nom => nom === 'vendor');
  const ecrits = [];
  for (const chemin of [...rust, ...page]) {
    const langue = chemin.endsWith('.rs') ? 'rust' : /\.(mjs|js)$/.test(chemin) ? 'js' : chemin.split('.').pop();
    let code = sansCommentaires(await lire(chemin), langue);
    if (langue === 'rust') code = sansEssais(code);
    code.split('\n').forEach((ligne, rang) => {
      const nom = motifs.find(([, motif]) => motif.test(ligne))?.[0];
      if (nom) ecrits.push(`${chemin}:${rang + 1} « ${nom} » : ${ligne.trim().slice(0, 100)}`);
    });
  }
  assert.deepEqual(ecrits, []);
});
