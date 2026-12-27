/**
 * Le modèle vous pose une à quatre questions (public/chat/demandes/questions.mjs) : une à la fois à la place de la saisie, et tout part
 * ensemble. Rien ne répond à votre place, et ce que vous écriviez ne se perd pas.
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import { demandesDuChat } from '../public/chat/demandes/demandes.mjs';
import { messagesQuiAttendent } from '../public/chat/saisie/attendre.mjs';
import { envoi } from '../public/chat/saisie/envoyer.mjs';
import { assembler } from './fixtures/axolithe.mjs';
import { attendre, poserPage } from './fixtures/page.mjs';

const TROIS = {
  kind: 'questions',
  id: 'q1',
  questions: [
    { phrase: 'Que faire des 11 doublons ?', plusieurs: false, choix: [{ mot: 'Garder le plus récent', precision: 'L’autre va dans « Doublons »' }, { mot: 'Garder les deux', precision: '' }] },
    { phrase: 'Que ranger en même temps ?', plusieurs: true, choix: [{ mot: 'Les relevés', precision: '64 fichiers' }, { mot: 'Les contrats', precision: '' }, { mot: 'Les garanties', precision: '' }] },
    { phrase: 'Où mettre les autres ?', plusieurs: false, choix: [{ mot: 'Dans « À trier »', precision: '' }, { mot: 'Où elles sont', precision: '' }] },
  ],
};
const UNE = { kind: 'questions', id: 'q2', questions: [TROIS.questions[0]] };
/** La coche se pose, puis la question suivante vient. */
const suivante = () => attendre(300);

function laPage(t, { refus = null, ecran = () => 'c1' } = {}) {
  const page = poserPage(t),
    faire = (balise, traits = {}) => Object.assign(document.createElement(balise), traits),
    [racine, zone, ou, cadre, joints, texte] = [faire('div'), faire('main'), faire('div'), faire('form'), faire('div', { className: 'attachments' }), faire('textarea')],
    envoyes = [],
    annonces = [],
    dits = [],
    bulles = [];
  zone.append(racine);
  joints.append(faire('div', { className: 'attachment' }));
  cadre.append(joints, texte);
  ou.append(cadre);
  page.corps.append(zone, ou);
  const demandes = demandesDuChat({
    racine,
    zone,
    ou,
    saisie: { cadre, texte },
    montree: talkId => talkId === ecran(),
    repondre: async () => {},
    repondreAuxQuestions: async (...dit) => {
      envoyes.push(dit);
      if (refus) throw new Error(refus);
    },
    notice: dit => dits.push(dit),
    quandChange: (bloc, tenait) => {
      annonces.push(bloc?.nom ?? null);
      if (tenait) (bloc?.element ?? texte).focus();
    },
  });
  const question = () => cadre.querySelector('.interroge'),
    lignes = () => question().querySelectorAll('.interroge-reponse');
  return {
    racine, cadre, texte, joints, demandes, envoyes, annonces, dits, bulles, question, lignes,
    bouton: () => demandes.question().bouton(),
    poser: demande => demandes.accord({ tourId: 't1', talkId: 'c1', demande, placer: bulle => (bulles.push(bulle), zone.append(bulle)) }),
    vue: () => page.passer(800),
    phrase: () => question().querySelector('.interroge-phrase').textContent,
    cochees: () => lignes().filter(une => une.getAttribute('aria-pressed') === 'true').map(une => une.querySelector('.interroge-mot').textContent),
    pas: () => question().querySelectorAll('.interroge-pas button'),
    taper(key) {
      const evenement = document.activeElement.dire('keydown', { key });
      if (evenement.defaultPrevented) return;
      const ici = document.activeElement;
      if (key.length === 1 && ici.balise === 'textarea') {
        ici.value += key;
        ici.dire('input');
      } else if (key === 'Enter' && ici === texte) demandes.question().envoyer();
      else if (key === 'Enter' && ici.balise === 'button') ici.click();
    },
    ecrire(mots) {
      texte.focus();
      texte.value = mots;
      texte.dire('input');
    },
  };
}

