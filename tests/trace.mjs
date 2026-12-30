/** Ce qu'Axolithe fait pendant une réponse et ce qu'il a fait : sa ligne, son logo, la frise, ses étapes sous elle (public/chat/trace/). */
import assert from 'node:assert/strict';
import test from 'node:test';
import { traceDeReponse } from '../public/chat/trace/trace.mjs';
import { vitesseDite, vitessesLues } from '../public/chat/trace/reflexion.mjs';
import { attendre, poserPage } from './fixtures/page.mjs';
import { dite, lignesDe, poserLaReponse } from './fixtures/trace.mjs';

/** Une réponse avec son horloge : `a(ms)` l'avance, et la seconde passe si la trace l'attend. */
function reponse(t, outils = {}) {
  poserPage(t);
  let heure = 0,
    battre = null,
    logo = null;
  const demandes = [],
    dits = [];
  const trace = traceDeReponse({
    outils: { dire: erreur => dits.push(erreur), quandChange: () => {}, ...outils },
    now: () => heure,
    every: faire => {
      battre = faire;
      return () => (battre = null);
    },
    anime: (toile, etat, { vitesse = null, part = null } = {}) => (logo = [etat, vitesse && Math.round(vitesse), part]),
  });
  const posee = poserLaReponse(trace);
  return {
    trace,
    ...posee,
    demandes,
    dits,
    a(ms) {
      heure = ms;
      battre?.();
    },
    bat: () => Boolean(battre),
    clic: () => trace.ligne.click(),
    /** Le temps qu'elle dit, et les vitesses montrées. */
    duree: () => trace.ligne.querySelector('.reflexion-duree').textContent,
    vitesses: () =>
      trace.ligne.querySelector('.reflexion-vitesses').hidden
        ? null
        : trace.ligne.querySelectorAll('.reflexion-vitesses span').map(part => (part.hidden ? null : part.textContent.replace(/\s/g, ' ') + (part.classList.contains('en-cours') ? ' *' : ''))),
    /** Ce que fait son logo : son état, sa vitesse, son avancée ; rien : il n'y en a pas. */
    logo: () => logo,
    /** Les traits de la frise, montrée ou non : leur sorte et leur part. */
    frise: () => trace.ligne.querySelector('.frise').children.map(trait => [trait.dataset.trait, +trait.style.flexGrow]),
    friseVue: () => !trace.ligne.querySelector('.frise').hidden,
    /** Chaque ligne de la trace : son verbe, ce qu'elle vise, son bout, et si elle est ouverte. */
    lignes: () => (lignesDe(trace).length ? lignesDe(trace).map(etapeDite) : null),
    /** Ce que dit la ligne d'Axolithe. */
    dit: () => dite(trace),
    puits: rang => lignesDe(trace)[rang].querySelector('.puits'),
  };
}
const etapeDite = element =>
  element.querySelector('.ligne-verbe')
    ? [element.querySelector('.ligne-verbe').textContent, element.querySelector('.ligne-objet').textContent, element.querySelector('.ligne-bout').textContent, element.querySelector('.ligne').getAttribute('aria-expanded') === 'true'].filter(part => part !== false)
    : element.textContent;

const retenu = { genre: 'retient', ms: 0, resume: 'Réponses courtes', souvenir: { id: 'm1', texte: 'Réponses courtes', ou: 'partout' } },
  pense = { genre: 'pense', ms: 4000, resume: 'Un phare.' },
  lit = { genre: 'lit', ms: 300, resume: 'a.rs' },
  commande = { genre: 'commande', ms: 3000, resume: 'npm test' };
const appel = (id, genre, args, resultat) => ({ id, genre, nom: genre, arguments: JSON.stringify(args), resultat, image: null });

test('pendant qu’il travaille : son logo, ce qu’il fait en ce moment, le temps, d’une ligne ; la trace ne s’ouvre qu’en la cliquant', t => {
  const r = reponse(t);
  r.trace.commencer();
  assert.deepEqual([r.logo(), r.duree(), r.trace.ligne.disabled, r.dit()], [['lit', null, null], '0 s', true, ['Lit', 'votre message']], 'rien à ouvrir encore');
  r.a(1000);
  r.trace.montrer([pense], { ...commande, ms: 0 }, 4000);
  assert.deepEqual([r.dit(), r.logo()[0]], [['Lance', 'npm test'], 'ecrit']);
  assert.deepEqual([r.lignes(), r.friseVue()], [null, false], 'la trace reste fermée, la frise attend la fin');
  assert.deepEqual([r.trace.ligne.disabled, r.trace.ligne.getAttribute('aria-expanded')], [false, 'false']);
  r.a(4000);
  assert.equal(r.duree(), '7 s', 'le temps avance');
  // Ouverte, l'étape qui se fait est dans la trace : elle n'est plus dite deux fois ; la frise prend la place.
  r.clic();
  assert.deepEqual([r.trace.ligne.getAttribute('aria-expanded'), r.dit(), r.friseVue()], ['true', 'fini', true]);
  assert.deepEqual(r.lignes(), [['Pensé', 'Un phare.', '4 s'], ['Lance', 'npm test', '3 s', true]]);
  r.clic();
  assert.deepEqual([r.lignes(), r.dit(), r.friseVue()], [null, ['Lance', 'npm test'], false]);
});

