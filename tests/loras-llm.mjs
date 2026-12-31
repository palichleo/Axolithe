import test from 'node:test';
import assert from 'node:assert/strict';
import { avancee, choixDUnLora, nomsDesLoras } from '../public/composants/loras.mjs';

test('Les LoRA du menu : ceux qui vont d’abord, les autres grisés avec leur raison, « Choisir un fichier » en dernier', () => {
  const fichiers = [
      { path: '/m/autre.gguf', reason: '« autre.gguf » est fait pour un autre modèle (llama).' },
      { path: '/m/style.gguf', reason: '' },
      { path: '/loras/style.gguf', reason: '' },
      { path: '/m/pris.gguf', reason: '' },
      { path: '/loras/Ton poli/adapter_model.safetensors', name: 'Ton poli', reason: '' },
      { path: '/loras/En cours/adapter_model.safetensors', name: 'En cours', reason: '' },
    ],
    choisis = [{ path: '/m/pris.gguf', strength: 1, on: true }];
  let voulue = null;
  const preparations = [{ path: '/loras/En cours/adapter_model.safetensors', name: 'En cours' }],
    lignes = choixDUnLora({ choisis, fichiers, preparations, prendre: chemin => (voulue = chemin), choisirUnFichier: () => (voulue = 'fichier') });
  assert.deepEqual(
    lignes.map(ligne => ligne && [ligne.mot, ligne.eteint ?? null]),
    [
      ['style (m)', null],
      ['style (loras)', null],
      ['Ton poli', null],
      ['autre', '« autre.gguf » est fait pour un autre modèle (llama).'],
      null,
      ['Choisir un fichier', null],
    ],
  );
  lignes[1].action();
  assert.equal(voulue, '/loras/style.gguf');
  lignes.at(-1).action();
  assert.equal(voulue, 'fichier');
  // Rien dans les dossiers : il ne reste que le fichier à choisir, sans filet au-dessus.
  assert.equal(choixDUnLora({ choisis: [], fichiers: [] }).length, 1);
});

test('Deux LoRA du même nom se distinguent par leur dossier', () => {
  const noms = nomsDesLoras([{ path: 'C:\\m\\un\\a.gguf' }, { path: 'C:\\m\\deux\\a.gguf' }, { path: 'C:\\m\\b.GGUF' }]);
  assert.deepEqual([...noms.values()], ['a (un)', 'a (deux)', 'b']);
  // Publié, il a le nom de son dossier : c'est celui d'au-dessus qui les distingue.
  const publies = nomsDesLoras(['x', 'y'].map(dossier => ({ path: `/${dossier}/Ton poli/adapter_model.safetensors`, name: 'Ton poli' })));
  assert.deepEqual([...publies.values()], ['Ton poli (x)', 'Ton poli (y)']);
});

test('Une préparation dit où elle en est, une fois qu’elle écrit', () => {
  const dit = une => avancee({ state: 'running', written: 0, total: 0, ...une });
  assert.equal(dit({}), 'Préparation…');
  assert.equal(dit({ written: 457, total: 1000 }), 'Préparation… 45 %');
  assert.equal(dit({ state: 'installing' }), 'Installation du moteur…');
});