test('trois questions, une à la fois : un choix simple passe seul, plusieurs choix attendent le bouton, tout part ensemble', async t => {
  const page = laPage(t);
  page.poser(TROIS);
  page.vue();
  assert.deepEqual([page.phrase(), page.question().querySelector('.interroge-compte').textContent, page.racine.hidden], ['Que faire des 11 doublons ?', '1 sur 3', true]);
  assert.equal(page.lignes()[0].textContent, 'Garder le plus récentL’autre va dans « Doublons »1');
  assert.deepEqual([page.question().querySelector('[data-visee]'), page.cochees()], [null, []], 'rien n’est choisi au départ');
  assert.deepEqual(page.bouton(), { suivante: true, grise: true, nom: 'Question suivante', bulle: 'Choisissez une réponse, ou écrivez la vôtre' });

  page.lignes()[1].click();
  // Un second clic pendant que la coche se pose ne change rien.
  page.lignes()[0].click();
  assert.deepEqual([page.cochees(), page.phrase()], [['Garder les deux'], 'Que faire des 11 doublons ?']);
  await suivante();
  assert.equal(page.phrase(), 'Que ranger en même temps ?Plusieurs choix possibles');
  assert.equal(page.bouton().bulle, 'Cochez au moins une réponse');
  for (const rang of [2, 1, 0, 1]) page.lignes()[rang].click();
  await suivante();
  assert.deepEqual([page.cochees(), page.phrase().slice(0, 10)], [['Les relevés', 'Les garanties'], 'Que ranger'], 'elle attend le bouton');
  assert.deepEqual(page.bouton(), { suivante: true, grise: false, nom: 'Question suivante', bulle: 'Question suivante' });
  assert.deepEqual(page.envoyes, []);
  page.demandes.question().envoyer();

  // La dernière : le bouton envoie, il ne mène plus nulle part.
  assert.deepEqual([page.phrase(), page.bouton().suivante, page.bouton().nom], ['Où mettre les autres ?', false, 'Envoyer la réponse']);
  page.lignes()[0].click();
  await suivante();
  assert.deepEqual(page.envoyes, [['t1', 'q1', [{ choix: [1], ecrit: '' }, { choix: [2, 0], ecrit: '' }, { choix: [0], ecrit: '' }]]]);
  assert.equal(page.question().getAttribute('aria-busy'), 'true');
  // Chacune est dite à voix haute quand elle vient.
  assert.deepEqual(page.annonces.filter((nom, rang) => nom !== page.annonces[rang - 1]), TROIS.questions.map(une => une.phrase));
  // Vos réponses, à droite dans le fil.
  assert.deepEqual(page.bulles.map(bulle => bulle.querySelectorAll('p').map(p => p.textContent)), [['Que faire des 11 doublons ?', 'Garder les deux', 'Que ranger en même temps ?', 'Les relevés · Les garanties', 'Où mettre les autres ?', 'Dans « À trier »']]);
  page.poser(null);
  assert.equal(page.question(), null);
});

test('un trait par question y ramène : la réponse déjà donnée porte sa coche, et se change', async t => {
  const page = laPage(t);
  page.poser(TROIS);
  page.vue();
  page.lignes()[0].click();
  await suivante();
  assert.deepEqual(page.pas().map(un => un.getAttribute('aria-label')), ['1 sur 3 : Garder le plus récent', '2 sur 3 : Que ranger en même temps ?', '3 sur 3 : Où mettre les autres ?']);
  assert.deepEqual(page.pas().map(un => [un.getAttribute('aria-current'), un.hasAttribute('data-faite')]), [[null, true], ['step', false], [null, false]]);
  // Sauter à la dernière et y répondre ramène à celle qui manque, au lieu d'envoyer.
  page.pas()[2].click();
  page.lignes()[1].click();
  await suivante();
  assert.deepEqual([page.phrase().slice(0, 10), page.envoyes.length], ['Que ranger', 0]);
  page.pas()[0].click();
  assert.deepEqual([page.cochees(), page.bouton().grise], [['Garder le plus récent'], false]);
  page.lignes()[1].click();
  assert.deepEqual(page.cochees(), ['Garder les deux'], 'une seule');
  await suivante();
  assert.equal(page.phrase().slice(0, 10), 'Que ranger');
});