test('pendant qu’il écrit, sa ligne dit aussi dans quel dossier ; rien quand aucun n’est choisi, ni pour un fichier d’ailleurs', t => {
  let choisi = { name: 'Recettes', path: 'F:\\Documents\\Recettes' };
  const r = reponse(t, { dossier: () => choisi?.path ?? '', choisi: () => choisi }),
    ou = resume => {
      r.trace.montrer([], { genre: 'ecrit', ms: 0, resume }, 1000);
      const dit = r.trace.ligne.querySelector('.reflexion-ou');
      return dit.hidden ? '' : `${dit.textContent} ${dit.dataset.tip}`;
    };
  r.trace.commencer();
  assert.equal(ou('automne.md'), 'dans «\u00a0Recettes\u00a0» F:\\Documents\\Recettes');
  assert.equal(ou('F:\\Documents\\Recettes\\automne.md'), 'dans «\u00a0Recettes\u00a0» F:\\Documents\\Recettes');
  assert.equal(ou('F:\\Ailleurs\\automne.md'), '');
  choisi = null;
  assert.equal(ou('recettes/automne.md'), '');
});

test('les fichiers du projet se nomment depuis son dossier, dans la trace, sur sa ligne et dans la frise ; la bulle dit le chemin entier', t => {
  const racine = 'F:\\Projets\\site-vitrine',
    r = reponse(t, { dossier: () => racine });
  r.trace.commencer();
  r.trace.montrer([{ ...lit, resume: racine + '\\css\\style.css' }], { genre: 'ecrit', ms: 0, resume: racine + '\\index.html' }, 1000);
  assert.deepEqual(r.dit(), ['Écrit', 'index.html']);
  const fait = r.trace.ligne.querySelector('.reflexion-objet');
  fait.dire('pointerover');
  assert.equal(fait.dataset.tip, racine + '\\index.html');
  r.clic();
  assert.equal(r.trace.ligne.querySelector('[data-trait]').dataset.tip, 'Lu · css/style.css · < 1 s');
  assert.deepEqual(r.lignes().map(ligne => ligne.slice(0, 2)), [['Lu', 'css/style.css'], ['Écrit', 'index.html']]);
  const objet = lignesDe(r.trace)[0].querySelector('.ligne-objet');
  objet.dire('pointerover');
  assert.equal(objet.dataset.tip, racine + '\\css\\style.css');
});

test('finie, la réponse ne montre que ses mots, et sous eux son temps et la frise ; le logo s’en va, rien ne bat plus', t => {
  const r = reponse(t);
  r.trace.commencer();
  r.trace.montrer([pense], { ...commande, ms: 0 }, 4000);
  assert.equal(r.bat(), true);
  r.a(3000);
  r.trace.finir([pense, commande]);
  assert.deepEqual([r.bat(), r.dit(), r.friseVue(), r.lignes(), r.logo()[0], r.duree()], [false, 'fini', true, null, 'parti', '7 s']);
  r.clic();
  assert.deepEqual(r.lignes(), [['Pensé', 'Un phare.', '4 s'], ['Lancé', 'npm test', '3 s']]);
  // Ratée, son geste le dit.
  const ratee = reponse(t);
  ratee.trace.commencer();
  ratee.trace.finir([pense], { rate: true });
  ratee.trace.finir();
  assert.equal(ratee.logo()[0], 'perdu');
  // Relue sans étape, il n'y a rien à ouvrir, et pas de logo : il était déjà parti.
  const vide = reponse(t);
  vide.trace.relire({ etapes: [], bilan: { ms: 900 } });
  assert.deepEqual([vide.trace.ligne.disabled, vide.duree(), vide.frise(), vide.logo(), vide.trace.ligne.querySelector('.vif')], [true, '1 s', [], null, null]);
  // Une conversation d'avant qui n'a rien gardé de cette réponse : pas de ligne vide.
  const ancienne = reponse(t);
  ancienne.trace.relire({ etapes: [], bilan: null });
  assert.equal(ancienne.dit(), null);
});

test('finie, sa ligne dit s’il a essayé ce qu’il a changé : la marque et sa commande en bulle, jamais pendant qu’il travaille', t => {
  const r = reponse(t);
  const marque = () => r.trace.ligne.querySelector('.reflexion-essai');
  const ecrit = { genre: 'ecrit', ms: 1, resume: 'a.py', plus: 1, moins: 0 },
    lance = { genre: 'commande', ms: 1, resume: 'pytest -q\necho fin', essai: true };
  r.trace.commencer();
  r.trace.montrer([ecrit, lance], null, 2);
  assert.ok(marque().hidden);
  r.trace.finir([ecrit, lance]);
  assert.equal(marque().hidden, false);
  assert.equal(marque().textContent, 'essayé');
  assert.equal(marque().dataset.tip, 'Lancé après son dernier changement, sans erreur :\npytest -q …');
  r.trace.finir([ecrit, { ...lance, issue: 'echec' }]);
  assert.equal(marque().textContent, 'dernier essai raté');
  assert.ok(marque().querySelector('.signe.rate'));
  r.trace.finir([ecrit]);
  assert.ok(marque().hidden);
});

