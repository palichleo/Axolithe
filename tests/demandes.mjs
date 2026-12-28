/** Ce qu'Axolithe vous demande, au bout du fil, et ses questions, à la place de la saisie (public/chat/demandes/). */
import assert from 'node:assert/strict';
import test from 'node:test';
import { demandesDAccord, ecritDe, objetDe, phraseDe, quiDemande, titreDe } from '../public/chat/demandes/accords.mjs';
import { blocDeDemande } from '../public/chat/demandes/bloc.mjs';
import { blocageDit, blocDuBlocage } from '../public/chat/demandes/blocage.mjs';
import { demandesDuChat } from '../public/chat/demandes/demandes.mjs';
import { fileDesDemandes } from '../public/chat/demandes/file.mjs';
import { blocDesRemarques, blocDuChoix } from '../public/chat/demandes/prises.mjs';
import { saisieDesQuestions } from '../public/chat/demandes/saisie.mjs';
import { attendre, leBouton, poserPage } from './fixtures/page.mjs';

const COMMANDE = { kind: 'accord', id: 'q1', outil: 'shell', genre: 'commande', lieu: 'dedans', raison: 'commande', detail: 'npm test', unique: false, fournisseur: 'local' };
const DEHORS = { ...COMMANDE, id: 'q2', outil: 'write', genre: 'ecriture', lieu: 'dehors', raison: 'dehors', detail: 'F:\\Documents\\notes.md' };

const mots = zone => [...zone.querySelectorAll('.bouton')].map(bouton => bouton.textContent);
const lignes = zone => [...zone.querySelector('.demande-objet').children].map(ligne => ligne.textContent);
const dit = (zone, classe) => zone.querySelector('.' + classe)?.textContent ?? '';
/** Les réponses d'une question, et celle dont c'est le mot. */
const reponses = zone => zone.querySelectorAll('.interroge-mot').map(mot => mot.textContent);
const laReponse = (zone, mot) => zone.querySelectorAll('.interroge-reponse').find(une => dit(une, 'interroge-mot') === mot);

/** La saisie, où une question prend place ; sa case dedans. */
function laSaisie(page) {
  const cadre = document.createElement('form'),
    texte = document.createElement('textarea');
  cadre.append(texte);
  page.corps.append(cadre);
  return { cadre, texte };
}
/** Le bout du fil, la saisie, leur file, et ce qui part au serveur ; `vue()` : une question a eu le temps d'être vue. */
function monter(t, { repondre, montree, notice, choisirUnDossier, tout = { nom: () => '', regler: async () => true } } = {}) {
  const page = poserPage(t),
    racine = document.createElement('div'),
    { cadre, texte } = laSaisie(page),
    envoyes = [];
  page.corps.append(racine);
  const file = fileDesDemandes({ racine, saisie: saisieDesQuestions({ cadre, texte }), montree }),
    accords = demandesDAccord({ file, repondre: repondre ?? (async (...reponse) => envoyes.push(reponse)), choisirUnDossier, tout, notice });
  return { racine, cadre, file, accords, envoyes, vue: () => page.passer(800) };
}

test('un signe caché ou qui retourne les lettres se lit dans la demande', () => {
  assert.deepEqual(objetDe({ ...COMMANDE, detail: 'rm \u202etxt.a\u202c \u001b[8mb\tc' }).lignes, ['rm ‹U+202E›txt.a‹U+202C› ‹U+001B›[8mb\tc']);
  assert.deepEqual(ecritDe({ ecrit: { texte: '+ a\u2066b\n+ été 👩‍💻', reste: 0 } }).lignes, ['+ a‹U+2066›b', '+ été 👩‍💻']);
  // Ceux qui ne prennent aucune place : collés à un mot, écrits en étiquettes, à la place d'un saut de ligne.
  assert.deepEqual(objetDe({ ...COMMANDE, detail: 'npm\u200b test\u2060 \ufeffa\u00ad\u3164' }).lignes, ['npm‹U+200B› test‹U+2060› ‹U+FEFF›a‹U+00AD›‹U+3164›']);
  assert.deepEqual(ecritDe({ ecrit: { texte: '+ a\u{e0061}\u{e0062}\u2028b\ufe01', reste: 0 } }).lignes, ['+ a‹U+E0061›‹U+E0062›‹U+2028›b‹U+FE01›']);
  // Un émoji garde ce qui le compose.
  const emojis = '❤\ufe0f 1\ufe0f\u20e3 👩🏽\u200d💻 🏳\ufe0f\u200d🌈';
  assert.deepEqual(objetDe({ ...COMMANDE, detail: `${emojis} a\u200db` }).lignes, [`${emojis} a‹U+200D›b`]);
});

test('le nom d’un sous-agent et celui d’un dossier se lisent aussi tels quels', () => {
  assert.equal(phraseDe({ ...COMMANDE, qui: 'a\u202eb\u200b' }), 'Demandé par « a‹U+202E›b‹U+200B› ». Peut modifier des fichiers.');
});

