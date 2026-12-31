/** Une durée s'écrit pareil partout (public/durees.mjs) : jamais « 01.37 S », qui se lisait comme des minutes. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { dureeDite, tempsDeCreation, workSaid } from '../public/durees.mjs';
import { duree } from '../public/chat/creations/cadre.mjs';
import { generationTime } from '../public/generation-time.mjs';
import { lengthText } from '../public/take-tile.mjs';

// Les mêmes cas qu'au serveur (axolithe-create/src/choix/durees.rs).
const CAS = [[145 / 24, '6 s'], [1.37, '1,4 s'], [0, '0 s'], [59.96, '1 min'], [86, '1 min 26'], [119.6, '2 min'], [125, '2 min 05'], [3900, '1 h 05'], [7200, '2 h']];

test('« 1,4 s », « 6 s », « 1 min 26 » : la même écriture partout', () => {
  for (const [secondes, dit] of CAS) assert.equal(dureeDite(secondes), dit, String(secondes));
  for (const ecrire of [duree, lengthText, s => generationTime(s * 1000)]) {
    assert.equal(ecrire(6), '6 s');
    assert.equal(ecrire(86), '1 min 26');
  }
  // Inconnue : rien. Un plan demandé négatif se dit tel quel.
  assert.deepEqual([duree(0), lengthText(undefined), generationTime(-1), dureeDite(-3)], ['', '', '', '-3 s']);
});

test('le temps d’un travail se dit à grands pas, et rien quand on ne le sait pas', () => {
  assert.deepEqual([3, 20, 57, 58, 100, 223, 290, 296, 354, 660].map(workSaid), ['5 s', '20 s', '55 s', '1 min', '1 min 40', '3 min 40', '4 min 50', '5 min', '6 min', '11 min']);
  // Ce qui se dit à côté de « Créer » ; plusieurs d'un coup : le temps de toutes.
  assert.deepEqual([tempsDeCreation(32), tempsDeCreation(32, 3), tempsDeCreation(undefined), tempsDeCreation(null, 3)], ['environ 30 s', 'environ 1 min 40', '', '']);
});
