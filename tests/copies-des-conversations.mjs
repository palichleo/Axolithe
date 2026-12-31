/** Les copies des conversations dans les Paramètres : leurs dates, y revenir, et le dossier où elles vont. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { copiesDesConversations, ilYA, leJour } from '../public/parametres/copies-des-conversations.mjs';
import { attendre, leBouton, poserPage } from './fixtures/page.mjs';

const MIDI = new Date(2026, 11, 31, 12);
const uneVue = (plus = {}) => ({
  copies: [
    { name: 'a.gz', day: '2026-12-31', return: true },
    { name: 'b.gz', day: '2026-12-30', return: false },
    { name: 'c.gz', day: '2026-12-03', return: false },
  ],
  bytes: 9 * 1024 ** 2, folder: null, absent: false, failed: false, ...plus,
});

function poser(t, vue) {
  const { $, corps } = poserPage(t),
    demandes = [],
    avis = [],
    relances = [];
  const api = async (chemin, corpsEnvoye) => {
    demandes.push([chemin, corpsEnvoye]);
    if (chemin === 'files/choose') return { json: async () => ({ path: 'E:\\Copies' }) };
    if (chemin === 'copies/dossier') {
      if (corpsEnvoye.folder === 'refusé') throw new Error('Axolithe ne peut pas écrire dans ce dossier.');
      return { json: async () => ({ ...vue, folder: corpsEnvoye.folder }) };
    }
    return { json: async () => vue };
  };
  const copies = copiesDesConversations({ $, api, notice: dit => avis.push(dit), relancer: async copie => relances.push(copie), maintenant: () => MIDI });
  return { $, corps, copies, demandes, avis, relances, menu: () => corps.querySelectorAll('[role="menu"]').at(-1) };
}

test('un jour se dit comme on le dit', () => {
  assert.deepEqual([leJour('2026-12-30', MIDI), leJour('2025-12-30', MIDI)], ['mercredi 30 décembre', 'mardi 30 décembre 2025']);
  assert.deepEqual(['2026-12-31', '2026-12-30', '2026-12-25', '2027-01-01'].map(jour => ilYA(jour, MIDI)), ['aujourd’hui', 'hier', 'il y a 6 jours', 'aujourd’hui']);
});

test('trois copies au choix ; revenir se demande, dit que rien n’est perdu et que les images ne sont pas copiées', async t => {
  const p = poser(t, uneVue());
  await p.copies.montrer();
  assert.equal(p.$('copies-dit').textContent, 'Trois au plus · 9 Mo. Vos images et vos vidéos n’y sont pas.');
  leBouton(p.$('copies-gestes'), 'Revenir').click();
  const lignes = p.menu().querySelectorAll('button');
  assert.deepEqual(lignes.map(ligne => ligne.querySelector('.menu-mot').textContent), ['Avant votre retour', 'Mercredi 30 décembre', 'Jeudi 3 décembre']);
  lignes[1].click();
  await attendre();
  const question = p.corps.querySelectorAll('.question').at(-1);
  assert.match(question.textContent, /Revenir au mercredi 30 décembre \?/);
  assert.match(question.textContent, /écrit depuis est gardé/);
  assert.match(question.textContent, /une image effacée ne revient pas/);
  assert.deepEqual(p.relances, [], 'rien avant le oui');
  leBouton(question, 'Revenir').click();
  await attendre();
  assert.deepEqual(p.relances, ['b.gz']);
});

test('sans copie, « Revenir » est grisé avec sa raison ; la dernière ratée se dit', async t => {
  const p = poser(t, uneVue({ copies: [], bytes: 0 }));
  await p.copies.montrer();
  const bouton = leBouton(p.$('copies-gestes'), 'Revenir');
  assert.equal(bouton.getAttribute('aria-disabled'), 'true');
  assert.equal(p.$('copies-dit').textContent, 'Une par jour, trois au plus. Vos images et vos vidéos n’y sont pas.');
  const ratee = poser(t, uneVue({ failed: true }));
  await ratee.copies.montrer();
  assert.match(ratee.$('copies-dit').textContent, /^La dernière n’a pas pu se faire\./);
});

test('le dossier se choisit, revient avec les conversations, et son disque débranché se dit', async t => {
  const p = poser(t, uneVue());
  await p.copies.montrer();
  assert.equal(p.$('copies-dossier').textContent, 'Avec vos conversations');
  leBouton(p.$('copies-dossier-gestes'), 'Changer').click();
  await attendre();
  assert.deepEqual(p.demandes.slice(1), [['files/choose', { kind: 'directory', initialPath: '' }], ['copies/dossier', { folder: 'E:\\Copies' }]]);
  assert.equal(p.$('copies-dossier').textContent, 'E:\\Copies');
  leBouton(p.$('copies-dossier-gestes'), 'Changer').click();
  p.menu().querySelectorAll('button')[1].click();
  await attendre();
  assert.deepEqual(p.demandes.at(-1), ['copies/dossier', { folder: null }]);
  const absent = poser(t, uneVue({ folder: 'E:\\Copies', absent: true }));
  await absent.copies.montrer();
  assert.equal(absent.$('copies-dossier').textContent, 'Disque débranché : elles se font ici en attendant');
  assert.equal(absent.$('copies-dossier').dataset.tip, 'E:\\Copies', 'lequel, dans sa bulle');
  absent.copies.dites({ absent: true });
  assert.equal(absent.avis.length, 1);
});
