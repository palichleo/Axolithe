/** Les notes d'une maquette : ce qui est cru du cadre, leurs pastilles, et la saisie du chat qui les emporte. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { motDesNotes, notesDansLaSaisie, notesDites } from '../public/chat/saisie/notes.mjs';
import { dicteeDuChat } from '../public/chat/saisie/dicter.mjs';
import { endroitLu, notesDeLaMaquette, pastillesDe, placeDeLaPastille } from '../public/prises/maquette-notes.mjs';
import { portDeLaMaquette } from '../public/prises/maquette-port.mjs';
import { poserPage } from './fixtures/page.mjs';

const ecran = { largeur: 390, hauteur: 844 };

test('de ce que dit le cadre d’un endroit, seuls les champs attendus sont crus', () => {
  const endroit = { place: 12, balise: 'h1', texte: 'Chez Lucie', x: 0.5, y: 0.25, autre: 1 };
  assert.deepEqual(endroitLu(endroit), { place: 12, balise: 'h1', texte: 'Chez Lucie', x: 0.5, y: 0.25 });
  assert.deepEqual(endroitLu({ ...endroit, x: 2, texte: 7 }), { place: 12, balise: 'h1', texte: '' });
  for (const faux of [null, { ...endroit, place: -1 }, { ...endroit, place: '1' }, { ...endroit, balise: '<b>' }, { ...endroit, balise: '' }])
    assert.equal(endroitLu(faux), null, JSON.stringify(faux));
});

test('les pastilles au coin de ce qu’elles visent, côte à côte au même coin, jamais hors de la maquette', () => {
  assert.deepEqual(placeDeLaPastille({ x: 100, y: 200, l: 50, h: 20 }, 0.5, ecran, 0), { x: 40, y: 90 });
  assert.deepEqual(placeDeLaPastille({ x: 0, y: 0, l: 50, h: 20 }, 1, ecran, 0), { x: 0, y: 0 });
  assert.deepEqual(placeDeLaPastille({ x: 389, y: 900, l: 1, h: 1 }, 1, ecran, 3), { x: 370, y: 824 });
  const notes = [{ id: 1 }, { id: 2 }, { id: 3 }],
    rects = new Map([[1, { x: 100, y: 100 }], [3, { x: 100.2, y: 100 }]]),
    posees = pastillesDe(notes, rects, 1, ecran);
  // Chaque note garde son numéro ; sans endroit à l'écran, elle n'a pas de pastille.
  assert.deepEqual(posees.map(({ numero, x, y }) => [numero, x, y]), [[1, 90, 90], [3, 112, 90]]);
});

/** Une page avec les notes d'une version, et la saisie. */
function vue(t, notes) {
  const { corps: zone } = poserPage(t),
    port = portDeLaMaquette(),
    dits = [],
    proposees = [];
  port.dire = message => dits.push(message);
  const versions = {
    notes: async (conversation, numero) => ({ nom: 'a.html', version: numero, notes }),
    async annoter(conversation, numero, corps) {
      dits.push(corps);
      return { nom: 'a.html', version: corps.reporter ?? numero, notes };
    },
  };
  const controleur = notesDeLaMaquette({
    zone,
    port,
    versions,
    echelle: () => 1,
    ecran: () => ecran,
    page: () => '',
    saisie: { proposer: (conversation, ce) => proposees.push(ce) },
    enRetouche: () => false,
    notice: () => {},
  });
  return { controleur, dits, proposees };
}
const record = plus => ({ id: 'maquette-1', conversationId: 'c', maquette: { numero: 1, version: 1, nom: 'a.html', notes: 2, ...plus } });
const deux = [
  { id: 1, place: 0, texte: 'Un', mots: 'plus grand', balise: 'h1', ligne: 1, envoyee: true },
  { id: 2, place: 9, texte: 'Deux', mots: 'en vert', balise: 'p', ligne: 2 },
];

test('une version annotée demande à suivre ses endroits ; close une retouche, ce qui attend va à la saisie', async t => {
  const { controleur, dits, proposees } = vue(t, deux);
  await controleur.montrer(record());
  assert.deepEqual(dits.at(-1), { quoi: 'suivre', liste: [{ id: 1, place: 0, texte: 'Un' }, { id: 2, place: 9, texte: 'Deux' }] });
  await controleur.reporter(record(), 4);
  assert.deepEqual(dits.at(-1), { reporter: 4 });
  // Seules celles qui ne sont pas parties.
  assert.deepEqual(proposees.at(-1), { numero: 4, version: 4, nom: 'a.html', liste: [deux[1]] });
  // Sans aucune note sur la version, rien n'est demandé.
  const avant = dits.length;
  await controleur.reporter(record({ numero: 7, notes: 0 }), 8);
  assert.equal(dits.length, avant);
});