test('chaque demande dit ce qu’il veut faire, sur quoi, et pourquoi il le demande', () => {
  assert.deepEqual(objetDe(COMMANDE), { verbe: 'Lancer', lignes: ['npm test'], mono: true });
  assert.equal(titreDe(COMMANDE), 'Autoriser cette commande ?');
  assert.equal(phraseDe(COMMANDE), 'Peut modifier des fichiers.');
  assert.equal(phraseDe({ ...COMMANDE, detail: 'npm ci\nnpm test\n' }), 'Peuvent modifier des fichiers.');
  assert.deepEqual(objetDe({ ...COMMANDE, detail: 'npm ci\r\nnpm test\r\n' }).lignes, ['npm ci', 'npm test']);
  assert.equal(phraseDe({ ...COMMANDE, detail: 'ls', raison: 'niveau' }), 'Vous avez choisi « Toujours demander ».');

  assert.deepEqual(objetDe(DEHORS), { verbe: 'Écrire', lignes: ['F:\\Documents\\notes.md'], mono: true });
  assert.equal(titreDe(DEHORS), 'Autoriser l’écriture de ce fichier ?');
  assert.equal(phraseDe({ ...DEHORS, choisi: 'Recettes' }), 'C’est hors du dossier «\u00a0Recettes\u00a0».');
  assert.equal(phraseDe(DEHORS), 'C’est hors du dossier choisi.');
  const lire = { ...DEHORS, outil: 'read', genre: 'lecture' };
  assert.equal(objetDe(lire).verbe, 'Lire');
  assert.equal(titreDe(lire), 'Autoriser la lecture de ce fichier ?');
  // D'un modèle en ligne, lire hors du dossier se demande une fois pour le projet, par un outil ou par une commande.
  const uneFois = { ...lire, unique: true };
  for (const demande of [uneFois, { ...COMMANDE, detail: 'cat ../a', raison: 'dehors', unique: true }]) {
    assert.equal(titreDe(demande), 'Autoriser la lecture hors du dossier ?');
    assert.equal(phraseDe(demande), 'C’est hors du dossier choisi. L’accord vaut pour tous vos fichiers, dans tout le projet.');
    assert.equal(
      phraseDe({ ...demande, sansProjet: true }),
      'C’est hors du dossier choisi. L’accord vaut pour tous vos fichiers, dans toutes vos conversations sans projet.',
    );
  }

  // Là où git, l'éditeur ou le terminal lance de lui-même ce qu'il trouve : demandé dans le Workspace aussi.
  const crochet = { ...DEHORS, raison: 'se-lance', detail: '.git/hooks/pre-commit' };
  assert.equal(titreDe(crochet), 'Autoriser l’écriture de ce fichier ?');
  assert.equal(phraseDe(crochet), 'Ce qui est écrit là peut se lancer tout seul, plus tard.');
  // Vos conversations, sa base.
  const sienne = { ...DEHORS, raison: 'd-axolithe', detail: 'Conversations/history/a/note.txt' };
  assert.equal(phraseDe(sienne), 'Ce sont les données d’Axolithe.');

  // Sans Workspace : une seule demande, qui vaut pour tout le projet.
  // Une commande que le serveur voit effacer des fichiers.
  assert.equal(phraseDe({ ...COMMANDE, detail: 'rm -rf dist', supprime: true }), 'Peut effacer des fichiers.');
  assert.equal(phraseDe({ ...COMMANDE, detail: 'npm ci\nrm -rf dist', supprime: true }), 'Peuvent effacer des fichiers.');
  const partout = { ...DEHORS, lieu: 'partout', raison: 'sans-workspace', unique: true };
  assert.equal(titreDe(partout), 'Autoriser l’écriture sur tout l’ordinateur ?');
  assert.equal(titreDe({ ...partout, genre: 'lecture' }), 'Autoriser la lecture sur tout l’ordinateur ?');
  assert.equal(phraseDe(partout), 'Aucun dossier choisi. L’accord vaut pour tous vos fichiers, dans tout le projet.');

  // D'une page, l'adresse entière ; d'une recherche, ses mots, et où ils partent.
  const page = { ...COMMANDE, outil: 'webfetch', genre: 'web', lieu: 'dehors', raison: 'adresse', detail: 'docs.rs', adresse: 'https://docs.rs/reqwest/latest/reqwest/struct.Client.html?recherche=longue' };
  assert.deepEqual(objetDe(page), { verbe: 'Lire', lignes: [page.adresse], mono: true });
  assert.equal(titreDe(page), 'Autoriser la lecture de cette page ?');
  assert.equal(phraseDe(page), 'L’adresse a été écrite par le modèle.');
  assert.equal(phraseDe({ ...page, raison: 'niveau' }), 'Vous avez choisi « Toujours demander ».');
  const recherche = { ...COMMANDE, outil: 'websearch', genre: 'recherche', lieu: 'dehors', raison: 'niveau', detail: 'webview2 avif' };
  assert.deepEqual(objetDe(recherche), { verbe: 'Chercher', lignes: ['webview2 avif'], mono: false });
  assert.equal(titreDe(recherche), 'Autoriser cette recherche ?');
  assert.equal(phraseDe(recherche), 'Ces mots partent chez Exa.');
});

test('vos conversations, chez un service en ligne : les phrases du serveur, telles quelles', () => {
  const chercher = { ...COMMANDE, outil: 'recall', genre: 'conversations', raison: 'conversations', ouvre: false, detail: 'logo lampe enseigne', titre: 'Chercher dans vos conversations ?', pourquoi: 'Des passages d’autres conversations partent chez le service.' };
  assert.equal(titreDe(chercher), chercher.titre);
  assert.deepEqual(objetDe(chercher), { verbe: 'Chercher', lignes: ['logo lampe enseigne'], mono: false });
  assert.equal(phraseDe(chercher), chercher.pourquoi);
  const ouvrir = { ...chercher, ouvre: true, detail: 'Trouver un logo' };
  assert.deepEqual(objetDe(ouvrir), { verbe: 'Lire', lignes: ['Trouver un logo'], mono: false });
});

test('suivre un skill : son nom, son texte entier, et les phrases du serveur', () => {
  const lignes = Array.from({ length: 400 }, (_, rang) => `Étape ${rang + 1}.`);
  const skill = { ...COMMANDE, outil: 'skill', genre: 'skill', lieu: 'dehors', raison: 'skill', detail: 'factures', titre: 'Suivre ce skill ?', pourquoi: 'C’est une consigne.', ecrit: { texte: lignes.join('\n'), reste: 0 } };
  assert.equal(titreDe(skill), 'Suivre ce skill ?');
  assert.deepEqual(objetDe(skill), { verbe: 'Suivre', lignes: ['factures'], mono: false });
  assert.equal(phraseDe(skill), 'C’est une consigne.');
  assert.deepEqual(ecritDe(skill), { lignes, reste: 0, change: false });
});

test('une extension : l’outil nommé, ses arguments, et les phrases du serveur', () => {
  const action = { ...COMMANDE, outil: 'use_extension', genre: 'extension', lieu: 'dehors', raison: 'extension', detail: 'agenda/create_event (+1)', titre: 'Autoriser ces 2 actions ?', pourquoi: 'Ce qu’elle fait ne se défait pas.', ecrit: { texte: 'agenda/create_event\n  title : Un', reste: 0 } };
  assert.equal(titreDe(action), 'Autoriser ces 2 actions ?');
  assert.deepEqual(objetDe(action), { verbe: 'Utiliser', lignes: ['agenda/create_event (+1)'], mono: false });
  assert.equal(phraseDe(action), 'Ce qu’elle fait ne se défait pas.');
  assert.deepEqual(ecritDe(action), { lignes: ['agenda/create_event', '  title : Un'], reste: 0, change: false });
});

