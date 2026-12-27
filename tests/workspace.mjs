/** La puce Workspace de la saisie : le dossier, ce qui y est autorisé, ce qui part chez un modèle distant (public/workspace.mjs). */
import assert from 'node:assert/strict';
import test from 'node:test';
import { accordDit, annonceDistante, bulleDuDossier, ouIlTravaille, setupWorkspace } from '../public/workspace.mjs';
import { ligneDuPermis } from '../public/chat/permis.mjs';
import { idNeuf, montree, reserver } from '../public/conversations/neuve.mjs';
import { attendre, poserPage } from './fixtures/page.mjs';

/** La puce dans une page ; `repondre(route, corps)` : le serveur ; `montrer(projet)` : une autre conversation à l'écran. */
function monter(t, repondre, plus = {}) {
  const page = poserPage(t),
    pieces = Object.fromEntries(['workspace-choice', 'workspace-choice-text', 'workspace-choice-remote'].map(id => [id, document.createElement(id === 'workspace-choice' ? 'button' : 'span')])),
    demandes = [],
    dits = [];
  page.corps.append(...Object.values(pieces));
  let projet = 'inbox',
    conversation = 'c1';
  const puce = setupWorkspace({
    $: id => pieces[id],
    getProject: () => projet,
    getConversation: () => conversation,
    onChange: vue => dits.push(vue?.workspace?.name ?? ''),
    ...plus,
    api: async (route, corps) => {
      demandes.push([route, corps]);
      const dit = await repondre(route, corps);
      return { json: async () => dit };
    },
  });
  return { puce, demandes, dits, dit: () => pieces['workspace-choice-text'].textContent, montrer: (autre, laquelle = 'c2') => ([projet, conversation] = [autre, laquelle]), bouton: pieces['workspace-choice'], menu: () => page.corps.querySelector('.menu-dossier') };
}
const vueDe = nom => ({ agent: true, workspace: nom ? { name: nom, path: 'F:\\' + nom, exists: true } : null, travaux: 'F:\\Axolithe\\travaux', retenus: [], avertis: [] });

test('la puce dit toujours où il travaille : le dossier choisi, le sien, ou le dossier personnel', () => {
  for (const [vue, nom, bulle] of [
    [{ workspace: { name: 'phare', path: 'F:\\phare', exists: true } }, 'phare', 'Cette conversation travaille dans\nF:\\phare'],
    [{ workspace: { name: 'phare', path: 'F:\\phare', exists: false } }, 'phare', 'Dossier introuvable : F:\\phare\nRenommé, supprimé, ou disque débranché.'],
    [{ workspace: null, travaux: 'F:\\A\\travaux' }, 'Dossier d’Axolithe', 'Aucun dossier choisi. Il range ce travail dans\nF:\\A\\travaux'],
    [{ workspace: null, travaux: 'F:\\A\\travaux', travail: 'F:\\A\\travaux\\recettes' }, 'Dossier d’Axolithe', 'Aucun dossier choisi. Il range ce travail dans\nF:\\A\\travaux\\recettes'],
    [{ workspace: null, personnel: 'C:\\Users\\moi' }, 'Dossier personnel', 'Aucun dossier choisi. Il travaille dans\nC:\\Users\\moi'],
  ]) assert.deepEqual([ouIlTravaille(vue).nom, bulleDuDossier(ouIlTravaille(vue))], [nom, bulle]);
  // Dans un projet, il est commun.
  assert.equal(bulleDuDossier(ouIlTravaille({ workspace: { name: 'phare', path: 'F:\\phare', exists: true } }, true)), 'Ce projet travaille dans\nF:\\phare');
});