test('le temps d’une réponse est celui du serveur ; il s’arrête quand Axolithe vous attend, et rien n’est inventé quand il n’est pas connu', t => {
  const r = reponse(t);
  r.trace.commencer();
  r.a(5000);
  r.trace.montrer([pense], { genre: 'attend', ms: 0, resume: 'npm test', accord: true }, 4200);
  assert.deepEqual([r.duree(), r.dit()], ['4 s', null], 'il vous attend : la demande suffit, pas de ligne');
  r.a(65_000);
  assert.equal(r.duree(), '4 s');
  r.trace.montrer([pense, { genre: 'attend', ms: 60_000, resume: 'npm test' }], { ...commande, ms: 0 });
  r.a(67_000);
  assert.deepEqual([r.duree(), r.dit(), r.logo()[0]], ['6 s', ['Lance', 'npm test'], 'ecrit']);
  // Son bilan, à la fin, l'emporte.
  r.trace.finir([pense, commande]);
  r.trace.bilan({ ms: 72_000 });
  assert.equal(r.duree(), '1 min 12');
  // Une conversation d'avant n'a pas gardé son temps.
  const ancienne = reponse(t);
  ancienne.trace.relire({ etapes: [pense] });
  assert.equal(ancienne.duree(), '');
});

test('la frise : un trait par étape, large comme son temps ; celui qui se fait est vivant, un trait pâle dit qu’il en reste', t => {
  const r = reponse(t);
  r.trace.commencer();
  r.a(1000);
  r.trace.montrer([pense, lit], { ...commande, ms: 3000 });
  r.clic();
  assert.deepEqual(r.frise(), [['pense', 4000], ['agit', 300], ['vif', 3000], ['reste', 2000]]);
  const [premier] = r.trace.ligne.querySelector('.frise').children;
  assert.equal(premier.dataset.tip, 'Pensé · 4 s');
  r.a(10_000);
  assert.deepEqual(r.frise().slice(2), [['vif', 12_000], ['reste', 4075]]);
  assert.equal(r.trace.ligne.querySelector('.frise').children[0], premier, 'les traits faits restent les mêmes');
  // À peine commencée, elle a déjà de quoi se voir ; l'attente est pointillée, un raté est coupé.
  r.trace.montrer([pense, { ...commande, issue: 'echec', code: 1 }], { genre: 'attend', ms: 0, resume: 'rm a', accord: true });
  assert.deepEqual(r.frise(), [['pense', 4000], ['rate', 3000], ['attend', 50], ['reste', 2000]]);
  // Un raté tient trois places : son trou ne pousse pas les premières étapes dehors.
  const barre = r.trace.ligne.querySelector('.frise');
  barre.style.setProperty = (nom, valeur) => (barre.style[nom] = valeur);
  r.trace.finir([pense, { ...commande, issue: 'echec', code: 1 }, { ...lit, issue: 'echec' }]);
  assert.equal(barre.style['--etapes'], '7');
  r.trace.finir([pense, { genre: 'genere', ms: 48_000, resume: 'Krea 2' }]);
  assert.deepEqual([r.frise(), barre.style['--etapes']], [[['pense', 4000], ['cree', 48_000]], '2']);
});

test('entre deux états, la page ouvre une pensée quand la réflexion commence et la ferme à ses mots ; le serveur a le dernier mot', t => {
  const r = reponse(t);
  r.trace.commencer();
  // Le serveur n'a pas encore dit les étapes, ou envoie autre chose qu'une liste : aucune pensée n'est inventée.
  r.trace.pense();
  r.trace.montrer(undefined, commande);
  assert.deepEqual([r.trace.ligne.disabled, r.dit()], [true, ['Lit', 'votre message']]);
  r.trace.montrer([], null);
  r.a(1000);
  r.trace.pense();
  r.trace.pensee('L’utilisateur demande un plan.\n\nUn scénario simple.');
  r.trace.pense();
  assert.deepEqual(r.dit(), ['Pense', 'Un scénario simple.'], 'on suit où il en est');
  r.a(5000);
  r.trace.reponse();
  r.trace.reponse();
  assert.deepEqual([r.dit(), r.logo()[0]], [['Écrit', 'sa réponse'], 'ecrit']);
  r.clic();
  assert.deepEqual(r.frise(), [['pense', 4000], ['reste', 2000]]);
  r.trace.montrer([{ ...pense, ms: 4100 }], null);
  assert.deepEqual(r.frise()[0], ['pense', 4100], 'celle du serveur remplace celle de la page');
  r.clic();
  // Pendant une étape, une réflexion n'en ouvre pas une autre.
  r.trace.montrer([pense], { ...lit, ms: 0 });
  r.trace.pense();
  assert.equal(r.dit()[0], 'Lit');
  // Arrêtée pendant une pensée que le serveur n'a pas dite : elle reste, avec son temps et son texte.
  r.trace.montrer([pense], null);
  r.trace.pense();
  r.trace.pensee('Encore un mot.');
  r.a(8000);
  r.trace.finir();
  r.clic();
  assert.deepEqual(r.lignes(), [['Pensé', 'Un phare.', '4 s'], ['Pensé', 'Encore un mot.', '3 s']]);
  r.trace.pense();
  assert.equal(r.lignes().length, 2, 'finie, plus rien ne s’ouvre');
});

test('une pensée se lit entière en ouvrant sa ligne ; celle qui n’a pas gardé son texte ne s’ouvre pas', t => {
  const r = reponse(t);
  r.trace.commencer();
  r.trace.montrer([], { ...pense, ms: 0 });
  r.trace.pensee('Un phare.\nHorizon bas.');
  r.trace.penseeFinie('Un phare.\nHorizon bas.');
  r.trace.montrer([pense, { genre: 'pense', ms: 900, resume: 'Jetée.' }], null);
  r.clic();
  const [premiere, seconde] = lignesDe(r.trace).map(ligne => ligne.querySelector('button'));
  assert.deepEqual([premiere.disabled, seconde.disabled], [false, true]);
  premiere.click();
  assert.deepEqual(r.puits(0).querySelectorAll('p').map(ligne => ligne.textContent), ['Un phare.', 'Horizon bas.']);
  // Vous l'avez ouverte : elle le reste quand la suite arrive, et quand la réponse finit.
  r.trace.montrer([pense, { genre: 'pense', ms: 900, resume: 'Jetée.' }], { ...lit, ms: 0 });
  r.trace.finir([pense, { genre: 'pense', ms: 900, resume: 'Jetée.' }, lit]);
  assert.equal(lignesDe(r.trace)[0].querySelector('button'), premiere);
  assert.equal(r.puits(0).querySelectorAll('p').length, 2);
  premiere.click();
  assert.equal(r.puits(0), null);
});

