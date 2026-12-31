// Un seul mot pour ce qui se crée (31/12) : « création », jamais « génération », dans ce que l'utilisateur lit. Les textes
// écrits pour le modèle et les noms du code ne sont pas concernés.
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import test from 'node:test';

const lire = chemin => readFile(new URL('../' + chemin, import.meta.url), 'utf8');
const AUTRE_MOT = /g[ée]n[ée]rat/i;

/** Ce qui se lit dans la page : ses textes, et les attributs montrés ou dits (les noms du code et les mots-clés de recherche, non). */
const seLit = html => {
  const sans = html.replace(/<!--[\s\S]*?-->/g, '');
  return [...sans.matchAll(/(?:title|aria-label|placeholder|data-tip|data-settings-(?:name|sub|section|path))="([^"]*)"/g), ...sans.matchAll(/>([^<]+)</g)].map(trouve => trouve[1].trim());
};

test('les phrases du serveur et de la page ne disent que « création »', async () => {
  const phrases = (await lire('rust/crates/axolithe-core/textes/fr.toml')).split('\n').filter(ligne => ligne.startsWith('"')).map(ligne => ligne.slice(ligne.indexOf(' = '))),
    page = seLit(await lire('public/index.html'));
  assert.ok(phrases.length > 500 && page.length > 200);
  assert.deepEqual([...phrases, ...page].filter(phrase => AUTRE_MOT.test(phrase)), []);
});