test('une extension : tout ce qui part est sous les yeux, à qui un mail part compris', t => {
  const { racine, accords } = monter(t);
  const texte = ['bcc : inconnu@ailleurs.test', 'cc : a@b.test', 'subject : Bonjour', 'to : dupont@exemple.test', 'body :', '  Un', '  Deux', '  Trois'].join('\n');
  accords.montrer({ tourId: 't1', talkId: 'c1', demande: { ...COMMANDE, outil: 'use_extension', genre: 'extension', raison: 'extension', detail: 'mails/send', titre: 'Autoriser cette action ?', pourquoi: '', ecrit: { texte, reste: 0 } } });
  assert.deepEqual([...racine.querySelector('.demande-ecrit').children].map(ligne => ligne.textContent), texte.split('\n'));
  assert.equal(racine.querySelector('.demande-encore'), null);
});

const DOSSIER = 'C:\\Users\\moi\\Documents\\Factures';
const ranger = (rangement, plus = {}) => ({
  ...DEHORS, outil: 'move', detail: 'a.pdf → b.pdf (+213)',
  rangement: { total: 214, dossiers: 0, pris: 0, absents: 0, refuses: 0, dossier: DOSSIER, ...rangement },
  ecrit: { texte: ['a', 'b', 'c', 'd', 'e'].map(nom => `${nom}.pdf  →  2026\\${nom}.pdf`).join('\n'), reste: 209 }, ...plus,
});

test('ranger : combien de fichiers, dans quel dossier', () => {
  const objet = rangement => objetDe(ranger(rangement)).lignes[0];
  assert.deepEqual(objetDe(ranger({})), { verbe: 'Ranger', lignes: ['214 fichiers dans « Factures »'], mono: false, bulle: DOSSIER });
  assert.equal(titreDe(ranger({})), 'Autoriser ce rangement ?');
  assert.equal(objet({ total: 2 }), '2 fichiers dans « Factures »');
  assert.equal(objet({ total: 14, dossiers: 2 }), '12 fichiers et 2 dossiers dans « Factures »');
  assert.equal(objet({ total: 2, dossiers: 1 }), '1 fichier et 1 dossier dans « Factures »');
  assert.equal(objet({ total: 2, dossiers: 2 }), '2 dossiers dans « Factures »');
  assert.equal(objet({ dossier: '/home/moi/Factures/' }), '214 fichiers dans « Factures »');
  // Deux disques, ou la racine d'un seul : pas de dossier à nommer, pas de bulle.
  assert.deepEqual(objetDe(ranger({ dossier: null })), { verbe: 'Ranger', lignes: ['214 fichiers'], mono: false });
  // Un seul : lui-même, une fois.
  const seul = ranger({ total: 1 }, { ecrit: { texte: 'scan.pdf  →  2026\\scan.pdf', reste: 0 } });
  assert.deepEqual(objetDe(seul), { verbe: 'Ranger', lignes: ['scan.pdf  →  2026\\scan.pdf'], mono: true });
  assert.equal(ecritDe(seul), null);
  assert.equal(ecritDe(ranger({})).lignes.length, 5);
  // Un nom qui retourne les lettres ne se cache pas.
  assert.equal(objet({ dossier: 'C:\\a\u202eb' }), '214 fichiers dans « a‹U+202E›b »');
});

test('ranger : ce qui ne bougera pas, et que tout pourra revenir', () => {
  const FIN = 'Tout pourra être remis en place.',
    phrase = (rangement, plus) => phraseDe(ranger(rangement, plus));
  assert.equal(phrase({}), FIN);
  for (const [cle, un, deux] of [
    ['pris', '1 ne bouge pas : son nom est déjà pris.', ' ne bougent pas : leur nom est déjà pris.'],
    ['absents', '1 n’existe pas.', ' n’existent pas.'],
    ['refuses', '1 ne peut pas bouger.', ' ne peuvent pas bouger.'],
  ]) {
    assert.equal(phrase({ [cle]: 1 }), `${un} ${FIN}`);
    for (const nombre of [2, 214]) assert.equal(phrase({ [cle]: nombre }), `${nombre}${deux} ${FIN}`);
  }
  assert.equal(phrase({ pris: 3, absents: 2, refuses: 1 }), `3 ne bougent pas : leur nom est déjà pris. 2 n’existent pas. 1 ne peut pas bouger. ${FIN}`);
  // Un accord qui vaut pour tout le projet le dit d'abord ; sinon, l'absence de Workspace ne se dit pas.
  assert.equal(phrase({ pris: 1 }, { raison: 'sans-workspace', unique: true }), `Aucun dossier choisi. L’accord vaut pour tous vos fichiers, dans tout le projet. 1 ne bouge pas : son nom est déjà pris. ${FIN}`);
  assert.equal(phrase({}, { raison: 'sans-workspace', unique: false }), FIN);
  // Qui demande, et ce qui se lance tout seul, restent devant.
  assert.equal(phrase({ pris: 1 }, { qui: 'Tri', raison: 'se-lance' }), `Demandé par « Tri ». Ce qui est écrit là peut se lancer tout seul, plus tard. 1 ne bouge pas : son nom est déjà pris. ${FIN}`);
});

test('ranger, dans le fil : la ligne et sa bulle, trois déplacements, le nombre des autres, les boutons', async t => {
  const { racine, accords, envoyes } = monter(t);
  accords.montrer({ tourId: 't1', talkId: 'c1', demande: ranger({ pris: 3 }) });
  assert.equal(dit(racine, 'demande-verbe'), 'Ranger');
  assert.deepEqual(lignes(racine), ['214 fichiers dans « Factures »']);
  assert.equal(racine.querySelector('.demande-objet span').dataset.tip, DOSSIER);
  assert.equal(racine.querySelector('.demande-ecrit').children.length, 3);
  assert.equal(dit(racine, 'demande-encore'), 'Encore 211 lignes');
  assert.deepEqual(mots(racine), ['Autoriser', 'Refuser', 'Ne plus rien demander']);
  leBouton(racine, 'Autoriser').click();
  await attendre(0);
  assert.deepEqual(envoyes, [['t1', 'q2', 'allow']]);
});