test('une note tapée au moment de quitter la retouche part d’abord, puis va à la saisie', async t => {
  const { corps: zone } = poserPage(t),
    gestes = new Map(),
    faits = [],
    proposees = [];
  let lues = [],
    rendre;
  const versions = {
    notes: async () => ({ nom: 'a.html', version: 1, notes: lues }),
    async annoter(conversation, numero, corps) {
      faits.push(Object.keys(corps)[0]);
      if (corps.ajouter) {
        await new Promise(fini => (rendre = fini));
        lues = [deux[1]];
      }
      return { nom: 'a.html', version: corps.reporter ?? numero, notes: lues };
    },
  };
  const controleur = notesDeLaMaquette({
    zone,
    port: { sur: (quoi, geste) => gestes.set(quoi, geste), dire: () => {} },
    versions,
    echelle: () => 1,
    ecran: () => ecran,
    page: () => '',
    saisie: { proposer: (conversation, ce) => proposees.push(ce) },
    enRetouche: () => true,
    notice: () => {},
  });
  await controleur.montrer(record({ notes: 0 }));
  gestes.get('ici')({ endroit: { place: 9, balise: 'p', texte: 'Deux' }, rect: { x: 1, y: 1, l: 10, h: 10 } });
  zone.querySelector('.maquette-note-saisie').value = 'en vert';
  // La vue se ferme (le champ est gardé), et la retouche se clôt aussitôt.
  controleur.fermer();
  const clos = controleur.reporter(record({ notes: 0 }), 2);
  await new Promise(fini => setTimeout(fini, 0));
  assert.deepEqual(faits, ['ajouter']);
  rendre();
  await clos;
  assert.deepEqual(faits, ['ajouter', 'reporter']);
  assert.deepEqual(proposees.at(-1), { numero: 2, version: 2, nom: 'a.html', liste: [deux[1]] });
});

test('la saisie porte les notes de sa conversation : retirées, parties, revenues', () => {
  const state = { conversationId: 'c' },
    vues = [],
    { notesJointes } = notesDansLaSaisie({ state, renderAttachments: () => vues.push('pieces'), updateControls: () => vues.push('envoi') });
  const notes = { numero: 1, version: 1, nom: 'boulangerie.html', liste: [deux[0], deux[1], deux[1]] };
  assert.equal(motDesNotes(notes), '3 notes sur boulangerie.html');
  assert.equal(motDesNotes({ ...notes, liste: [deux[0]] }), '1 note sur boulangerie.html');
  notesJointes.proposer('c', notes);
  assert.deepEqual([notesJointes.joint(), vues], [true, ['pieces', 'envoi']]);
  state.conversationId = 'autre';
  assert.equal(notesJointes.joint(), false);
  state.conversationId = 'c';
  // Parties, puis revenues parce que le message n'est pas parti.
  assert.equal(notesJointes.prendre(), notes);
  assert.equal(notesJointes.joint(), false);
  notesJointes.reprendre('c', notes);
  assert.equal(notesJointes.joint(), true);
  // Plus rien qui attende sur cette version : plus rien dans la saisie.
  notesJointes.proposer('c', { ...notes, liste: [] });
  assert.equal(notesJointes.joint(), false);
});

test('dictée envoyée d’une autre conversation : les notes de la sienne partent avec, et reviennent si elle ne part pas', async () => {
  const state = { conversationId: 'b', historyItems: [{ id: 'a', projectId: 'p' }], saveHistory: true, thinking: 'normal' },
    partis = [],
    remis = [];
  let refuse = false;
  const axolithe = {
    state,
    renderAttachments: () => {},
    updateControls: () => {},
    asideOf: () => null,
    draftLeft: () => null,
    holderOf: () => ({}),
    storeAttachments: async images => images,
    remettreDansLaSaisie: (id, envoi) => remis.push([id, envoi.notes]),
    notice: () => {},
    api: async (chemin, corps) => {
      if (refuse) throw new Error('refusé');
      partis.push(corps.message.notes);
      return { json: async () => ({}) };
    },
  };
  Object.assign(axolithe, notesDansLaSaisie(axolithe));
  const { dictatedAway } = dicteeDuChat(axolithe),
    notes = { numero: 1, version: 1, nom: 'a.html', liste: [deux[0]] };
  const partir = async () => {
    axolithe.notesJointes.proposer('a', notes);
    assert.equal(dictatedAway('a', 'plus grand', texte => texte), true);
    await new Promise(fini => setTimeout(fini, 20));
  };
  await partir();
  assert.deepEqual([partis, remis], [[notes], []]);
  refuse = true;
  await partir();
  assert.deepEqual(remis, [['a', notes]]);
});

test('la bulle dit les notes, courtes', t => {
  poserPage(t);
  const element = notesDites({ nom: 'a.html', liste: deux });
  assert.deepEqual(
    element.querySelectorAll('li').map(li => li.textContent),
    ['h1 « Un » : plus grand', 'p « Deux » : en vert'],
  );
});