test('le menu dit chaque accord retenu', () => {
  assert.equal(accordDit({ genre: 'commande', commande: 'npm test' }), 'npm test');
  assert.equal(accordDit({ genre: 'ecriture-dehors', commande: '' }), 'Écrire hors du dossier');
  assert.equal(accordDit({ genre: 'ecriture-partout', commande: '' }), 'Écrire sur tout l’ordinateur');
  assert.equal(accordDit({ genre: 'ecriture-dedans', commande: '' }), 'Écrire dans le dossier');
  assert.equal(accordDit({ genre: 'lecture-dehors', commande: '' }), 'Lire hors du dossier');
  assert.equal(accordDit({ genre: 'lecture-partout', commande: '' }), 'Lire sur tout l’ordinateur');
  assert.equal(accordDit({ genre: 'site', commande: 'docs.rs' }), 'Pages de docs.rs');
  assert.equal(accordDit({ genre: 'site', commande: '' }), '');
  assert.equal(accordDit({ genre: 'recherche', commande: '' }), 'Chercher sur le web');
  assert.equal(accordDit({ genre: 'conversations', commande: '' }), 'Chercher dans vos conversations');
  assert.equal(accordDit({ genre: 'inconnu' }), '');
});

test('le dossier choisi va au projet d’où on l’a demandé, même si une autre conversation est montrée avant la fin du choix', async t => {
  let choisi;
  const { puce, demandes, dits, dit, montrer } = monter(t, (route, corps) => {
    if (route === 'files/choose') return new Promise(rendre => (choisi = rendre));
    return vueDe(route === 'agent/workspace' ? 'site' : (corps?.project ?? route).includes('p2') ? 'phare' : '');
  });
  await puce.lire();
  assert.equal(dit(), 'Dossier d’Axolithe');
  const fait = puce.choisir();
  await attendre(0);
  montrer('p2');
  await puce.lire();
  assert.equal(dit(), 'phare');
  choisi({ path: 'F:\\site' });
  assert.equal(await fait, true);
  assert.deepEqual(demandes.filter(([route]) => route === 'agent/workspace'), [['agent/workspace', { project: 'inbox', conversation: 'c1', path: 'F:\\site' }]]);
  // La fenêtre est celle d'un projet : celle des modèles se refuse pendant une réponse, et s'ouvre chez eux.
  assert.deepEqual(demandes.find(([route]) => route === 'files/choose')[1], { kind: 'project', initialPath: '' });
  // La puce montre toujours le dossier du projet à l'écran.
  assert.deepEqual([dit(), dits.at(-1)], ['phare', 'phare']);
});

test('un dossier introuvable : la puce le barre, sa bulle dit pourquoi', async t => {
  const { puce, bouton } = monter(t, () => ({ ...vueDe('site'), workspace: { name: 'site', path: 'F:\\site', exists: false } }));
  await puce.lire();
  assert.equal(bouton.classList.contains('is-missing'), true);
  assert.equal(bouton.title, 'Dossier introuvable : F:\\site\nRenommé, supprimé, ou disque débranché.');
});

test('une lecture partie avant le choix d’un dossier, et arrivée après, ne le fait pas disparaître de la puce', async t => {
  let lente;
  const { puce, dit } = monter(t, route => {
    if (route === 'files/choose') return { path: 'F:\\site' };
    return route === 'agent/workspace' ? vueDe('site') : new Promise(rendre => (lente = rendre));
  });
  const lecture = puce.lire();
  await attendre(0);
  assert.equal(await puce.choisir(), true);
  assert.equal(dit(), 'site');
  lente(vueDe(''));
  await lecture;
  assert.equal(dit(), 'site');
});

test('un modèle distant avec l’agent s’annonce une fois par dossier et par service', () => {
  const claude = { name: 'Claude', host: 'api.anthropic.com', leaves: true };
  const vue = { agent: true, workspace: { name: 'phare', path: 'F:\\phare' }, avertis: [] };
  assert.deepEqual(annonceDistante(vue, claude), {
    service: 'api.anthropic.com',
    dossier: 'F:\\phare',
    images: false,
    faite: false,
    phrase: 'Avec Claude, ce qu’Axolithe lit dans « phare » part chez ce service.',
  });
  // Déjà annoncée pour ce dossier et ce service : elle ne se redit pas ; un autre dossier, si.
  const dite = { ...vue, avertis: [{ service: 'api.anthropic.com', dossier: 'F:\\phare' }] };
  assert.equal(annonceDistante(dite, claude).faite, true);
  assert.equal(annonceDistante({ ...dite, workspace: null }, claude).faite, false);
  assert.equal(annonceDistante({ ...dite, workspace: null }, claude).phrase, 'Avec Claude, ce qu’Axolithe lit sur cet ordinateur part chez ce service.');
  assert.equal(annonceDistante(dite, { ...claude, host: 'openrouter.ai' }).faite, false);
  // Rien à dire : l’Agent éteint, le modèle de cet ordinateur, un serveur de la maison.
  assert.equal(annonceDistante({ ...vue, agent: false }, claude), null);
  assert.equal(annonceDistante(vue, null), null);
  assert.equal(annonceDistante(vue, { ...claude, leaves: false }), null);
});

