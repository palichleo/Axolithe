/** Un modèle pris à la main : ce que la page dit une fois, et « Annuler ». */
import assert from 'node:assert/strict';
import test from 'node:test';
import { choixDuModele } from '../public/choix-du-modele.mjs';

test('un modèle pris à la main se dit une fois, avec « Annuler », qui rend le choix d’avant', async () => {
  const demandes = [],
    avis = [];
  let relus = 0,
    reponse = { usage: 'image', said: 'Vos prochaines images : Krea 2.', before: 'moss' };
  const retenir = choixDuModele({
    api: async (chemin, corps) => (demandes.push([chemin, corps]), { json: async () => (chemin === 'capabilities/chosen' ? reponse : {}) }),
    notice: (texte, geste) => avis.push([texte, geste]),
  });
  await retenir({ verbe: 'create_image', roles: [], modele: 'krea' }, () => relus++);
  assert.deepEqual(demandes, [['capabilities/chosen', { verb: 'create_image', roles: [], model: 'krea' }]]);
  assert.deepEqual([avis.length, avis[0][0], avis[0][1].mot, relus], [1, 'Vos prochaines images : Krea 2.', 'Annuler', 1]);
  await avis[0][1].action();
  assert.deepEqual(demandes[1], ['capabilities/default', { usage: 'image', model: 'moss' }]);
  assert.equal(relus, 2);
  // C'était déjà son choix : rien à dire.
  reponse = {};
  await retenir({ verbe: 'create_image', modele: 'krea' }, () => relus++);
  assert.deepEqual([avis.length, relus], [1, 2]);
});