test('la dernière étape qui montre ce qu’elle fait est ouverte jusqu’à ce que la suivante ait de quoi montrer ; votre choix l’emporte', t => {
  const r = reponse(t);
  r.clic();
  r.trace.commencer();
  r.trace.montrer([pense], { ...commande, ms: 0, appel: 'a', sortie: 'ok 1' });
  assert.equal(r.lignes()[1][3], true);
  r.trace.sortie('a', '\nok 2');
  r.trace.sortie('autre', '\njamais');
  assert.deepEqual(r.puits(1).querySelectorAll('div').filter(ligne => ligne.parentElement.classList.contains('journal')).map(ligne => ligne.textContent), ['$ npm test', 'ok 1', 'ok 2']);
  // Une lecture ne montre rien d'elle-même : la commande reste ouverte derrière elle.
  r.trace.montrer([pense, commande], { ...lit, ms: 0 });
  assert.deepEqual(r.lignes().map(ligne => ligne[3] === true), [false, true, false]);
  // Un allègement commence : c'est lui qu'on regarde.
  const allege = { genre: 'allege', ms: 0, resume: '', compact: { avant: 118_000, apres: 31_000 } };
  r.trace.montrer([pense, commande, lit], allege);
  assert.deepEqual(r.lignes().map(ligne => ligne[3] === true), [false, false, false, true]);
  // Vous le repliez : il le reste.
  lignesDe(r.trace)[3].querySelector('button').click();
  r.a(2000);
  assert.deepEqual(r.lignes().map(ligne => ligne[3] === true), [false, false, false, false]);
  // À la fin, ce qui s'était ouvert tout seul se replie.
  const s = reponse(t);
  s.clic();
  s.trace.commencer();
  s.trace.montrer([], { ...commande, ms: 0 });
  s.trace.finir([commande]);
  assert.deepEqual(s.lignes(), [['Lancé', 'npm test', '3 s']]);
});

test('ce qu’une étape a fait exactement se lit au serveur, une seule fois ; s’il ne répond pas, il le dit et la ligne reste fermée', async t => {
  const demandes = [];
  let refuse = true;
  const r = reponse(t, {
    lire: async (id, genre) => {
      demandes.push([id, genre]);
      if (refuse) throw new Error('Le serveur ne répond pas.');
      return appel(id, genre, { path: 'a.rs' }, '1: fn main() {}');
    },
  });
  r.trace.relire({ etapes: [{ ...lit, appel: 'a1' }], bilan: { ms: 900 } });
  r.clic();
  const bouton = lignesDe(r.trace)[0].querySelector('button');
  bouton.click();
  await attendre();
  assert.deepEqual([r.dits, r.puits(0)], [['Le serveur ne répond pas.'], null]);
  refuse = false;
  bouton.click();
  await attendre();
  assert.equal(r.puits(0).textContent, 'fn main() {}');
  bouton.click();
  bouton.click();
  await attendre();
  assert.deepEqual([demandes.length, r.puits(0).textContent], [2, 'fn main() {}']);
});

test('une commande qui finit garde ce qu’elle montrait jusqu’à ce que son contenu entier arrive ; sans lui, elle le garde', async t => {
  for (const repond of [true, false]) {
    const demandes = [],
      r = reponse(t, { lire: async id => (demandes.push(id), repond ? appel(id, 'commande', { command: 'npm test' }, 'ok 1\nok 2\nok 3') : Promise.reject(new Error('non'))) });
    r.clic();
    r.trace.commencer();
    r.trace.montrer([], { ...commande, ms: 0, appel: 'a', sortie: 'ok 1' });
    const puits = r.puits(0);
    r.trace.montrer([{ ...commande, appel: 'a' }], { ...lit, ms: 0 });
    assert.equal(r.puits(0), puits, 'elle ne se referme pas entre les deux');
    assert.deepEqual([puits.textContent, r.lignes()[0][3]], ['$ npm testok 1', true]);
    r.a(1000);
    r.a(2000);
    await attendre();
    assert.deepEqual([demandes, r.puits(0), puits.textContent, r.dits], [['a'], puits, repond ? '$ npm testok 1ok 2ok 3' : '$ npm testok 1', []]);
  }
  // Son contenu demandé d'office n'est pas venu : un clic le redemande.
  let refuse = true;
  const u = reponse(t, { lire: async id => (refuse ? Promise.reject(new Error('non')) : appel(id, 'commande', { command: 'npm test' }, 'ok 1')) });
  u.trace.commencer();
  u.trace.montrer([{ ...commande, appel: 'a' }], null);
  u.clic();
  await attendre();
  refuse = false;
  lignesDe(u.trace)[0].querySelector('button').click();
  await attendre();
  assert.deepEqual([u.puits(0)?.textContent, u.dits], ['$ npm testok 1', []]);
  // Pas encore vue (la page arrive en route) : elle s'ouvre quand son contenu est là.
  const s = reponse(t, { lire: async id => appel(id, 'commande', { command: 'npm test' }, 'ok 1') });
  s.clic();
  s.trace.montrer([{ ...commande, appel: 'a' }], null);
  assert.equal(s.puits(0), null);
  await attendre();
  assert.equal(s.puits(0).textContent, '$ npm testok 1');
});