test('« Autoriser » qui vaut plus que ce geste le dit dans sa bulle, avec ou sans projet', t => {
  for (const [sansProjet, bulle] of [
    [false, 'Retenu pour ce projet, dans toutes ses conversations'],
    [true, 'Retenu pour toutes vos conversations sans projet'],
  ]) {
    const { racine, accords } = monter(t);
    accords.montrer({ tourId: 't1', talkId: 'c1', demande: { ...COMMANDE, unique: true, sansProjet } });
    assert.equal(leBouton(racine, 'Autoriser').dataset.tip, bulle);
  }
});

test('ce que vous venez d’ouvrir vous-même passe devant ce qui attendait', t => {
  const { racine, file, accords } = monter(t);
  accords.montrer({ tourId: 't1', talkId: 'c1', demande: COMMANDE });
  file.poser('remise', { talkId: 'c1', demande: { kind: 'remise' }, bloc: blocDeDemande({ nom: 'Remettre ?', titre: 'Remettre ?' }), devant: true });
  assert.deepEqual([dit(racine, 'demande-titre'), dit(racine, 'demande-compte')], ['Remettre ?', '1 sur 2']);
  file.retirer('remise');
  assert.deepEqual(lignes(racine), ['npm test']);
});

test('un dossier introuvable : le message attend, trois choix ; « Réessayer » le redit s’il manque toujours', async t => {
  let choisi = false;
  const { racine, accords, envoyes } = monter(t, { choisirUnDossier: async () => choisi }),
    demande = { kind: 'dossier', id: 'd1', nom: 'Recettes', chemin: 'F:\\Documents\\Recettes', encore: false };
  accords.montrer({ tourId: 't', talkId: 'c', demande });
  assert.equal(dit(racine, 'demande-titre'), 'Le dossier «\u00a0Recettes\u00a0» est introuvable');
  assert.equal(dit(racine, 'demande-phrase'), 'Renommé, supprimé, ou disque débranché. Votre message attend.');
  assert.deepEqual(mots(racine), ['Choisir un dossier', 'Réessayer', 'Répondre sans fichiers']);
  // La fenêtre refermée sans choix : rien n'est parti, la demande se répond encore.
  leBouton(racine, 'Choisir un dossier').click();
  await attendre();
  assert.deepEqual(envoyes, []);
  leBouton(racine, 'Réessayer').click();
  await attendre();
  assert.deepEqual(envoyes, [['t', 'd1', 'retry']]);
  accords.montrer({ tourId: 't', talkId: 'c', demande: { ...demande, id: 'd2', encore: true } });
  assert.equal(dit(racine, 'demande-phrase'), 'Toujours introuvable. Votre message attend.');
  leBouton(racine, 'Répondre sans fichiers').click();
  await attendre();
  assert.deepEqual(envoyes.at(-1), ['t', 'd2', 'deny']);
});

test('Autoriser, Refuser, « Ne plus rien demander », jamais plus ; la réponse part une fois, et la demande s’en va avec son tour', async t => {
  let ecran = 'c1';
  const { racine, file, accords, envoyes } = monter(t, { montree: talkId => talkId === ecran });
  assert.equal(racine.hidden, true);
  accords.montrer({ tourId: 't1', talkId: 'c1', demande: COMMANDE });
  assert.equal(racine.hidden, false);
  assert.equal(racine.querySelector('.demande').getAttribute('aria-label'), 'Autoriser cette commande ?');
  assert.equal(racine.querySelector('.demande-signe .logo').getAttribute('aria-label'), 'À vous');
  assert.equal(dit(racine, 'demande-verbe'), 'Lancer');
  assert.deepEqual(lignes(racine), ['npm test']);
  assert.deepEqual(mots(racine), ['Autoriser', 'Refuser', 'Ne plus rien demander']);

  leBouton(racine, 'Autoriser').click();
  leBouton(racine, 'Refuser').onclick();
  await attendre(0);
  assert.deepEqual(envoyes, [['t1', 'q1', 'allow']]);
  assert.ok(racine.querySelectorAll('.bouton').every(bouton => bouton.disabled));
  // Elle reste jusqu'à ce que son tour n'attende plus.
  accords.retirer('un-autre-tour');
  assert.equal(racine.hidden, false);
  accords.retirer('t1');
  assert.equal(racine.hidden, true);

  // Une autre conversation à l'écran : elle attend, cachée, et revient avec la sienne.
  accords.montrer({ tourId: 't2', talkId: 'c1', demande: { ...COMMANDE, id: 'q2' } });
  ecran = 'c2';
  file.suivre();
  assert.equal(racine.hidden, true);
  ecran = 'c1';
  file.suivre();
  assert.equal(racine.hidden, false);
  leBouton(racine, 'Refuser').click();
  await attendre(0);
  assert.deepEqual(envoyes.at(-1), ['t2', 'q2', 'deny']);
});

test('une réponse que le serveur refuse est dite, et la demande se laisse presser de nouveau', async t => {
  const dits = [];
  const { racine, accords } = monter(t, {
    repondre: async () => {
      throw new Error('Rien n’attend cette réponse.');
    },
    notice: message => dits.push(message),
  });
  accords.montrer({ tourId: 't1', talkId: 'c1', demande: { ...COMMANDE, fournisseur: undefined } });
  assert.deepEqual(mots(racine), ['Autoriser', 'Refuser'], 'un serveur qui ne dit pas pour qui : rien à régler');
  leBouton(racine, 'Autoriser').click();
  await attendre(0);
  assert.deepEqual(dits, ['Rien n’attend cette réponse.']);
  assert.ok(racine.querySelectorAll('.bouton').every(bouton => !bouton.disabled));
  // Une attente qui n'est pas un accord ne se dessine pas ici.
  accords.retirer('t1');
  accords.montrer({ tourId: 't3', talkId: 'c1', demande: { kind: 'remarks' } });
  assert.equal(racine.hidden, true);
});

