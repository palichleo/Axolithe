/** A-t-il essayé ce qu'il a changé ? La marque sous sa réponse, d'après ses seules étapes (public/chat/trace/essai.mjs). */
import assert from 'node:assert/strict';
import test from 'node:test';
import { essaiDe } from '../public/chat/trace/essai.mjs';

const ecrit = (autres = {}) => ({ genre: 'ecrit', ms: 1, resume: 'a.py', plus: 1, moins: 0, ...autres });
const lance = (resume, autres = {}) => ({ genre: 'commande', ms: 1, resume, essai: true, ...autres });
const lit = { genre: 'commande', ms: 1, resume: 'cat a.py' };
const montre = (autres = {}) => ({ genre: 'montre', ms: 1, resume: 'page.html', ...autres });
const delegue = { genre: 'delegue', ms: 1, resume: '', appels: ['c'] };
const essaye = commande => ({ etat: 'essaye', commande });
const rate = commande => ({ etat: 'rate', commande });
const change = { etat: 'change' };

test('essayé : la dernière commande lancée après son dernier changement a fini sans erreur', () => {
  assert.deepEqual(essaiDe([ecrit(), lance('pytest')]), essaye('pytest'));
  assert.deepEqual(essaiDe([ecrit(), lance('pytest', { issue: 'echec' }), ecrit(), lance('node a.js'), lit]), essaye('node a.js'));
});

test('dernier essai raté : elle a échoué ou dépassé son délai', () => {
  for (const issue of ['echec', 'delai']) assert.deepEqual(essaiDe([ecrit(), lance('ok'), lance('pytest', { issue })]), rate('pytest'));
  // Une maquette montrée ensuite n'efface pas l'échec.
  assert.deepEqual(essaiDe([ecrit(), lance('pytest', { issue: 'echec' }), montre()]), rate('pytest'));
});

test('changé depuis l’essai : il avait essayé, a changé un fichier, et n’a rien relancé', () => {
  assert.deepEqual(essaiDe([lance('pytest'), ecrit()]), change);
  assert.deepEqual(essaiDe([ecrit(), lance('pytest', { issue: 'echec' }), ecrit(), lit]), change);
  // Une commande refusée n'a rien essayé : elle ne relance rien.
  assert.deepEqual(essaiDe([lance('pytest'), ecrit(), { genre: 'commande', ms: 1, resume: 'pytest', issue: 'refuse' }]), change);
  // Ni une maquette ratée, qui ne se voit pas.
  assert.deepEqual(essaiDe([lance('pytest'), ecrit(), montre({ issue: 'echec' })]), change);
});

test('aucune marque sans changement : rien écrit, un essai refusé, une écriture ratée, un rangement', () => {
  for (const etapes of [[], [lit], [lance('pytest')], [lance('pytest'), ecrit({ issue: 'refuse' })], [lance('pytest'), { genre: 'ecrit', ms: 1, resume: 'a.pdf → b\\a.pdf' }]])
    assert.equal(essaiDe(etapes), null, JSON.stringify(etapes));
});

test('aucune marque quand rien ne permet de dire : un texte sans rien à lancer, une maquette montrée, une ancienne conversation', () => {
  for (const etapes of [
    [ecrit()],
    [ecrit(), lit],
    [lance('pytest'), ecrit(), montre()],
    // D'avant : ses commandes ne disent pas si elles essayaient.
    [{ genre: 'commande', ms: 1, resume: 'pytest' }, ecrit(), { genre: 'commande', ms: 1, resume: 'pytest' }],
    // Partie pour durer : ni essayé, ni « sans le relancer ».
    [lance('pytest'), ecrit(), lance('npm run dev', { essai: 'fond' })],
    [lance('npm run dev', { essai: 'fond' }), ecrit()],
    // Arrêtée en route.
    [ecrit(), lance('pytest', { issue: 'arrete' })],
    // Un sous-agent a pu écrire ou essayer depuis.
    [ecrit(), lance('pytest'), delegue],
    [lance('pytest'), ecrit(), delegue],
  ])
    assert.equal(essaiDe(etapes), null, JSON.stringify(etapes));
});
