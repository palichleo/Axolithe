/** Les extensions et les skills dans les Paramètres : leurs mots, leurs deux lignes, et les gestes de leur page. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { clesDites, etatDit, extensionsDites, illisiblesDits, skillsDits } from '../public/extensions/mots.mjs';
import { extensionsDeLaPage } from '../public/extensions/page.mjs';
import { attendre, leBouton, poserPage } from './fixtures/page.mjs';

const agenda = (plus = {}) => ({ id: 'a', nom: 'agenda', lance: 'npx -y agenda-mcp', variables: ['CLE'], entetes: null, requete: false, empreinte: 'e1', acceptee: true, allumee: true, ouverte: false, erreur: null, sortie: '', outils: [{ nom: 'list_events' }, { nom: 'create_event' }], ...plus });

test('où en est une extension, et ce que sa ligne compte', () => {
  assert.equal(etatDit(agenda()), '2 outils');
  assert.equal(etatDit(agenda({ acceptee: false, erreur: 'x' })), 'Lisez ce qu’elle lance, puis autorisez-la.');
  assert.equal(etatDit(agenda({ allumee: false, erreur: 'x' })), 'Éteinte');
  assert.equal(etatDit(agenda({ erreur: 'Elle ne répond pas.' })), 'Elle ne répond pas.');
  assert.equal(clesDites(agenda({ entetes: ['Authorization'], requete: true })), 'Au coffre, valeurs cachées : CLE, Authorization, la fin de l’adresse');
  assert.equal(clesDites(agenda({ variables: [] })), '');
  assert.equal(extensionsDites([]), 'Aucune');
  assert.equal(extensionsDites([agenda(), agenda({ acceptee: false }), agenda({ allumee: false })]), '1 · 1 à autoriser · 1 éteinte');
  const skills = { skills: [{ allume: true }, { allume: false }], illisibles: [{ nom: 'b', dit: 'Il ne se lit pas.' }] };
  assert.equal(skillsDits(skills), '1 · 1 illisible');
  assert.equal(illisiblesDits(skills), 'b : Il ne se lit pas.');
  assert.equal(skillsDits({ skills: [], illisibles: [] }), 'Aucun');
});

function page(t, reponses) {
  const { $ } = poserPage(t),
    appels = [],
    avis = [];
  const { extensionsUI } = extensionsDeLaPage({
    $,
    notice: texte => avis.push(texte),
    api: async (route, corps) => {
      appels.push(corps ? [route, corps] : [route]);
      const rendu = reponses[route];
      if (rendu instanceof Error) throw rendu;
      return Response.json(rendu ?? { extensions: [], skills: [], illisibles: [] });
    },
  });
  return { $, appels, avis, extensionsUI };
}

test('rien n’est lu tant que rien n’est montré ; « Autoriser » dit ce qui a été montré', async t => {
  const reponses = { extensions: { extensions: [agenda({ acceptee: false, allumee: false, outils: [] })] }, 'extensions/a/autoriser': { extensions: [agenda()] } },
    p = page(t, reponses);
  assert.deepEqual(p.appels, []);
  await p.extensionsUI.montree('memoire');
  assert.deepEqual(p.appels, []);
  await p.extensionsUI.montree('extensions');
  assert.equal(p.$('extensions-compte').textContent, '1 à autoriser');
  const liste = p.$('extensions-liste');
  assert.match(liste.textContent, /npx -y agenda-mcp/);
  assert.match(liste.textContent, /Au coffre, valeurs cachées : CLE/);
  leBouton(liste, 'Autoriser').onclick();
  await attendre();
  await attendre();
  assert.deepEqual(p.appels.at(-1), ['extensions/a/autoriser', { empreinte: 'e1' }]);
  assert.match(liste.textContent, /2 outils/);
  assert.equal(leBouton(liste, 'Autoriser'), undefined);
});

test('d’où elle est lancée se lit avec la commande : « ./lancer » n’est rien sans son dossier', async t => {
  const p = page(t, { extensions: { extensions: [agenda({ acceptee: false, lance: './lancer', dossier: '\\\\ailleurs\\partage\u202e' })] } });
  await p.extensionsUI.montree('extensions');
  assert.match(p.$('extensions-liste').textContent, /\.\/lancerDans le dossier \\\\ailleurs\\partage‹U\+202E›/);
  // Ce qui n'est pas mis au coffre est dit avant de coller.
  assert.match(p.$('extensions-dit').textContent, /dans sa commande ou son adresse/);
});

test('coller : le texte part, puis s’efface de l’écran ; refusé, il reste et la raison se dit', async t => {
  const reponses = { 'extensions/ajouter': new Error('Ce texte n’est pas un JSON : fin') },
    p = page(t, reponses),
    champ = p.$('extensions-texte');
  p.$('extensions-ajouter').onclick();
  await attendre();
  assert.deepEqual(p.appels, [], 'rien à envoyer');
  champ.value = ' {"cle": "secrète"} ';
  p.$('extensions-ajouter').onclick();
  await attendre();
  await attendre();
  assert.deepEqual([champ.value, p.$('extensions-dit').textContent], [' {"cle": "secrète"} ', 'Ce texte n’est pas un JSON : fin']);
  reponses['extensions/ajouter'] = { extensions: [agenda()], refusees: [{ nom: 'autre', dit: 'Il manque sa commande ou son adresse.' }] };
  p.$('extensions-ajouter').onclick();
  await attendre();
  await attendre();
  assert.deepEqual(p.appels.at(-1), ['extensions/ajouter', { texte: '{"cle": "secrète"}' }]);
  assert.equal(champ.value, '');
  assert.equal(p.$('extensions-dit').textContent, 'autre : Il manque sa commande ou son adresse.');
  assert.deepEqual(p.avis, [], 'l’avis de la page est sous les Paramètres');
});