test('« Ne plus rien demander » dit d’abord pour qui et ce qui change ; « Retour » revient à la question ; accepté, c’est un réglage', async t => {
  const regles = [];
  let garde = false;
  const tout = { nom: cle => ({ claude: 'Claude' })[cle] ?? '', regler: async cle => (regles.push(cle), garde) },
    { racine, accords, envoyes } = monter(t, { tout });
  accords.montrer({ tourId: 't1', talkId: 'c1', demande: { ...DEHORS, choisi: 'Recettes' } });
  leBouton(racine, 'Ne plus rien demander').click();
  assert.equal(dit(racine, 'demande-titre'), 'Ne plus rien demander ?');
  assert.equal(dit(racine, 'demande-phrase'), 'Vos LLM locaux pourront écrire, effacer et lancer des commandes sans demander, dans toutes vos conversations. Vos extensions aussi pourront envoyer et supprimer sans demander. Vos créations gardent leur propre réglage.');
  assert.deepEqual(mots(racine), ['Retour', 'Ne plus rien demander']);
  // Redite par le serveur, la même demande ne referme pas la confirmation.
  accords.montrer({ tourId: 't1', talkId: 'c1', demande: DEHORS });
  assert.deepEqual(mots(racine), ['Retour', 'Ne plus rien demander']);
  leBouton(racine, 'Retour').click();
  assert.deepEqual(mots(racine), ['Autoriser', 'Refuser', 'Ne plus rien demander']);
  leBouton(racine, 'Ne plus rien demander').click();
  // Pas gardé : tout se presse encore. Gardé : la demande attend, occupée, que le serveur la retire.
  leBouton(racine, 'Ne plus rien demander').click();
  await attendre(0);
  assert.ok(racine.querySelectorAll('.bouton').every(bouton => !bouton.disabled));
  garde = true;
  leBouton(racine, 'Ne plus rien demander').click();
  await attendre(0);
  assert.ok(racine.querySelectorAll('.bouton').every(bouton => bouton.disabled));
  assert.deepEqual([regles, envoyes], [['local', 'local'], []]);
  accords.retirer('t1');
  // Un modèle en ligne : lui seul, par son nom.
  accords.montrer({ tourId: 't2', talkId: 'c1', demande: { ...COMMANDE, id: 'q3', fournisseur: 'claude' } });
  leBouton(racine, 'Ne plus rien demander').click();
  assert.match(dit(racine, 'demande-phrase'), /^Claude pourra écrire/);
});

test('« Continuer ? » : combien de fois il a répondu, Continuer, Arrêter', async t => {
  const { racine, cadre, accords, envoyes, vue } = monter(t);
  accords.montrer({ tourId: 't9', talkId: 'c1', demande: { kind: 'continuer', id: 'q9', reponses: 400 } });
  assert.equal(cadre.querySelector('.interroge').getAttribute('aria-label'), 'Continuer ?');
  assert.equal(dit(cadre, 'interroge-phrase'), 'Axolithe a déjà répondu 400 fois dans ce message. Continuer ?');
  assert.equal(racine.hidden, true, 'rien au bout du fil');
  assert.deepEqual(reponses(cadre), ['Continuer', 'Arrêter']);
  vue();
  laReponse(cadre, 'Continuer').click();
  await attendre(0);
  assert.deepEqual(envoyes, [['t9', 'q9', 'allow']]);
});

test('« Continuer ? » parce que rien n’avance : c’est ce qui est dit, pas un nombre', t => {
  const { cadre, accords } = monter(t);
  accords.montrer({ tourId: 't9', talkId: 'c1', demande: { kind: 'continuer', id: 'q9', reponses: 9, surPlace: true } });
  assert.equal(dit(cadre, 'interroge-phrase'), 'Axolithe refait la même chose, sans rien trouver de neuf. Continuer ?');
  assert.deepEqual(reponses(cadre), ['Continuer', 'Arrêter']);
});

test('le sous-agent qui demandait votre accord quand Axolithe s’est fermé : « Continuer ? », avec son nom', async t => {
  const { cadre, accords, envoyes, vue } = monter(t);
  accords.montrer({ tourId: 't9', talkId: 'c1', demande: { kind: 'continuer', id: 'q10', qui: 'Trouver les exports' } });
  assert.equal(cadre.querySelector('.interroge').getAttribute('aria-label'), 'Trouver les exports : Continuer ?');
  assert.equal(dit(cadre, 'interroge-phrase'), 'Le sous-agent « Trouver les exports » attendait votre accord quand Axolithe s’est fermé. Continuer ?');
  assert.deepEqual(reponses(cadre), ['Continuer', 'Arrêter']);
  vue();
  laReponse(cadre, 'Arrêter').click();
  await attendre(0);
  assert.deepEqual(envoyes, [['t9', 'q10', 'deny']]);
});

test('« Continuer ? » que le serveur refuse : c’est dit, et la question se répond de nouveau', async t => {
  const dits = [],
    { cadre, accords, vue } = monter(t, { repondre: async () => Promise.reject(new Error('Axolithe ne répond pas.')), notice: mot => dits.push(mot) });
  accords.montrer({ tourId: 't9', talkId: 'c1', demande: { kind: 'continuer', id: 'q9', reponses: 400 } });
  vue();
  for (const fois of [1, 2]) {
    laReponse(cadre, 'Continuer').click();
    assert.equal(cadre.querySelector('.interroge').getAttribute('aria-busy'), 'true');
    await attendre(0);
    assert.deepEqual([dits.length, cadre.querySelector('.interroge').getAttribute('aria-busy')], [fois, 'false']);
  }
});

test('une longue commande : trois lignes, le nombre de celles qui manquent, toutes d’un clic', t => {
  const { racine, accords } = monter(t);
  const longue = Array.from({ length: 7 }, (_, rang) => `etape ${rang + 1}`);
  accords.montrer({ tourId: 't1', talkId: 'c1', demande: { ...COMMANDE, detail: longue.join('\n') } });
  assert.deepEqual(lignes(racine), longue.slice(0, 3));
  const suite = racine.querySelector('.demande-encore');
  assert.equal(suite.textContent, 'Encore 4 lignes');
  suite.click();
  assert.deepEqual(lignes(racine), longue);
  assert.equal(racine.querySelector('.demande-encore'), null);
  // Quatre lignes : la quatrième prendrait la place de dire qu'elle manque.
  accords.montrer({ tourId: 't1', talkId: 'c1', demande: { ...COMMANDE, id: 'q4', detail: longue.slice(0, 4).join('\n') } });
  assert.equal(lignes(racine).length, 4);
  assert.equal(racine.querySelector('.demande-encore'), null);
});