test('un modèle distant qui voit les images annonce aussi la copie de vos créations, même déjà annoncé avant elle', () => {
  const claude = { name: 'Claude', host: 'api.anthropic.com', leaves: true, vision: true };
  const service = claude.host,
    vue = { agent: true, workspace: { name: 'phare', path: 'F:\\phare' }, avertis: [{ service, dossier: 'F:\\phare' }] };
  const { faite, images, phrase } = annonceDistante(vue, claude);
  assert.deepEqual([faite, images], [false, true]);
  assert.equal(phrase, 'Avec Claude, ce qu’Axolithe lit dans « phare » et une copie réduite de vos créations partent chez ce service.');
  const dites = { ...vue, avertis: [...vue.avertis, { service, images: true }] };
  assert.equal(annonceDistante(dites, claude).faite, true);
  // Un autre dossier : ce que l'agent y lit reste à dire.
  assert.equal(annonceDistante({ ...dites, workspace: null }, claude).faite, false);
  // L'Agent éteint, les créations partent quand même ; le dire ne dit rien de ce que l'agent lirait.
  const eteint = annonceDistante({ ...vue, agent: false }, claude);
  assert.deepEqual([eteint.faite, eteint.dossier, eteint.phrase], [false, null, 'Avec Claude, une copie réduite de vos créations part chez ce service.']);
  const seule = [{ service, images: true }];
  assert.equal(annonceDistante({ ...vue, agent: false, avertis: seule }, claude).faite, true);
  assert.equal(annonceDistante({ ...vue, workspace: null, avertis: seule }, claude).faite, false);
  // Ce que le serveur dit n'est pas encore lu : rien n'est annoncé, et il garde les copies.
  assert.equal(annonceDistante(null, claude), null);
});

/** Le panneau de la puce, ouvert ; ses lignes, et ce qu'elles font. */
const rangs = menu => menu.querySelectorAll('.rang').map(rang => rang.textContent);
const leRang = (menu, mot) => menu.querySelectorAll('.rang').find(rang => rang.textContent === mot);

test('hors d’un projet : les derniers dossiers sont à un clic, et celui qu’on prend est à la conversation neuve', async t => {
  let reserves = 0;
  const vue = () => ({ ...vueDe(''), derniers: [{ name: 'Recettes', path: 'F:\\Recettes' }, { name: 'Factures', path: 'F:\\Factures' }] }),
    ui = monter(t, () => vue(), { reserver: () => (reserves++, ui.montrer('inbox', 'neuve'), 'neuve') });
  ui.montrer('inbox', '');
  await ui.puce.lire();
  ui.bouton.onclick();
  await attendre();
  assert.deepEqual(rangs(ui.menu()), ['Choisir un dossier', 'Recettes', 'Factures']);
  leRang(ui.menu(), 'Recettes').click();
  await attendre();
  assert.equal(reserves, 1);
  assert.deepEqual(ui.demandes.find(([route]) => route === 'agent/workspace')[1], { project: 'inbox', conversation: 'neuve', path: 'F:\\Recettes' });
});