test('une étape refusée ne s’ouvre pas ; l’outil inventé est dit raté ; tant qu’il vous attend, il n’y a pas de ligne', t => {
  const r = reponse(t);
  r.trace.relire({ etapes: [{ ...commande, resume: 'rm a', issue: 'refuse' }, { genre: 'inconnu', ms: 0, resume: 'danse', issue: 'echec' }, { genre: 'attend', ms: 9000, resume: 'rm a' }] });
  r.clic();
  assert.deepEqual(r.lignes(), [['Lancer', 'rm a', 'Refusé'], ['Appelé', 'un outil qui n’existe pas', 'Échec']]);
  assert.ok(lignesDe(r.trace).every(ligne => ligne.querySelector('button').disabled));
  assert.ok(lignesDe(r.trace)[0].classList.contains('barree'));
  const s = reponse(t);
  s.trace.commencer();
  // Ce qu'Axolithe attend de vous est posé à côté : un accord, une réponse.
  for (const plus of [{ reponse: true }, { accord: true }]) {
    s.trace.montrer([], { genre: 'attend', ms: 0, resume: 'npm test', ...plus });
    assert.equal(s.dit(), null, Object.keys(plus)[0]);
  }
  s.trace.montrer([], { genre: 'attend', ms: 0, resume: 'son tour' });
  assert.deepEqual([s.dit(), s.logo()[0]], [['Attend', 'son tour'], 'repos']);
  // Une création qui attend derrière une autre : son cadre le dit, l'étape reste dans la trace dépliée.
  s.clic();
  s.trace.montrer([], { genre: 'attend', ms: 0, resume: 'la fin de la création', appel: 'a1' });
  assert.deepEqual([s.dit(), s.lignes()], [null, [['Attend', 'la fin de la création', '< 1 s']]]);
  s.trace.montrer([], { genre: 'attend', ms: 0, resume: 'la fin de la création' });
  s.clic();
  // Toutes les réponses en pause, sans création à elle : rien d'autre ne le dit.
  assert.deepEqual(s.dit(), ['Attend', 'la fin de la création']);
});

test('ce qu’aucune étape ne dit, sa ligne le dit quand même : il crée, il suit ses sous-agents, il lit, il écrit un film ou sa réponse', t => {
  const r = reponse(t);
  r.trace.commencer();
  r.trace.montrer([pense], { genre: 'genere', ms: 0, resume: 'Krea 2', appel: 'a1', quoi: 'l’image' });
  assert.deepEqual([r.dit(), r.logo()[0]], [['Crée', 'l’image'], 'ecrit']);
  // Le modèle de sa création se charge d'abord, comme son cadre le dit.
  r.trace.creationSeCharge(true);
  assert.deepEqual(r.dit(), ['Charge', 'Krea 2']);
  r.trace.creationSeCharge(false);
  assert.deepEqual(r.dit(), ['Crée', 'l’image']);
  r.trace.montrer([pense], { genre: 'delegue', ms: 0, resume: '4 sous-agents', appels: ['s1'] });
  assert.deepEqual(r.dit(), ['Suit', 'ses sous-agents']);
  r.trace.montrer([pense], null);
  r.trace.occupe(['Écrit', 'les plans du film']);
  assert.deepEqual(r.dit(), ['Écrit', 'les plans du film']);
  r.trace.occupe(null);
  assert.deepEqual([r.dit(), r.logo()[0]], [['Lit', 'votre message'], 'lit']);
  // Il lit ce que son geste a rendu ; dès que son moteur dit qu'il écrit, la ligne le dit aussi.
  r.trace.montrer([pense, commande], null);
  assert.deepEqual([r.dit(), r.logo()[0]], [['Lit', 'la suite'], 'lit']);
  r.trace.vitesses(null, { total: 900, processed: 300, cache: 0, time_ms: 100 });
  assert.deepEqual(r.dit(), ['Lit', 'la suite']);
  r.trace.vitesses({ prompt_per_second: 3000, predicted_n: 5, predicted_per_second: 40 });
  assert.deepEqual([r.dit(), r.logo()[0]], [['Écrit', 'sa réponse'], 'ecrit']);
});