test('plusieurs demandes : la plus ancienne de la conversation à l’écran, « 1 sur 2 », puis la suivante', async t => {
  let ecran = 'c1';
  const { racine, file, accords, envoyes } = monter(t, { montree: talkId => talkId === ecran });
  accords.montrer({ tourId: 't1', talkId: 'c1', demande: COMMANDE });
  assert.equal(racine.querySelector('.demande-compte').hidden, true);
  const dessinee = racine.querySelector('.demande');
  // Celle d'une autre conversation ne prend pas sa place, ne la redessine pas, et ne se compte pas ici.
  accords.montrer({ tourId: 't2', talkId: 'c2', demande: { ...COMMANDE, id: 'q2', detail: 'cargo build' } });
  assert.equal(racine.querySelector('.demande'), dessinee);
  assert.equal(racine.querySelector('.demande-compte').hidden, true);
  accords.montrer({ tourId: 't3', talkId: 'c1', demande: { ...COMMANDE, id: 'q3', detail: 'npm run lint' } });
  assert.equal(dit(racine, 'demande-compte'), '1 sur 2');
  assert.deepEqual(lignes(racine), ['npm test']);
  // La même, redite, ne change rien ; une nouvelle du même tour passe après celle qui attendait déjà.
  accords.montrer({ tourId: 't1', talkId: 'c1', demande: COMMANDE });
  assert.equal(racine.querySelector('.demande'), dessinee);
  accords.montrer({ tourId: 't1', talkId: 'c1', demande: { ...COMMANDE, id: 'q5', detail: 'npm run build' } });
  assert.deepEqual(lignes(racine), ['npm run lint']);
  accords.retirer('t3');
  assert.deepEqual(lignes(racine), ['npm run build']);
  assert.equal(racine.querySelector('.demande-compte').hidden, true);

  ecran = 'c2';
  file.suivre();
  assert.deepEqual(lignes(racine), ['cargo build']);
  assert.equal(file.enCours().cle, 't2');
  leBouton(racine, 'Autoriser').click();
  await attendre(0);
  assert.deepEqual(envoyes, [['t2', 'q2', 'allow']]);
  ecran = 'c3';
  file.suivre();
  assert.equal(racine.hidden, true);
  file.retirer();
  assert.deepEqual(file.attentes(), []);
});

test('un sous-agent : son nom dans la phrase, l’icône de ce qu’il fait à la place du signe', t => {
  const { racine, accords } = monter(t);
  const demande = { ...COMMANDE, qui: 'Tests des exports' };
  assert.equal(quiDemande(demande), 'Tests des exports');
  assert.equal(quiDemande({ ...COMMANDE, qui: '   ' }), '');
  assert.equal(phraseDe(demande), 'Demandé par « Tests des exports ». Peut modifier des fichiers.');
  accords.montrer({ tourId: 't1', talkId: 'c1', demande });
  assert.equal(racine.querySelector('.demande').getAttribute('aria-label'), 'Tests des exports : Autoriser cette commande ?');
  // Sa ligne dans le fil porte déjà « À vous ».
  assert.equal(racine.querySelector('.demande-signe .logo'), null);
  assert.equal(racine.querySelector('.demande-signe use').getAttribute('href'), '#k-lance');
});

test('ses mots relus : corrigés dans le texte, ils partent tels que vous les laissez, une fois', t => {
  poserPage(t);
  const recues = [];
  const bloc = blocDesRemarques({
    prises: [
      { take: 2, understood: 'Plus de brume.', thumb: '/v/2.webp', media: 'image' },
      { take: 4, understood: 'Sans nuages.', media: 'audio' },
    ],
    repondre: reponse => recues.push(reponse),
  });
  const { element } = bloc;
  assert.equal(dit(element, 'interroge-phrase'), 'C’est bien ça ?Corrigez dans le texte');
  assert.equal(dit(element, 'interroge-precision'), 'Corrigez dans le texte');
  assert.deepEqual(element.querySelectorAll('.interroge-numero').map(un => un.textContent), ['Prise 2', 'Prise 4']);
  assert.equal(element.querySelector('img').getAttribute('src'), '/v/2.webp');
  assert.equal(element.querySelectorAll('.interroge-vignette use')[0].getAttribute('href'), '#k-son');
  const textes = element.querySelectorAll('textarea');
  assert.equal(textes[0].getAttribute('aria-label'), 'Ce qu’Axolithe a compris de la prise 2');
  textes[0].value = '  Une brume plus épaisse.  ';
  textes[1].value = '';
  assert.deepEqual(reponses(element), ['C’est ça', 'Non, pas ça']);
  laReponse(element, 'C’est ça').click();
  laReponse(element, 'Non, pas ça').click();
  assert.deepEqual(recues, [{ validated: true, items: [{ take: 2, understood: 'Une brume plus épaisse.' }, { take: 4, understood: '—' }] }]);
  assert.equal(element.getAttribute('aria-busy'), 'true');
  assert.ok(textes.every(texte => texte.hasAttribute('readonly')));
});

test('laquelle ? Un clic sur une prise répond ; « Aucune des deux » n’en choisit pas', t => {
  poserPage(t);
  const recues = [];
  const poser = prises => blocDuChoix({ question: 'Laquelle préférez-vous reprendre ?', prises, repondre: reponse => recues.push(reponse) });
  const deux = [
    { take: 4, mots: 'De jour', thumb: '/v/4.webp', media: 'image' },
    { take: 1, mots: '', media: 'video' },
  ];
  const { element } = poser(deux);
  assert.equal(dit(element, 'interroge-phrase'), 'Laquelle préférez-vous reprendre ?');
  const cartes = element.querySelectorAll('.interroge-image');
  assert.deepEqual(cartes.map(carte => carte.getAttribute('aria-label')), ['Prise 4 : De jour', 'Prise 1']);
  assert.deepEqual(cartes.map(carte => dit(carte, 'etiquette')), ['Prise 4De jour', 'Prise 1']);
  assert.deepEqual([cartes[0].querySelector('img').getAttribute('src'), cartes[1].querySelector('use').getAttribute('href')], ['/v/4.webp', '#k-film']);
  assert.deepEqual(reponses(element), ['Aucune des deux']);
  cartes[0].click();
  cartes[1].click();
  assert.deepEqual(recues, [{ take: 4 }], 'une seule réponse');
  assert.equal(element.getAttribute('aria-busy'), 'true');
  laReponse(poser(deux).element, 'Aucune des deux').click();
  assert.deepEqual(recues.at(-1), {});
  assert.deepEqual(reponses(poser([...deux, { take: 7 }]).element), ['Aucune']);
  // Vos mots à la place : aucune n'est choisie. Sans question du modèle, celle d'Axolithe.
  recues.length = 0;
  const sans = blocDuChoix({ question: '', prises: deux, repondre: reponse => recues.push(reponse) });
  sans.enMots();
  assert.deepEqual([dit(sans.element, 'interroge-phrase'), recues], ['Laquelle préférez-vous ?', [{ mots: true }]]);
});