test('ce que vous écriviez reste dans la case ; un choix ne l’envoie pas, et il est encore dans la saisie après', async t => {
  const page = laPage(t);
  page.texte.focus();
  page.texte.value = 'Et le logo';
  page.poser(UNE);
  assert.deepEqual([document.activeElement === page.texte, page.cadre.dataset.question, page.joints.parentElement === page.cadre], [true, 'mots', true]);
  // Elle vient d'arriver : ni une touche ni un clic n'y répondent.
  page.lignes()[0].click();
  page.taper('1');
  assert.deepEqual([page.cochees(), page.texte.value], [[], 'Et le logo1']);
  page.vue();
  assert.equal(page.question().querySelector('.interroge-pas'), null, 'une seule question : pas de traits');
  page.lignes()[0].click();
  await suivante();
  assert.deepEqual(page.envoyes, [['t1', 'q2', [{ choix: [0], ecrit: '' }]]]);
  page.poser(null);
  assert.deepEqual([page.texte.value, page.question(), page.cadre.dataset.question, page.joints.children.length], ['Et le logo1', null, undefined, 1]);
});

test('répondre avec vos mots : seuls, à la place d’un choix simple ; avec ce qui est coché, quand plusieurs vont', async t => {
  const page = laPage(t);
  page.poser(TROIS);
  page.vue();
  page.ecrire('Ne garder que ceux de 2026');
  assert.deepEqual([page.bouton().grise, page.bouton().suivante], [false, true]);
  page.taper('Enter');
  assert.deepEqual([page.phrase().slice(0, 10), page.texte.value, document.activeElement === page.texte], ['Que ranger', '', true], 'on continue d’écrire');
  page.lignes()[1].click();
  page.ecrire('Et les devis');
  page.taper('Enter');
  // Revenir : vos mots sont de nouveau dans la case ; repartir ne les y laisse pas.
  page.pas()[0].click();
  assert.deepEqual([page.texte.value, page.pas()[0].getAttribute('aria-label')], ['Ne garder que ceux de 2026', '1 sur 3 : Ne garder que ceux de 2026']);
  page.pas()[2].click();
  assert.equal(page.texte.value, '');
  // Un choix prend la place des mots d'avant.
  page.pas()[0].click();
  page.lignes()[0].click();
  await suivante();
  assert.deepEqual([page.phrase(), page.texte.value], ['Où mettre les autres ?', '']);
  page.ecrire('Au même endroit');
  page.taper('Enter');
  await attendre();
  assert.deepEqual(page.envoyes[0][2], [{ choix: [0], ecrit: '' }, { choix: [1], ecrit: 'Et les devis' }, { choix: [], ecrit: 'Au même endroit' }]);
});

test('au clavier : un chiffre choisit ou coche, Entrée passe à la suivante, une lettre va dans la case, Échap n’y répond jamais', async t => {
  const page = laPage(t);
  page.poser(TROIS);
  page.vue();
  page.question().focus();
  page.taper('Enter');
  page.taper('Escape');
  assert.deepEqual([page.phrase(), page.cochees()], ['Que faire des 11 doublons ?', []]);
  page.taper('2');
  assert.deepEqual(page.cochees(), ['Garder les deux']);
  await suivante();
  assert.equal(document.activeElement, page.question(), 'le clavier suit la question');
  for (const touche of ['1', '3', '3', '2']) page.taper(touche);
  assert.deepEqual(page.cochees(), ['Les relevés', 'Les contrats']);
  page.taper('Enter');
  assert.equal(page.phrase(), 'Où mettre les autres ?');
  page.taper('A');
  page.taper('2');
  assert.deepEqual([page.texte.value, document.activeElement === page.texte, page.cochees()], ['A2', true, []], 'un chiffre tapé dans un texte reste un chiffre');
  page.taper('Escape');
  assert.deepEqual([document.activeElement === page.question(), page.texte.value, page.envoyes.length], [true, 'A2', 0]);
});