test('les tokens par seconde : en direct, puis en moyenne ; un seul quand le fournisseur ne donne pas l’autre', t => {
  assert.deepEqual([vitesseDite(58), vitesseDite(1760).replace(/\s/g, ' '), vitesseDite(60.6)], ['58', '1 760', '61']);
  assert.deepEqual(vitessesLues({ prompt_per_second: 0, predicted_per_second: 61 }), { lus: null, ecrits: 61 });
  for (const rien of [null, undefined, {}, { prompt_per_second: 'vite' }, { predicted_per_second: -1 }]) assert.equal(vitessesLues(rien), null);
  const r = reponse(t),
    places = () => r.trace.ligne.querySelectorAll('.reflexion-vitesses b').map(nombre => nombre.style.minWidth);
  r.trace.commencer();
  r.trace.vitesses(undefined);
  r.trace.vitesses({});
  assert.equal(r.vitesses(), null, 'rien avant qu’elles soient connues');
  // Il lit : son avancée, et rien d'écrit encore.
  r.trace.vitesses(undefined, { processed: 3000, total: 9000, cache: 1000, time_ms: 1000 });
  assert.deepEqual(r.vitesses(), ['2 000 *', '–']);
  assert.deepEqual(r.logo(), ['lit', 2000, 3000 / 9000], 'son logo lit à cette vitesse, jusque-là');
  // Il écrit ; une vitesse qu'un morceau ne dit pas garde la dernière.
  r.trace.vitesses({ prompt_per_second: 3200.4, predicted_per_second: 70 });
  r.trace.vitesses({ predicted_per_second: 73.2 });
  assert.deepEqual([r.vitesses(), r.logo()], [['3 200', '73 *'], ['ecrit', 73, null]]);
  // Il lance une commande : elles restent, grises toutes les deux, à la même place (leur largeur reste réservée).
  r.trace.montrer([pense], { ...commande, ms: 0 });
  assert.deepEqual([r.vitesses(), r.logo(), places()], [['3 200', '73'], ['ecrit', 73, null], ['5ch', '2ch']]);
  // Elle est finie : il relit, sans qu'on sache encore où il en est (un modèle en ligne ne le dira pas).
  r.trace.montrer([pense, commande], null);
  assert.deepEqual(r.logo(), ['lit', null, null]);
  // Il lit la suite : ce qu'il a écrit juste avant reste dit ; un premier jeton n'a pas de vitesse.
  r.trace.vitesses(undefined, { processed: 3000, total: 9000, cache: 1000, time_ms: 500 });
  assert.deepEqual([r.vitesses(), places()], [['4 000 *', '73'], ['5ch', '2ch']]);
  r.trace.vitesses({ prompt_per_second: 3200, predicted_n: 1, predicted_per_second: 1_000_000 });
  assert.deepEqual(r.vitesses(), ['3 200', '73 *']);
  // Fini : la moyenne, et plus rien ne la change.
  r.trace.finir([pense, commande]);
  r.trace.bilan({ ms: 42_000, lus: 3000, ecrits: 71 });
  r.trace.vitesses({ prompt_per_second: 1, predicted_per_second: 1 });
  assert.deepEqual([r.vitesses(), r.duree(), places()], [['3 000', '71'], '42 s', ['5ch', '2ch']], 'toujours là, au même endroit, plus aucune n’est allumée');
  const distant = reponse(t);
  distant.trace.relire({ etapes: [], bilan: { ms: 42_000, ecrits: 61 } });
  assert.deepEqual(distant.vitesses(), [null, '61']);
  const muet = reponse(t);
  muet.trace.relire({ etapes: [], bilan: { ms: 42_000 } });
  assert.equal(muet.vitesses(), null);
});

test('une vitesse connue une fois reste dite : la moyenne du serveur pour une page qui revient, la dernière quand la fin n’en dit qu’une', t => {
  const r = reponse(t);
  r.trace.montrer([pense], { ...commande, ms: 0 }, 4000, { lus: 1500, ecrits: 40 });
  assert.deepEqual([r.vitesses(), r.duree()], [['1 500', '40'], '4 s'], 'la page revient pendant une commande');
  r.trace.montrer([pense], null, 4000, { ecrits: 42 });
  assert.deepEqual(r.vitesses(), ['1 500', '42'], 'un modèle en ligne : sa moyenne à chaque passe');
  r.trace.vitesses({ predicted_n: 9, predicted_per_second: 60 });
  r.trace.montrer([pense], { ...commande, ms: 0 }, 5000, { lus: 1400, ecrits: 41 });
  assert.deepEqual(r.vitesses(), ['1 400', '60'], 'ce que le moteur vient de dire l’emporte');
  r.trace.finir([pense]);
  r.trace.bilan({ ms: 6000, ecrits: 50 });
  assert.deepEqual(r.vitesses(), ['1 400', '50']);
});

test('« Attend son tour » ne compte pas dans le temps de la réponse, comme au serveur : il ne recule jamais', t => {
  const r = reponse(t);
  r.trace.commencer();
  r.a(1000);
  r.trace.montrer([], { genre: 'attend', ms: 0, resume: 'son tour' }, 1000);
  r.a(31_000);
  assert.equal(r.duree(), '1 s');
  r.trace.montrer([{ genre: 'attend', ms: 30_000, resume: 'son tour' }], null, 1000);
  r.a(33_000);
  assert.equal(r.duree(), '3 s');
});

test('un tour relu dans sa conversation : ses étapes avec leurs textes et leurs appels, sans rien demander au serveur', t => {
  const r = reponse(t, { lire: () => assert.fail('tout est déjà là') });
  r.trace.relire({
    etapes: [pense, { ...commande, appel: 'a' }, { ...lit, appel: 'b' }],
    pensees: ['Un phare.\nHorizon bas.'],
    appels: [appel('a', 'commande', { command: 'npm test' }, '12 réussis'), appel('b', 'lit', { path: 'a.rs' }, '1: fn')],
    bilan: { ms: 72_000 },
  });
  r.clic();
  for (const ligne of lignesDe(r.trace)) ligne.querySelector('button').click();
  assert.deepEqual([0, 1, 2].map(rang => r.puits(rang).textContent), ['Un phare.Horizon bas.', '$ npm test12 réussis', 'fn']);
});