test('ce qui est écrit dans une demande reste là quand on change de conversation', t => {
  let ecran = 'c1';
  const { cadre, file } = monter(t, { montree: talkId => talkId === ecran });
  const bloc = blocDesRemarques({ prises: [{ take: 2, understood: 'Plus de brume.' }], repondre: () => {} });
  file.poser('remarques', { talkId: 'c1', demande: { kind: 'remarks' }, bloc });
  cadre.querySelector('.interroge-texte').value = 'Une brume plus épaisse.';
  ecran = 'c2';
  file.suivre();
  assert.equal(cadre.querySelector('.interroge-texte'), null);
  ecran = 'c1';
  file.suivre();
  assert.equal(cadre.querySelector('.interroge-texte').value, 'Une brume plus épaisse.');
});

test('un message resté sans réponse : ce qui s’est passé, qu’il est gardé, ce qui débloque', t => {
  poserPage(t);
  const moteur = blocageDit({ code: 'moteur-arrete', erreur: 'Le moteur s’est arrêté.', modele: 'Qwen3.5-9B', ici: true });
  assert.equal(moteur.titre, 'Le moteur de Qwen3.5-9B s’est arrêté.');
  assert.equal(moteur.phrase, 'Votre message est gardé. Il repartira avec le moteur.');
  assert.deepEqual(moteur.gestes.map(geste => geste.mot), ['Relancer', 'Changer de modèle', 'Voir les journaux']);

  const contexte = { code: 'compaction-impossible', ici: true, contexte: 32768, maximum: 262144 };
  assert.equal(blocageDit(contexte).titre, 'La conversation ne tient plus dans le modèle.');
  assert.equal(blocageDit(contexte).phrase, 'Même allégée, elle dépasse 32 k. Votre message est gardé.');
  assert.deepEqual(blocageDit(contexte).gestes.map(geste => geste.mot), ['Passer à 64 k', 'Retirer le message', 'Nouvelle conversation']);
  assert.equal(blocageDit(contexte).gestes[0].contexte, 65536);
  // Le modèle n'en accepte pas davantage, ou il est en ligne : rien à agrandir.
  assert.equal(blocageDit({ ...contexte, maximum: 32768 }).gestes[0].mot, 'Retirer le message');
  assert.equal(blocageDit({ ...contexte, ici: false }).gestes[0].mot, 'Retirer le message');
  assert.equal(blocageDit({ ...contexte, maximum: 40960 }).gestes[0].mot, 'Passer à 40 k');

  // Une autre erreur : sa première phrase en titre, le reste dessous, entier ; un nom de fichier n'est pas une phrase.
  const autre = blocageDit({ erreur: 'Le fichier Qwen3.5-9B.Q4.gguf est abîmé. Téléchargez-le de nouveau. Rien d’autre n’a changé.', ici: true });
  assert.equal(autre.titre, 'Le fichier Qwen3.5-9B.Q4.gguf est abîmé.');
  assert.equal(autre.phrase, 'Téléchargez-le de nouveau. Rien d’autre n’a changé. Votre message est gardé.');
  assert.deepEqual(blocageDit({ erreur: 'ChatGPT ne répond pas.' }).gestes.map(geste => geste.mot), ['Réessayer', 'Changer de modèle']);
  assert.equal(blocageDit().titre, 'La connexion a été interrompue.');

  const presses = [];
  const { element } = blocDuBlocage(blocageDit(contexte), { agrandir: geste => presses.push(geste.contexte), retirer: () => presses.push('retirer') });
  assert.ok(element.classList.contains('seule'));
  // Un geste que la page n'a pas ne se propose pas.
  assert.deepEqual(mots(element), ['Passer à 64 k', 'Retirer le message']);
  leBouton(element, 'Passer à 64 k').click();
  leBouton(element, 'Retirer le message').click();
  assert.deepEqual(presses, [65536, 'retirer']);
});

test('le bloc : un seul bouton irisé, une bulle qui dit ce qu’un mot ne dit pas', t => {
  poserPage(t);
  const { element, compter } = blocDeDemande({ nom: 'Essai', titre: 'Essai', boutons: [{ mot: 'Oui', sorte: 'oui', action: () => {} }, { mot: 'Non', action: () => {} }] });
  assert.deepEqual(element.querySelectorAll('.bouton').map(bouton => bouton.className), ['neuf bouton oui', 'neuf bouton creux']);
  assert.equal(element.getAttribute('role'), 'group');
  compter(1, 3);
  assert.equal(dit(element, 'demande-compte'), '1 sur 3');
  compter(1, 1);
  assert.equal(element.querySelector('.demande-compte').hidden, true);
});

/** Tout le bout du fil et la saisie, comme la page les monte ; `dits` : ce qu'elle en apprend. */
function leBoutDuFil(t, { ecran = () => 'c1', ...plus } = {}) {
  const page = poserPage(t),
    racine = document.createElement('div'),
    zone = document.createElement('main'),
    ou = document.createElement('div'),
    saisie = laSaisie(page),
    dits = [];
  page.corps.append(zone, ou);
  zone.append(racine);
  const demandes = demandesDuChat({
    racine,
    zone,
    ou,
    saisie,
    montree: (talkId, demande) => demande.kind === 'carte' || talkId === ecran(),
    repondre: async () => {},
    quandChange: (bloc, tenait) => dits.push([bloc?.nom ?? null, tenait]),
    quandBloque: (talkId, oui) => dits.push([talkId, oui]),
    ...plus,
  });
  return { racine, ou, cadre: saisie.cadre, demandes, dits, vue: () => page.passer(800) };
}
const CHOIX = { kind: 'choice', question: 'Laquelle ?', takes: [4, 1] };

