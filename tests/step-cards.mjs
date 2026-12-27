/**
 * Où va chaque chose d'une réponse d'Axolithe (public/chat/fil/ecrire.mjs, assistantMessage) : pour chaque passage du tour, ses mots,
 * sa note et ses créations ; sa ligne, qui dit ce qu'il fait, reste toujours la dernière.
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import { noeud } from '../public/composants/noeud.mjs';
import { maquettesDuChat } from '../public/chat/apercu/maquettes.mjs';
import { feuillesDuChat } from '../public/chat/feuille/feuilles.mjs';
import { filDuChat } from '../public/chat/fil/ecrire.mjs';
import { poserPage } from './fixtures/page.mjs';
import { lignesDe } from './fixtures/trace.mjs';

function page(t, state = { conversationId: 'c1' }) {
  const { $ } = poserPage(t),
    lues = [];
  state.maquettes = maquettesDuChat({});
  state.feuilles = feuillesDuChat({});
  const { assistantMessage, reponseDuSousAgent } = filDuChat({
    $,
    state,
    notice() {},
    // Le contenu exact d'une étape se demande au serveur, à la conversation de cette réponse.
    api: async route => {
      const [, conversation, appel] = /^history\/(.+)\/appels\/(.+)$/.exec(route);
      lues.push([conversation, appel]);
      return { json: async () => ({ nom: 'shell', arguments: '{"command":"ls"}', resultat: 'a.png' }) };
    },
  });
  return { assistantMessage, reponseDuSousAgent, messages: $('messages'), ailleurs: $('mise-de-cote'), lues };
}
const noms = article => article.children.map(enfant => enfant.className);

test('une réponse d’un seul passage : ses mots, ses créations sous eux, puis sa ligne', t => {
  const { assistantMessage, reponseDuSousAgent, messages, ailleurs } = page(t),
    vue = assistantMessage();
  assert.deepEqual(noms(vue.article), ['message-body', 'message-note', 'creations', 'reflexion']);
  assert.equal(vue.article.getAttribute('aria-label'), 'Réponse du modèle');
  assert.deepEqual(messages.children, [vue.article]);
  // Dans la page d'une conversation mise de côté ; un sous-agent répond à son nom, pour qui l'écoute.
  const autre = assistantMessage(null, { host: ailleurs }),
    sienne = reponseDuSousAgent(ailleurs, null, 'Grille');
  assert.deepEqual([ailleurs.children, sienne.article.getAttribute('aria-label')], [[autre.article, sienne.article], 'Réponse du sous-agent Grille']);
  // Une création lancée à la main n'a pas de ligne : ce qui la suit se pose au bout.
  const aLaMain = assistantMessage(null, { aLaMain: true });
  aLaMain.placer(noeud('p', { classe: 'dessous' }));
  assert.deepEqual(noms(aLaMain.article), ['message-body', 'message-note', 'creations', 'dessous']);
});

test('ce qu’une étape a fait se demande à SA conversation, même quand une autre est à l’écran', async t => {
  const state = { conversationId: 'c1' },
    { assistantMessage, ailleurs, lues } = page(t, state),
    etapes = [{ genre: 'commande', ms: 900, resume: 'ls', appel: 'a1' }],
    ouvrir = vue => {
      vue.trace.finir(etapes);
      vue.trace.ligne.click();
      lignesDe(vue.trace)[0].querySelector('button').click();
    };
  const ici = assistantMessage(),
    dehors = assistantMessage(null, { host: ailleurs, talkId: 'c2' });
  state.conversationId = 'c3';
  ouvrir(ici);
  ouvrir(dehors);
  state.vueSousAgent = { conversation: () => 's1' };
  ouvrir(assistantMessage());
  assert.deepEqual(lues, [['c1', 'a1'], ['c2', 'a1'], ['s1', 'a1']]);
});

test('(17/11) un passage qui propose a sa création sous ses propres mots, jamais au-dessus', t => {
  const { assistantMessage, messages } = page(t),
    premier = assistantMessage(),
    deuxieme = assistantMessage(premier);
  // Le premier n'a rien créé (il a lu une référence) : la place des créations passe sous les mots du deuxième.
  assert.deepEqual([deuxieme.article, deuxieme.trace, deuxieme.generations], [premier.article, premier.trace, premier.generations]);
  assert.deepEqual(noms(premier.article), ['message-body', 'message-note', 'message-body', 'message-note', 'creations', 'reflexion']);
  // Le deuxième fait une image ; le troisième en parle et propose une vidéo : sa place à lui, l'image reste où elle est.
  deuxieme.generations.append(noeud('figure', { classe: 'creation' }));
  const troisieme = assistantMessage(deuxieme),
    ordre = premier.article.children;
  assert.notEqual(troisieme.generations, deuxieme.generations);
  assert.deepEqual(ordre.slice(-4), [troisieme.body, troisieme.note, troisieme.generations, premier.trace.ligne]);
  assert.ok(ordre.indexOf(troisieme.body) > ordre.indexOf(deuxieme.generations), 'les mots qui suivent une création sont dessous');
  assert.equal(messages.children.length, 1);
});

test('la ligne d’un sous-agent se pose là où la réponse en est : sous les mots déjà écrits, au-dessus de la suite', t => {
  const { assistantMessage } = page(t),
    premier = assistantMessage(),
    ligne = noeud('div', { classe: 'sous-agent' });
  premier.placer(ligne);
  const suite = assistantMessage(premier),
    ordre = premier.article.children;
  assert.ok(ordre.indexOf(premier.body) < ordre.indexOf(ligne) && ordre.indexOf(ligne) < ordre.indexOf(suite.body));
  assert.equal(ordre.at(-1), premier.trace.ligne);
});

test('une lecture reste sous les mots de la réponse, même ceux qui viennent après elle, et la ligne sous la lecture', t => {
  const { assistantMessage } = page(t),
    premier = assistantMessage(),
    lecture = noeud('section', { classe: 'lecture' });
  premier.placerALaFin(lecture);
  const suite = assistantMessage(premier),
    note = noeud('p', { classe: 'dessous' });
  suite.placer(note);
  assert.deepEqual(premier.article.children.slice(-3), [note, lecture, premier.trace.ligne]);
});