test('une commande bavarde se suit jusqu’au bout, sans redessiner la trace à chaque mot', t => {
  let dessins = 0;
  const r = reponse(t, { dossier: () => (dessins++, '') });
  r.trace.commencer();
  r.trace.montrer([], { ...commande, ms: 0, appel: 'a', sortie: 'début\n' });
  r.clic();
  dessins = 0;
  for (let rang = 0; rang < 4000; rang++) r.trace.sortie('a', `ligne numéro ${rang}\n`);
  assert.equal(dessins, 1);
  r.a(1000);
  assert.ok(r.puits(0).textContent.endsWith('ligne numéro 3999'));
  r.trace.sortie('a', 'encore une\n');
  r.a(2000);
  assert.ok(r.puits(0).textContent.endsWith('encore une'), 'au-delà de ce qu’elle garde, elle avance toujours');
});

test('un modèle en ligne ne dit ni son avancée ni ses vitesses à chaque morceau : la sortie s’allume quand même dès qu’il écrit', t => {
  const r = reponse(t);
  r.trace.commencer();
  r.trace.montrer([], null, 100, { lus: 900, ecrits: 60 });
  assert.deepEqual([r.vitesses(), r.logo()], [['900', '60'], ['lit', null, null]], 'il lit sans doute : rien ne le dit, aucune n’est allumée');
  r.trace.pense();
  assert.deepEqual(r.vitesses(), ['900', '60 *']);
  r.trace.reponse();
  assert.deepEqual([r.vitesses(), r.logo()], [['900', '60 *'], ['ecrit', 60, null]]);
  // Il vous attend, puis il a fini : grises toutes les deux, toujours là.
  r.trace.montrer([], { genre: 'attend', ms: 0, resume: 'npm test', accord: true }, 200);
  assert.deepEqual(r.vitesses(), ['900', '60']);
  r.trace.finir([]);
  assert.deepEqual(r.vitesses(), ['900', '60']);
});

test('au clavier, le même bouton ouvre la trace, la referme, et garde la main jusqu’après la fin', t => {
  const r = reponse(t);
  r.trace.commencer();
  r.trace.montrer([pense], { ...commande, ms: 0 });
  r.trace.ligne.focus();
  r.trace.ligne.click();
  assert.deepEqual([r.lignes().length, document.activeElement === r.trace.ligne], [2, true]);
  r.trace.finir([pense, commande]);
  r.trace.ligne.click();
  assert.deepEqual([r.lignes(), document.activeElement === r.trace.ligne, r.trace.ligne.disabled], [null, true, false]);
  assert.equal(r.trace.ligne.getAttribute('aria-description'), 'Voir ou cacher ce qu’Axolithe a fait');
});

test('ouverte, ses étapes sont en un seul bloc sous sa ligne, dans l’ordre où elles se sont passées ; la réponse ne bouge pas', t => {
  const bascules = [],
    r = reponse(t, { basculee: (ligne, ouverte) => bascules.push([ligne === r.trace.ligne, ouverte]) }),
    [premier] = r.vues,
    second = r.morceau('Le titre est trop discret.');
  r.morceau('C’est fait.');
  premier.body.textContent = 'Je regarde.';
  // Les prises que ses mots nomment restent contre eux.
  second.cited = document.createElement('div');
  second.cited.textContent = '#prise3';
  second.body.after(second.cited);
  r.trace.relire({
    etapes: [pense, lit, { genre: 'ecrit', ms: 200, resume: 'b.css' }, commande, { ...pense, ms: 2000 }, retenu],
    bilan: { ms: 9000 },
  });
  const fermee = [...r.article.children],
    memes = () => r.article.children.length >= fermee.length && fermee.every((element, i) => r.article.children[i] === element);
  assert.equal(fermee.at(-1), r.trace.ligne);
  r.clic();
  assert.deepEqual([memes(), r.article.children.length, r.article.children.at(-1).className], [true, fermee.length + 1, 'trace']);
  assert.deepEqual(r.lignes().map(([verbe]) => verbe), ['Pensé', 'Lu', 'Écrit', 'Lancé', 'Pensé', 'Retenu']);
  // Ce qu'on lit et ce qu'on atteint au clavier après la ligne : ses étapes.
  assert.deepEqual([r.trace.ligne.getAttribute('aria-expanded'), r.trace.ligne.nextElementSibling], ['true', r.article.querySelector('.trace')]);
  r.clic();
  assert.deepEqual([memes(), r.article.children.length, r.lignes()], [true, fermee.length, null]);
  assert.deepEqual(bascules, [[true, true], [true, false]], 'le fil sait qu’il peut avoir à défiler');
});

test('pendant qu’il travaille, ouverte : ses mots arrivent au-dessus de la ligne, ce qu’il fait s’écrit dessous', t => {
  const r = reponse(t),
    ordre = () => r.article.children.filter(un => un.childNodes.length).map(un => (un.classList.contains('trace') ? un.children.map(etapeDite).map(([verbe]) => verbe) : un === r.trace.ligne ? 'sa ligne' : un.textContent));
  r.trace.commencer();
  r.trace.montrer([pense], { ...lit, ms: 0 });
  r.clic();
  r.vues[0].body.textContent = 'Je regarde.';
  assert.deepEqual(ordre(), ['Je regarde.', 'sa ligne', ['Pensé', 'Lit']]);
  const bloc = r.article.querySelector('.trace'),
    [premiere] = bloc.children;
  r.morceau('Le titre est trop discret.');
  r.trace.montrer([pense, lit], null);
  r.trace.pense();
  r.trace.pensee('Je l’agrandis.');
  assert.deepEqual(ordre(), ['Je regarde.', 'Le titre est trop discret.', 'sa ligne', ['Pensé', 'Lu', 'Pense']]);
  // Arrêtée ou ratée, elle garde tout, au même endroit, et ses lignes restent les mêmes.
  r.trace.finir(null, { rate: true });
  assert.deepEqual(ordre(), ['Je regarde.', 'Le titre est trop discret.', 'sa ligne', ['Pensé', 'Lu', 'Pensé']]);
  assert.deepEqual([r.article.querySelector('.trace') === bloc, bloc.children[0] === premiere], [true, true]);
});