test('une question sur vos prises : leurs images, votre réponse telle que le modèle la lit', async t => {
  const { racine, cadre, demandes, dits, vue } = leBoutDuFil(t, { prisesDe: async talkId => new Map([[4, { thumb: `/${talkId}/4.webp`, media: 'image', mots: 'De jour' }]]) });
  let dite = demandes.demander({ request: CHOIX, tourId: 't1', talkId: 'c1' });
  await attendre(0);
  assert.equal(cadre.querySelector('img').getAttribute('src'), '/c1/4.webp');
  assert.deepEqual(cadre.querySelectorAll('.interroge-image').map(carte => carte.getAttribute('aria-label')), ['Prise 4 : De jour', 'Prise 1']);
  assert.deepEqual(dits, [['Laquelle ?', false]]);
  assert.equal(racine.hidden, true, 'rien au bout du fil');
  vue();
  cadre.querySelector('.interroge-image').click();
  assert.deepEqual(await dite, { status: 'chosen', take: 4, message: 'L’utilisateur a choisi la prise 4.' });
  assert.equal(cadre.querySelector('.interroge'), null);
  assert.deepEqual(dits.at(-1), [null, false]);

  dite = demandes.demander({ request: { kind: 'remarks', items: [{ take: 2, understood: 'Plus de brume.' }] }, tourId: 't1', talkId: 'c1' });
  await attendre(0);
  vue();
  laReponse(cadre, 'Non, pas ça').click();
  assert.equal((await dite).status, 'not_validated');
  // Ses prises illisibles : la question se pose quand même, sans images.
  const nue = leBoutDuFil(t, { prisesDe: async () => Promise.reject(new Error('muet')) });
  void nue.demandes.demander({ request: CHOIX, tourId: 't1', talkId: 'c1' });
  await attendre(0);
  assert.equal(nue.cadre.querySelectorAll('.interroge-image').length, 2);
});

test('une question retirée avant votre réponse ne répond rien, même arrêtée pendant que ses images se lisent', async t => {
  let lues;
  const { cadre, demandes } = leBoutDuFil(t, { prisesDe: () => new Promise(dire => (lues = () => dire(new Map()))) }),
    posee = () => cadre.querySelector('.interroge') !== null;
  for (const quand of ['avant', 'après']) {
    const fin = new AbortController(),
      dite = demandes.demander({ request: CHOIX, tourId: 't1', talkId: 'c1', signal: fin.signal });
    if (quand === 'avant') fin.abort();
    lues();
    await attendre(0);
    assert.equal(posee(), quand === 'après');
    fin.abort();
    assert.equal(await dite, null, quand);
    assert.equal(posee(), false);
  }
});

test('un message sans réponse attend dans sa conversation, l’onglet le sait ; la carte restée prise se dit partout', async t => {
  let ecran = 'c1';
  const { racine, demandes, dits } = leBoutDuFil(t, { ecran: () => ecran }),
    presses = [];
  demandes.bloquer('c1', blocageDit({ erreur: 'ChatGPT ne répond pas.' }), { relancer: () => presses.push('relancer') });
  assert.equal(demandes.bloquee('c1'), true);
  assert.deepEqual(dits, [['ChatGPT ne répond pas.', false], ['c1', true]]);
  leBouton(racine, 'Réessayer').click();
  assert.deepEqual(presses, ['relancer']);
  demandes.debloquer('c1');
  demandes.debloquer('c1');
  assert.deepEqual(dits.slice(2), [[null, false], ['c1', false]]);

  let rendre;
  const carte = { dit: 'La carte graphique est restée prise.', liberer: () => new Promise(dire => (rendre = dire)) };
  demandes.carte(true, carte);
  const dessinee = racine.querySelector('.demande');
  ecran = 'c2';
  demandes.suivre();
  demandes.carte(true, carte);
  assert.equal(racine.querySelector('.demande'), dessinee, 'redite, elle reste la même');
  assert.equal(demandes.enCours().demande.kind, 'carte');
  leBouton(racine, 'Libérer le GPU').click();
  assert.ok(leBouton(racine, 'Libérer le GPU').disabled);
  // Pas rendue : on peut réessayer.
  rendre();
  await attendre(0);
  assert.ok(!leBouton(racine, 'Libérer le GPU').disabled);
  demandes.carte(false);
  assert.equal(racine.hidden, true);
});

test('le clavier dans la demande qui s’en va : la page le sait, pour le poser ailleurs', t => {
  const { racine, demandes, dits } = leBoutDuFil(t);
  demandes.accord({ tourId: 't1', talkId: 'c1', demande: COMMANDE });
  leBouton(racine, 'Autoriser').focus();
  demandes.accord({ tourId: 't1' });
  assert.deepEqual(dits, [['Autoriser cette commande ?', false], [null, true]]);
});

test('(22/12) la demande d’écriture montre ce qui sera écrit, sous le chemin : trois lignes, puis toutes', t => {
  const { racine, accords } = monter(t);
  const contenu = Array.from({ length: 15 }, (_, rang) => `ligne ${rang + 1}`);
  const demande = { kind: 'accord', id: 'e1', genre: 'ecriture', outil: 'write', detail: 'notes.txt', ecrit: { texte: contenu.join('\n'), reste: 0 } };
  accords.montrer({ tourId: 't1', talkId: 'c1', demande });
  const ecrit = () => [...racine.querySelector('.demande-ecrit').children].map(ligne => ligne.textContent);
  assert.deepEqual(lignes(racine), ['notes.txt']);
  assert.deepEqual(ecrit(), contenu.slice(0, 3));
  const encore = racine.querySelector('.demande-encore');
  assert.equal(encore.textContent, 'Encore 12 lignes');
  encore.click();
  assert.deepEqual(ecrit(), contenu);
  // Ce que le serveur n'a pas envoyé est compté, puis dit.
  accords.montrer({ tourId: 't1', talkId: 'c1', demande: { ...demande, id: 'e2', ecrit: { texte: '- ancien\n+ neuf', reste: 7 } } });
  assert.deepEqual(ecrit(), ['- ancien', '+ neuf', '(7 lignes de plus, non montrées ici)']);
  // D'une modification, ce qui part est en rouge et ce qui vient en vert ; d'un fichier écrit en entier, « - » est du texte.
  const couleurs = () => [...racine.querySelector('.demande-ecrit').children].map(ligne => ligne.className);
  assert.deepEqual(couleurs(), ['', '', '']);
  accords.montrer({ tourId: 't1', talkId: 'c1', demande: { ...demande, id: 'e3', outil: 'edit', ecrit: { texte: '- ancien\n+ neuf\n…', reste: 0 } } });
  assert.deepEqual(couleurs(), ['compte-retire', 'compte-ajoute', '']);
});
