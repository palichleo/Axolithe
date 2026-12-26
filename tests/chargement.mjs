/** « Charge Qwen 3 · 35 % » : où il en est, ce que le moteur dit, et le contexte plus petit qu'il propose (public/chat/chargement.mjs). */
import assert from 'node:assert/strict';
import test from 'node:test';
import { chargementDuModele } from '../public/chat/chargement.mjs';
import { poserPage } from './fixtures/page.mjs';

/** Une réponse qui attend son modèle : `dire(statut)` est ce que le serveur en dit une seconde plus tard. */
function attente(t, { accepter = async () => true, ...options } = {}) {
  poserPage(t);
  let battre = null,
    statut = { state: 'loading' };
  const dits = [],
    acceptes = [],
    body = document.createElement('div');
  const ligne = chargementDuModele({
    view: { trace: { charge: dit => dits.push(dit) }, body },
    nom: () => 'Qwen 3',
    etat: () => statut,
    accepter: contexte => {
      acceptes.push(contexte);
      return accepter(contexte);
    },
    every: faire => {
      battre = faire;
      return () => (battre = null);
    },
    ...options,
  });
  return {
    ligne,
    body,
    acceptes,
    dit: () => dits.at(-1),
    texte: () => body.querySelector('.message-waiting')?.querySelector('span').textContent,
    bouton: () => body.querySelector('button'),
    dire(suivant) {
      statut = { state: 'loading', ...suivant };
      battre?.();
    },
    bat: () => Boolean(battre),
  };
}

test('la ligne dit lequel et où il en est, sa bulle ce qui se passe ; ce que le moteur dit de lui se lit au-dessus', t => {
  const r = attente(t, { attente: 'Les prises sont prêtes.' });
  r.ligne.show();
  // Rien d'autre à dire : la ligne est à la place de la réponse, seule.
  assert.deepEqual([r.dit(), r.body.children.length], [{ nom: 'Qwen 3', part: null, aide: 'Les prises sont prêtes.' }, 0]);
  r.dire({ progress: 35, notice: 'Ce modèle sera lent.' });
  assert.deepEqual([r.dit(), r.texte(), r.bouton()], [{ nom: 'Qwen 3', part: 0.35, aide: 'Les prises sont prêtes.' }, 'Ce modèle sera lent.', null]);
  r.dire({ progress: 40 });
  assert.equal(r.body.children.length, 0);
  r.dire({ progress: 45, notice: 'Ce modèle sera lent.' });
  r.ligne.stop();
  assert.deepEqual([r.dit(), r.body.children.length, r.bat()], [null, 0, false]);
});

test('un contexte plus petit est proposé d’un bouton, que seul un clic accepte', async t => {
  const r = attente(t);
  r.ligne.show();
  r.dire({ notice: 'Plus lent ainsi.', suggestedContext: 131072 });
  const bouton = r.bouton();
  assert.equal(bouton.textContent, 'Passer à 128 k');
  // Le même bouton d'une seconde à l'autre : un clic en cours n'est pas perdu.
  r.dire({ notice: 'Plus lent ainsi.', suggestedContext: 131072 });
  assert.equal(r.bouton(), bouton);
  assert.deepEqual(r.acceptes, []);
  bouton.onclick();
  bouton.onclick();
  await null;
  assert.deepEqual([r.acceptes, bouton.getAttribute('aria-disabled')], [[131072], 'true']);
  // Rouvert avec lui : plus rien à proposer.
  r.dire({ notice: '' });
  assert.equal(r.bouton(), null);
});

test('refusé par le serveur, il se clique de nouveau', async t => {
  const r = attente(t, { accepter: async () => false });
  r.ligne.show();
  r.dire({ suggestedContext: 65536 });
  r.bouton().onclick();
  await new Promise(fini => setTimeout(fini));
  assert.equal(r.bouton().getAttribute('aria-disabled'), null);
});