test('« En faire un projet » dans la puce : les numéros sont dits avant, grisé pendant une réponse, absent sans rien de fait ou dans un projet', async t => {
  let refus = '',
    phrase = 'Sa prise prendra le numéro 1 dans « Recettes ».',
    vue = vueDe('Recettes');
  const faits = [],
    projets = { refus: () => refus, numeros: async () => phrase, faire: async id => void faits.push(id) },
    ui = monter(t, () => vue, { projets }),
    ouvrir = async () => {
      await ui.puce.lire();
      ui.puce.fermer();
      ui.bouton.onclick();
      await attendre();
      await attendre();
      return ui.menu();
    };
  leRang(await ouvrir(), 'En faire un projet').click();
  await attendre();
  assert.equal(ui.menu().querySelector('.menu-dossier-numeros').textContent, phrase);
  assert.deepEqual(faits, []);
  ui.menu().querySelectorAll('.menu-dossier-gestes .bouton').at(-1).click();
  await attendre();
  assert.deepEqual(faits, ['c1']);
  // Rien à dire : c'est fait tout de suite.
  phrase = '';
  leRang(await ouvrir(), 'En faire un projet').click();
  await attendre();
  await attendre();
  assert.deepEqual(faits, ['c1', 'c1']);
  refus = 'Pendant une génération…';
  const grise = leRang(await ouvrir(), 'En faire un projet');
  assert.deepEqual([grise.getAttribute('aria-disabled'), grise.dataset.tip], ['true', refus]);
  grise.click();
  await attendre();
  assert.equal(faits.length, 2);
  vue = vueDe('');
  assert.equal(leRang(await ouvrir(), 'En faire un projet'), undefined, 'rien de fait encore');
  vue = { ...vueDe(''), travail: 'F:\\Axolithe\\travaux\\recettes' };
  assert.ok(leRang(await ouvrir(), 'En faire un projet'));
  ui.montrer('p1');
  assert.equal(leRang(await ouvrir(), 'En faire un projet'), undefined, 'il est déjà dans un projet');
});

test('la conversation neuve prend en commençant l’identifiant réservé par son dossier, une seule fois, et seulement hors d’un projet', () => {
  const state = { conversationId: null, projectId: 'inbox' };
  assert.equal(montree(state), '');
  const id = reserver(state);
  assert.deepEqual([reserver(state), montree(state)], [id, id]);
  // Dans un projet, une autre conversation neuve : ce dossier n'est pas le sien.
  assert.notEqual(idNeuf({ ...state, projectId: 'p1' }), id);
  assert.equal(idNeuf(state), id);
  assert.notEqual(idNeuf(state), id);
  assert.equal(montree({ ...state, conversationId: 'c1', reservee: id }), 'c1');
});

test('« Il ne demande plus rien » : la puce et son panneau le disent, « Redemander » en revient', async t => {
  let niveaux = { local: 'tout-autoriser' };
  const ui = monter(t, (route, corps) => {
    if (route === 'agent/settings') niveaux = corps.redemander ? {} : { [corps.fournisseur]: corps.niveau };
    return { ...vueDe('Recettes'), fournisseur: { cle: 'local', proche: true }, niveaux };
  });
  await ui.puce.lire();
  assert.match(ui.bouton.title, /\nIl ne demande plus rien\.$/);
  ui.bouton.onclick();
  await attendre();
  const redemander = () => ui.menu().querySelectorAll('.bouton').find(bouton => bouton.textContent === 'Redemander');
  assert.equal(redemander().dataset.tip, 'Il demandera de nouveau, comme avant.');
  redemander().click();
  await attendre();
  assert.deepEqual(ui.demandes.at(-1), ['agent/settings', { project: 'inbox', conversation: 'c1', fournisseur: 'local', redemander: true }]);
  assert.equal(redemander(), undefined);
  assert.doesNotMatch(ui.bouton.title, /plus rien/);
  // Depuis la question (chat/demandes/accords.mjs).
  assert.equal(await ui.puce.niveler('local', { niveau: 'tout-autoriser' }), true);
  assert.match(ui.bouton.title, /plus rien/);
});

test('la ligne du fil : « Redemander », puis qu’il demandera de nouveau', async t => {
  poserPage(t);
  let garde = false;
  const ligne = ligneDuPermis({ redemander: async () => garde }),
    dit = () => [ligne.children[0].className.includes('non-vu'), ligne.textContent];
  assert.deepEqual(dit(), [true, 'Il ne demande plus rien.Redemander']);
  ligne.querySelector('.bouton').click();
  await attendre();
  assert.deepEqual([dit(), ligne.querySelector('.bouton').disabled], [[true, 'Il ne demande plus rien.Redemander'], false], 'pas gardé : rien ne change');
  garde = true;
  ligne.querySelector('.bouton').click();
  await attendre();
  assert.deepEqual(dit(), [false, 'Il vous demandera de nouveau.']);
});