test('refusées par le serveur : c’est dit, la bulle s’en va, tout est encore là pour renvoyer', async t => {
  const page = laPage(t, { refus: 'Axolithe ne répond pas.' });
  page.poser(UNE);
  page.vue();
  page.ecrire('Les deux');
  page.taper('Enter');
  await attendre();
  assert.deepEqual([page.dits, page.bulles[0].isConnected, page.question().getAttribute('aria-busy'), page.bouton().grise], [['Axolithe ne répond pas.'], false, 'false', false]);
  page.demandes.question().envoyer();
  await attendre();
  assert.deepEqual(page.envoyes.map(([, , dites]) => dites), [[{ choix: [], ecrit: 'Les deux' }], [{ choix: [], ecrit: 'Les deux' }]]);
});

test('redites, elles ne recommencent pas ; une autre conversation, puis retour : la question et ses réponses sont là', async t => {
  let ecran = 'c1';
  const page = laPage(t, { ecran: () => ecran });
  page.poser(TROIS);
  page.vue();
  page.lignes()[0].click();
  await suivante();
  page.lignes()[1].click();
  page.poser({ ...TROIS });
  assert.deepEqual(page.cochees(), ['Les contrats']);
  ecran = 'c2';
  page.demandes.suivre();
  assert.equal(page.question(), null);
  ecran = 'c1';
  page.demandes.suivre();
  assert.deepEqual([page.phrase().slice(0, 10), page.cochees()], ['Que ranger', ['Les contrats']]);
  // Répondues ailleurs, puis le tour demande une autorisation : la question a laissé sa place.
  page.poser({ kind: 'accord', id: 'a1', outil: 'shell', genre: 'commande', raison: 'commande', detail: 'npm test' });
  assert.deepEqual([page.question(), page.racine.hidden], [null, false]);
});

test('la réponse redessinée pendant l’attente (Axolithe relancé) : votre bulle va dans celle qui se voit', async t => {
  const page = laPage(t),
    [avant, apres] = [[], []];
  for (const la of [avant, apres]) page.demandes.accord({ tourId: 't1', talkId: 'c1', demande: UNE, placer: bulle => la.push(bulle) });
  page.vue();
  page.lignes()[0].click();
  await suivante();
  assert.deepEqual([avant.length, apres.length], [0, 1]);
});

test('un sous-agent demande : son nom est dit, et ses réponses restent dans sa conversation', async t => {
  const page = laPage(t);
  page.poser({ ...UNE, qui: 'Trier les factures' });
  page.vue();
  assert.equal(page.question().querySelector('.interroge-precision').textContent, 'Demandé par « Trier les factures »');
  page.lignes()[0].click();
  await suivante();
  assert.deepEqual([page.envoyes.length, page.bulles.length], [1, 0]);
});

test('le bouton de la saisie répond aux questions ; Entrée tapée quand elles arrivent envoie encore le message', async () => {
  const essai = async entend => {
    const fait = [],
      prompt = { value: 'Finis 2025', focus() {} },
      question = { saisie: { mots: true }, entend: () => entend, envoyer: () => fait.push('réponse') },
      tour = { atServer: true, controller: new AbortController() },
      state = { demarree: true, conversationId: 'A', view: 'chat', images: [], videos: [], demandes: { enCours: () => ({ demande: { kind: 'questions' } }), question: () => question }, arrivees: { ajouter: () => fait.push('attend') } },
      contexte = {
        state,
        $: id => ({ prompt, send: { disabled: true } })[id],
        turnOf: () => tour,
        holderOf: () => state,
        answering: () => true,
        updateControls() {},
        notice() {},
        api: async () => ({ json: async () => ({ enAttente: { id: 7 } }) }),
      };
    assembler(contexte, messagesQuiAttendent, envoi);
    await contexte.sendMessage({ preventDefault() {} });
    await attendre();
    return fait;
  };
  assert.deepEqual([await essai(true), await essai(false)], [['réponse'], ['attend']]);
});
