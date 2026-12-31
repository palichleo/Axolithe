import assert from 'node:assert/strict';
import test from 'node:test';
import { suivreLaCarteRendue } from '../public/chat/carte-rendue.mjs';
import { reglerLaCarteRendue } from '../public/parametres/carte-rendue.mjs';

const phrase = 'La carte est rendue.';

test('la carte rendue se dit une fois, et la première lettre rouvre le modèle', () => {
  let montre = '',
    ouvertures = 0;
  const dits = [];
  const carte = suivreLaCarteRendue({
    dire: texte => {
      montre = texte;
      dits.push(texte);
    },
    montre: () => montre,
    ouvrir: async () => {
      ouvertures++;
      throw new Error('refusé');
    },
  });
  // Arrêté par l'utilisateur, ou ouvert : écrire n'ouvre rien.
  carte.suivre({ state: 'stopped', cardGiven: null });
  carte.ecrit();
  assert.deepEqual([dits, ouvertures], [[], 0]);
  carte.suivre({ cardGiven: phrase });
  carte.suivre({ cardGiven: phrase });
  assert.deepEqual(dits, [phrase]);
  carte.ecrit();
  carte.ecrit();
  assert.equal(ouvertures, 1);
  // Il revient : l'avis s'en va, sauf si un autre l'a remplacé.
  carte.suivre({ cardGiven: null });
  assert.equal(montre, '');
  carte.suivre({ cardGiven: phrase });
  montre = 'Un autre avis.';
  carte.suivre({});
  assert.equal(montre, 'Un autre avis.');
});

test('le réglage montre ce que le serveur garde, et se grise où rien ne se lit', async () => {
  const bascule = {},
    state = {};
  let accepte = true;
  const reglage = reglerLaCarteRendue({
    bascule,
    state,
    changer: async patch => {
      if (accepte) Object.assign(state, patch);
    },
  });
  reglage.montrer(true);
  assert.deepEqual([bascule.checked, bascule.disabled], [true, false]);
  bascule.checked = false;
  await bascule.onchange();
  assert.deepEqual([bascule.checked, state.yieldCard], [false, false]);
  accepte = false;
  bascule.checked = true;
  await bascule.onchange();
  assert.equal(bascule.checked, false, 'refusé, il revient à ce qui est gardé');
  reglage.montrer(null);
  assert.deepEqual([bascule.checked, bascule.disabled], [false, true]);
  assert.ok(bascule.title);
});