test('une vieille conversation, qui n’a que ses appels : toutes ses étapes dans le même bloc, sous sa ligne', t => {
  const r = reponse(t);
  r.vues[0].body.textContent = 'Un phare.';
  r.morceau('Et la nuit.');
  r.trace.relire({ appels: [appel('a', 'commande', { command: 'ls' }, 'a.png'), appel('b', 'lit', { path: 'a.rs' }, '1: fn'), appel('c', 'commande', { command: 'npm test' }, 'ok')] });
  r.clic();
  assert.equal(r.article.querySelectorAll('.trace').length, 1);
  assert.equal(r.article.children.at(-1), r.trace.ligne.nextElementSibling);
  assert.deepEqual(r.lignes().map(([, objet]) => objet), ['ls', 'a.rs', 'npm test']);
});

test('une réponse sans ligne (lancée à la main) ne montre pas d’étapes', t => {
  const r = reponse(t);
  r.trace.ligne.remove();
  r.trace.relire({ etapes: [lit], bilan: { ms: 900 } });
  r.clic();
  assert.deepEqual([r.lignes(), r.article.querySelectorAll('.trace').length], [null, 0]);
});

test('ses sous-agents ont leur place dans la trace, là où il les a lancés', t => {
  poserPage(t);
  const lignes = new Map();
  const r = reponse(t, {
    sousAgent: id => {
      if (!lignes.has(id)) {
        const element = document.createElement('div');
        element.textContent = 'Sous-agent ' + id;
        lignes.set(id, element);
      }
      return [lignes.get(id)];
    },
  });
  r.trace.commencer();
  r.trace.montrer([pense], null);
  r.trace.delegue('s1');
  r.trace.delegue('s1');
  r.trace.montrer([pense, lit], { ...commande, ms: 0 });
  assert.deepEqual(r.dit(), ['Lance', 'npm test']);
  r.clic();
  assert.deepEqual(r.lignes().map(ligne => ligne[0]), ['Pensé', 'S', 'Lu', 'Lance']);
  assert.equal(r.lignes()[1], 'Sous-agent s1');
  // Dits aussi par l'étape qui se fait : une seule fois.
  r.trace.montrer([pense], { genre: 'delegue', ms: 0, resume: 'Tests', appels: ['s1'] });
  assert.deepEqual(r.lignes().map(ligne => ligne[0]), ['Pensé', 'S']);
  r.trace.montrer([pense, lit], { ...commande, ms: 0 });
  // Sans temps connu, ils n'ont pas de trait ; dits par le serveur avec le leur, si.
  assert.deepEqual(r.frise().map(([sorte]) => sorte), ['pense', 'agit', 'vif', 'reste']);
  r.trace.finir([pense, { genre: 'delegue', ms: 9000, resume: '', appels: ['s1'] }, lit]);
  assert.deepEqual([r.frise().length, r.lignes()[1]], [3, 'Sous-agent s1']);
});

test('pendant que son modèle se charge, sa ligne dit lequel et où il en est, son logo aussi ; sa bulle dit ce qui se passe', t => {
  const r = reponse(t),
    bulle = () => r.trace.ligne.querySelector('.reflexion-phrase').dataset.tip;
  r.trace.commencer();
  r.trace.charge({ nom: 'Qwen 3', part: 0.35, aide: 'Votre message partira dès qu’Axolithe sera prêt.' });
  assert.deepEqual([r.dit(), r.logo(), bulle()], [['Charge', 'Qwen 3 · 35\u00a0%'], ['charge', null, 0.35], 'Votre message partira dès qu’Axolithe sera prêt.']);
  r.trace.charge({ nom: 'Qwen 3', part: null, aide: '' });
  assert.deepEqual([r.dit(), bulle()], [['Charge', 'Qwen 3'], undefined]);
  r.trace.charge(null);
  assert.deepEqual([r.dit(), r.logo()[0]], [['Lit', 'votre message'], 'lit']);
});

test('« +2 −3 » : les lignes ajoutées et les retirées, chacune dans sa couleur, sur la ligne ; le texte ne change pas', t => {
  const r = reponse(t),
    ecrit = (resume, plus, moins) => ({ genre: 'ecrit', ms: 10, resume, plus, moins });
  r.trace.relire({ etapes: [ecrit('a.rs', 2, 3), ecrit('neuf.rs', 12, 0), lit], bilan: { ms: 900 } });
  r.clic();
  const bouts = lignesDe(r.trace).map(ligne => ligne.querySelector('.ligne-bout')),
    morceaux = bout => bout.querySelectorAll('span').map(un => [un.className, un.textContent]);
  assert.deepEqual(bouts.map(bout => bout.textContent), ['+2 −3', '+12', '< 1 s']);
  assert.deepEqual(bouts.map(morceaux), [[['compte-ajoute', '+2'], ['compte-retire', '−3']], [['compte-ajoute', '+12']], []]);
});
