/** La mise à jour d'Axolithe (public/fenetre/mise-a-jour.mjs) et ce qui revient au retour (public/fenetre/reprise.mjs). */
import assert from 'node:assert/strict';
import { readFile, readdir } from 'node:fs/promises';
import test from 'node:test';
import { registre } from '../public/conversations/registre.mjs';
import { RESUME, restauration } from '../public/conversations/restaurer.mjs';
import { commandes } from '../public/page/commandes.mjs';
import { modelesLocaux } from '../public/parametres/llm/modele.mjs';
import { moteurs } from '../public/parametres/moteurs.mjs';
import { assembler, poserLeMonde } from './fixtures/axolithe.mjs';

/** Une page de rien : ce que le module lit et écrit d'un élément. */
class Faux {
  constructor(balise) {
    Object.assign(this, { balise, children: [], attributs: {}, dataset: {}, style: {}, hidden: false, className: '', parent: null });
    const classes = () => new Set(this.className.split(' ').filter(Boolean));
    this.classList = {
      add: (...noms) => (this.className = [...new Set([...classes(), ...noms])].join(' ')),
      remove: (...noms) => (this.className = [...classes()].filter(nom => !noms.includes(nom)).join(' ')),
      contains: nom => classes().has(nom),
      toggle: (nom, oui) => (oui ? this.classList.add(nom) : this.classList.remove(nom)),
    };
  }
  setAttribute(nom, valeur) {
    this.attributs[nom] = valeur;
    if (nom === 'hidden') this.hidden = true;
  }
  getAttribute(nom) {
    return this.attributs[nom] ?? null;
  }
  removeAttribute(nom) {
    delete this.attributs[nom];
  }
  append(...enfants) {
    for (const enfant of enfants) if (enfant?.balise) enfant.parent = this;
    this.children.push(...enfants);
  }
  replaceChildren(...enfants) {
    this.children = [];
    this.append(...enfants);
  }
  showPopover() {
    this.ouvert = true;
  }
  hidePopover() {
    this.ouvert = false;
  }
  tous() {
    return this.children.flatMap(enfant => (enfant?.balise ? [enfant, ...enfant.tous()] : []));
  }
  de(classe) {
    return this.tous().find(enfant => enfant.classList.contains(classe));
  }
  mots() {
    return [this.textContent ?? '', ...this.children.filter(enfant => enfant?.balise).map(enfant => enfant.mots())].filter(Boolean).join(' ');
  }
}
globalThis.document = {
  body: new Faux('body'),
  createElement: balise => new Faux(balise),
  createElementNS: (_, balise) => new Faux(balise),
  querySelector: () => null,
};
const { LIRE, RESTE, setupMiseAJour } = await import('../public/fenetre/mise-a-jour.mjs'),
  { ditDeGitHub, ditDeLaMiseAJour, ditDeLaRecherche, ditDeLaVersion, ditDeLEchec, plusRecente } = await import('../public/fenetre/mise-a-jour-mots.mjs'),
  { brouillonsAilleurs, brouillonsDeRetour, compactSession, placeDuFil } = await import('../public/fenetre/reprise.mjs');
const page = nom => readFile(new URL('../public/' + nom, import.meta.url), 'utf8').then(texte => texte.replace(/\r\n/g, '\n'));

/**
 * Une page et son serveur. `etats` : ce que `GET updates/install` répond, l'un après l'autre (le dernier reste) ;
 * `refus` : ce que `POST updates/restart` répond d'abord ; `pendant` : ce que dit qui a la main avant le serveur suivant (null :
 * personne). L'horloge avance du temps attendu.
 */
function monde({ etats = [], refus = [], revient = true, pendant = [], offre = { available: true, version: '0.7.1', date: new Date().getFullYear() + '-12-21', size: 84 * 1024 ** 2 }, traits = {} } = {}) {
  document.body = new Faux('body');
  const vu = { appels: [], figes: [], rendus: [], recharges: 0, annonces: [], trouvees: [], releves: [], dits: [], redemarre: [] },
    bloc = new Faux('section');
  let heure = 0,
    relance = false,
    rang = 0;
  const maj = setupMiseAJour({
    bloc,
    api: async (route, corps) => {
      if (corps) vu.appels.push([route, corps]);
      if (route.startsWith('updates') && !route.includes('/')) return Response.json(typeof offre === 'function' ? offre(route) : offre);
      if (route === 'updates/again') return Response.json({ available: true, version: '0.7.1', size: 84 * 1024 ** 2 });
      if (route === 'updates/install' && !corps) {
        const dit = etats[Math.min(rang++, etats.length - 1)];
        if (dit instanceof Error) throw dit;
        vu.releves.push([heure, barre().dataset.etat, avis().ouvert === true, avance(barre())]);
        return Response.json(typeof dit === 'function' ? dit(heure) : dit);
      }
      if (route === 'updates/restart') {
        const non = refus.shift();
        if (non) throw non;
        relance = true;
      }
      return Response.json({ state: 'preparing' });
    },
    jeton: () => 'ancien',
    suivant: async () => {
      if (!relance) return { token: 'ancien' };
      if (barre().dataset.etat === 'redemarrage') vu.redemarre.push([secondes(), barre().mots()]);
      const dit = pendant.shift();
      if (dit) return { updating: true, update: dit };
      if (dit === null || !revient) throw new TypeError('fetch failed');
      return { token: 'nouveau', updating: false };
    },
    installee: () => '0.7.0',
    trouvee: version => vu.trouvees.push(version),
    figer: oui => vu.figes.push(oui),
    session: () => ({ prompt: 'un brouillon' }),
    rendre: async (jeton, session) => vu.rendus.push([jeton, session]),
    recharger: () => vu.recharges++,
    annoncee: oui => vu.annonces.push(oui),
    dire: mots => vu.dits.push(mots),
    pause: ms => {
      heure += ms;
      return new Promise(setImmediate);
    },
    maintenant: () => heure,
    ...traits,
  });
  // (Hissées : le monde s'en sert dès le premier clic.)
  function secondes() {
    return Math.floor(heure / 1000);
  }
  /** Le trait fin : 'glisse', la part faite, ou rien. */
  function avance(piece) {
    const trait = piece.de('trait');
    return trait.hidden ? '' : trait.dataset.glisse ? 'glisse' : trait.children[0].style.width;
  }
  const barre = () => document.body.de('maj-barre'),
    avis = () => document.body.de('maj-avis'),
    geste = (ou, mot) => ou.tous().find(element => element.balise === 'button' && (element.mots() === mot || element.attributs['aria-label'] === mot));
  return { maj, vu, bloc, barre, avis, avance, retour: () => document.body.de('maj-retour'), geste, heure: () => heure };
}
const PRETE = { state: 'ready', version: '0.7.1' },
  telecharge = (fait, total = 84) => ({ state: 'preparing', version: '0.7.1', step: 'download', received: fait * 1024 ** 2, total: total * 1024 ** 2 }),
  INSTALLE = { state: 'preparing', version: '0.7.1', step: 'install', received: 10, total: 40 };
const finir = async (condition, tours = 4000) => {
  for (let i = 0; i < tours && !condition(); i++) await new Promise(setImmediate);
  assert.ok(condition(), 'jamais arrivé');
};

test('une version disponible : son nom, sa date, sa taille, un seul bouton ; rien ailleurs dans la page', async () => {
  const { maj, vu, bloc, barre } = monde();
  await maj.chercher();
  assert.equal(bloc.mots(), 'Axolithe 0.7.1 est disponible 21 décembre · 84 Mo Mettre à jour');
  assert.equal(barre().hidden, true);
  assert.equal(document.body.dataset.maj, undefined);
  assert.deepEqual(vu.trouvees, ['0.7.1']);
  assert.equal(ditDeLaVersion({ date: '2025-12-21', size: 0 }, new Date(2026, 0, 3)), '21 décembre 2025');
  assert.equal(ditDeLaVersion({}), '', 'un canal qui ne dit ni l’un ni l’autre');
});

test('du clic au retour : la barre suit la vraie avancée, la notification a le temps d’être lue, puis Axolithe redémarre seul', async () => {
  const { maj, vu, bloc, barre, avis, geste } = monde({
    etats: [telecharge(0), telecharge(52), telecharge(52), INSTALLE, PRETE],
  });
  await maj.chercher();
  const montre = [];
  geste(bloc, 'Mettre à jour').onclick({});
  await new Promise(setImmediate);
  // Un second clic n'en lance pas une seconde.
  void maj.reprendre();
  await finir(() => vu.recharges === 1);
  for (const [, etat, notifiee] of vu.releves) if (montre.at(-1)?.[0] !== etat) montre.push([etat, notifiee]);
  assert.deepEqual(montre, [
    ['telechargement', false],
    ['installation', true],
    ['annonce', true],
  ]);
  assert.deepEqual(
    vu.appels.map(([route]) => route),
    ['updates/install', 'updates/restart'],
  );
  assert.deepEqual(vu.appels[1][1], { session: { prompt: 'un brouillon' } });
  // Annoncée dès la fin du téléchargement ; Axolithe ne redémarre pas avant qu'elle ait pu être lue.
  const [annonceeA] = vu.releves.find(([, , notifiee]) => notifiee),
    [derniere] = vu.releves.at(-1);
  assert.ok(derniere - annonceeA >= LIRE - 1000, `${derniere - annonceeA} ms`);
  assert.deepEqual([vu.annonces, vu.figes], [[true], [true]]);
  // Le trait vit dès le clic ; il se remplit avec ce qui arrive, et glisse quand il n'y a plus qu'à attendre.
  assert.deepEqual([...new Set(vu.releves.map(([, , , trait]) => trait))], ['glisse', '61.9%', '25.0%']);
  assert.equal(vu.releves.at(-1)[3], 'glisse');
  // Ce qui a été écrit pendant qu'Axolithe redémarrait est donné au suivant.
  assert.deepEqual(vu.rendus, [['nouveau', { prompt: 'un brouillon' }]]);
  assert.equal(barre().mots(), 'Axolithe 0.7.1 Axolithe redémarre');
  assert.equal(barre().hidden, false);
  assert.match(avis().mots(), /^Axolithe va redémarrer Ne lancez pas de création\. Tout ce que vous faites est enregistré et revient au retour\.$/);
});

test('la barre et le bloc disent la même chose, avec les vrais nombres', () => {
  const dit = (etat, champs) => ditDeLaMiseAJour({ etat, version: '0.7.1', ...champs }, '0.7.0');
  const enCours = dit('telechargement', { fait: 52 * 1024 ** 2, total: 84 * 1024 ** 2 });
  assert.deepEqual([enCours.titre, enCours.mot, enCours.gestes], ['Axolithe 0.7.1', '52 Mo sur 84', ['annuler']]);
  assert.ok(Math.abs(enCours.fait - 52 / 84) < 1e-9);
  assert.equal(dit('installation', { fait: 1, total: 4 }).fait, 0.25);
  assert.equal(dit('attend', { attend: 'creation' }).mot, 'Dès que la création sera finie');
  assert.equal(dit('attend', { attend: 'reponse' }).mot, 'Dès que la réponse sera finie');
  assert.deepEqual(dit('attend', { attend: 'inconnu' }).gestes, ['annuler']);
});

test('GitHub tarde, refuse ou coupe : la phrase dit pourquoi et dans combien de temps, jamais un « 0 Mo » immobile', () => {
  const dit = champs => ditDeLaMiseAJour({ etat: 'telechargement', version: '0.7.1', fait: 0, total: 84 * 1024 ** 2, ...champs }, '0.7.0');
  assert.deepEqual([dit().mot, dit().fait, dit().gestes], ['Connexion à GitHub…', null, ['annuler']]);
  assert.equal(dit({ quiet: 9 }).mot, 'Connexion à GitHub, depuis 9 s');
  assert.equal(dit({ retry: { why: 'silence', in: 8 } }).mot, 'GitHub ne répond pas, nouvel essai dans 8 s');
  assert.equal(dit({ retry: { why: 'refus', in: 20 } }).mot, 'GitHub refuse pour l’instant, nouvel essai dans 20 s');
  const douze = { fait: 12 * 1024 ** 2 };
  assert.equal(dit({ ...douze, quiet: 7 }).mot, '12 Mo sur 84, rien depuis 7 s');
  const coupe = dit({ ...douze, retry: { why: 'coupure', in: 3 } });
  assert.equal(coupe.mot, 'La connexion s’est coupée, nouvel essai dans 3 s');
  assert.ok(coupe.fait > 0, 'ce qui est reçu reste montré');
  assert.equal(ditDeGitHub({ retry: { why: 'inconnu', in: 1 } }), 'La connexion s’est coupée, nouvel essai dans 1 s');
});

test('pendant qu’Axolithe redémarre, la barre dit ce qui se passe, et garde une sortie', async () => {
  const ferme = { what: 'moteurs' },
    prepare = done => ({ what: 'base', done, total: 100, beat: done }),
    { maj, vu, bloc, barre, geste, avance } = monde({ etats: [PRETE], pendant: [...Array(16).fill(ferme), prepare(35), prepare(35), { what: 'retenue', in: 8 }, null, ...Array(4).fill(ferme)] });
  await maj.chercher();
  geste(bloc, 'Mettre à jour').onclick({});
  await finir(() => /Préparation/.test(barre().mots()));
  assert.equal(barre().mots(), 'Axolithe 0.7.1 Préparation de vos conversations Annuler');
  assert.equal(avance(barre()), '35.0%');
  await finir(() => /antivirus/.test(barre().mots()));
  assert.match(barre().mots(), /Un antivirus la retient sans doute, nouvel essai dans 8 s Annuler$/);
  // « Annuler » arrive à qui a la main : la version d'avant revient, et la page l'attend.
  geste(barre(), 'Annuler').onclick({});
  await finir(() => vu.recharges === 1);
  assert.equal(vu.appels.at(-1)[0], 'updates/cancel');
  assert.match(barre().mots(), /Retour à la version d’avant/);
  // Jamais plus de cinq secondes devant les mêmes mots, sauf quand une avancée se mesure.
  let depuis = vu.redemarre[0];
  for (const releve of vu.redemarre) {
    if (releve[1] !== depuis[1]) depuis = releve;
    assert.ok(releve[0] - depuis[0] <= 5, releve[1]);
  }
});

test('une minute sans signe de vie : revenir à la version d’avant se propose, puis l’échec est dit', async () => {
  let demande = 0;
  const { maj, vu, bloc, barre, geste, heure } = monde({ etats: [PRETE], revient: false, traits: { revenir: () => demande++ } });
  await maj.chercher();
  geste(bloc, 'Mettre à jour').onclick({});
  await finir(() => barre().dataset.etat === 'redemarrage' && Boolean(geste(barre(), 'Revenir à la version d’avant')));
  const [debut] = vu.redemarre[0];
  assert.ok(heure() / 1000 - debut >= 59, 'pas avant une minute');
  geste(barre(), 'Revenir à la version d’avant').onclick({});
  assert.equal(demande, 1);
  assert.equal(barre().mots(), 'Axolithe 0.7.1 Retour à la version d’avant', 'compté depuis le clic');
  await finir(() => barre().dataset.etat === 'echec', 9000);
});

test('une création en cours finit d’abord : la barre le dit, la notification se replie puis revient, « Annuler » rend la main', async () => {
  let occupe = 'creation';
  const attente = monde({ etats: [INSTALLE, () => (occupe ? { ...PRETE, state: 'waiting', for: occupe } : PRETE)] });
  await attente.maj.chercher();
  attente.geste(attente.bloc, 'Mettre à jour').onclick({});
  await finir(() => attente.heure() > RESTE + 3000);
  assert.equal(attente.barre().mots(), 'Axolithe 0.7.1 Dès que la création sera finie Annuler');
  assert.equal(attente.avis().ouvert, false, 'repliée : elle ne reste pas devant pendant toute une création');
  assert.deepEqual(attente.vu.figes, []);
  // Finie : elle revient, le temps d'être lue, puis Axolithe redémarre.
  occupe = null;
  const libre = attente.heure();
  await finir(() => attente.vu.recharges === 1);
  assert.ok(attente.vu.releves.at(-1)[0] - libre >= LIRE - 1000);

  const annulee = monde({ etats: [INSTALLE, { ...PRETE, state: 'waiting', for: 'reponse' }] });
  await annulee.maj.chercher();
  annulee.geste(annulee.bloc, 'Mettre à jour').onclick({});
  await finir(() => annulee.barre().dataset.etat === 'attend');
  annulee.geste(annulee.barre(), 'Annuler').onclick({});
  await finir(() => annulee.vu.appels.some(([route]) => route === 'updates/cancel'));
  assert.deepEqual(annulee.vu.annonces, [true, false], 'la file du Studio repart');
  assert.equal(annulee.barre().hidden, true);
  assert.match(annulee.bloc.mots(), /est disponible/, 'elle reste proposée');
  await new Promise(suite => setTimeout(suite, 20));
  assert.ok(!annulee.vu.appels.some(([route]) => route === 'updates/restart'));
});

test('ce que la page fait seule retient aussi le redémarrage ; un travail commencé au dernier instant aussi', async () => {
  let ici = 'creation';
  const occupee = Object.assign(new Error('Attendez la fin de l’opération en cours avant la mise à jour.'), { status: 409, busy: true });
  const { maj, vu, bloc, barre, geste, heure } = monde({ etats: [PRETE], refus: [occupee], traits: { occupeIci: () => ici } });
  await maj.chercher();
  geste(bloc, 'Mettre à jour').onclick({});
  await finir(() => heure() > LIRE + 2000);
  assert.equal(barre().dataset.etat, 'attend');
  ici = '';
  await finir(() => vu.recharges === 1);
  // Refusée une fois : la page est rendue, puis elle redemande.
  assert.deepEqual(vu.figes, [true, false, true]);
  assert.equal(vu.appels.filter(([route]) => route === 'updates/restart').length, 2);
});

test('un programme de l’agent tourne : demandé au clic ; refusé, rien n’est téléchargé et la version reste proposée', async () => {
  const demandes = [];
  let dire;
  const { maj, vu, bloc, barre, geste } = monde({ etats: [PRETE], traits: { permettre: (acceptes, { seul }) => (demandes.push([acceptes, seul]), seul ? Promise.resolve(true) : new Promise(suite => (dire = suite))) } });
  await maj.chercher();
  geste(bloc, 'Mettre à jour').onclick({});
  geste(bloc, 'Mettre à jour').onclick({});
  await new Promise(setImmediate);
  assert.deepEqual([demandes.length, demandes[0][1], vu.appels.length, barre().hidden], [1, false, 0, true]);
  dire(false);
  await new Promise(setImmediate);
  assert.deepEqual([vu.appels, barre().hidden, maj.enCours()], [[], true, false]);
  assert.match(bloc.mots(), /est disponible.*Mettre à jour$/);
  // Un second essai, accepté : il va jusqu'au bout, et ce qui a été accepté au clic l'est encore au redémarrage.
  geste(bloc, 'Mettre à jour').onclick({});
  dire(true);
  await finir(() => vu.recharges === 1);
  assert.deepEqual(demandes.map(([, seul]) => seul), [false, false, true]);
  assert.ok(demandes[1][0] === demandes[2][0] && demandes[0][0] !== demandes[1][0]);
});

test('un programme parti depuis le clic : refusé au moment de redémarrer, Axolithe reste ouvert', async () => {
  const { maj, vu, bloc, barre, avis, geste } = monde({ etats: [PRETE], traits: { permettre: async (_, { seul }) => !seul } });
  await maj.chercher();
  geste(bloc, 'Mettre à jour').onclick({});
  await finir(() => vu.appels.some(([route]) => route === 'updates/cancel') && !avis().ouvert);
  assert.ok(!vu.appels.some(([route]) => route === 'updates/restart'));
  assert.deepEqual([vu.figes, barre().hidden], [[], true]);
  assert.match(bloc.mots(), /est disponible/);
});

test('coupée : la barre dit ce qui s’est passé et qu’Axolithe marche toujours ; « Réessayer », « Plus tard »', async () => {
  const etats = [telecharge(12), { state: 'error', version: '0.7.1', error: 'La connexion a été coupée.' }];
  const { maj, vu, bloc, barre, geste } = monde({ etats });
  await maj.chercher();
  geste(bloc, 'Mettre à jour').onclick({});
  await finir(() => barre().dataset.etat === 'echec');
  assert.equal(barre().mots(), 'Axolithe 0.7.0 Le téléchargement s’est coupé : rien n’a changé Réessayer Plus tard');
  assert.equal(barre().de('maj-mot').dataset.tip, 'La connexion a été coupée.');
  assert.deepEqual([vu.recharges, vu.figes, vu.rendus], [0, [], []], 'la page et ses brouillons sont intacts');
  // « Réessayer » la redemande ; « Plus tard » laisse la version proposée.
  etats.splice(1, 1, telecharge(40), { state: 'error', version: '0.7.1', error: 'x' });
  geste(barre(), 'Réessayer').onclick({});
  await finir(() => vu.appels.filter(([route]) => route === 'updates/install').length === 2 && barre().dataset.etat === 'echec');
  geste(bloc, 'Plus tard').onclick({});
  assert.equal(barre().hidden, true);
  assert.match(bloc.mots(), /est disponible/);
  for (const quoi of ['telechargement', 'installation', 'silence', '']) assert.match(ditDeLEchec(quoi), /rien n’a changé$/);
  assert.equal(ditDeLEchec('retour', { version: '0.7.1', installee: '0.7.0' }), 'La 0.7.1 n’a pas démarré : la 0.7.0 est revenue');
});

test('la conversation ne peut pas être enregistrée, ou Axolithe ne revient pas : dit, et rien n’est perdu', async () => {
  const pleine = monde({ etats: [PRETE], traits: { enregistrer: async () => false } });
  await pleine.maj.chercher();
  pleine.geste(pleine.bloc, 'Mettre à jour').onclick({});
  await finir(() => pleine.barre().dataset.etat === 'echec');
  assert.ok(!pleine.vu.appels.some(([route]) => route === 'updates/restart'), 'Axolithe n’a pas redémarré');
  assert.deepEqual(pleine.vu.appels.at(-1)[0], 'updates/cancel');
  assert.match(pleine.barre().mots(), /Votre travail n’est pas enregistré/);

  // La bobine (app.js) : la même phrase, sa raison dans la bulle.
  const bobine = monde({
    etats: [PRETE],
    traits: { enregistrer: async () => Promise.reject(Object.assign(new Error('La bobine n’a pas été enregistrée.'), { quoi: 'session' })) },
  });
  await bobine.maj.chercher();
  bobine.geste(bobine.bloc, 'Mettre à jour').onclick({});
  await finir(() => bobine.barre().dataset.etat === 'echec');
  assert.ok(!bobine.vu.appels.some(([route]) => route === 'updates/restart'));
  assert.match(bobine.barre().mots(), /Votre travail n’est pas enregistré : Axolithe ne redémarre pas/);

  const muette = monde({ etats: [PRETE], revient: false });
  await muette.maj.chercher();
  muette.geste(muette.bloc, 'Mettre à jour').onclick({});
  await finir(() => muette.barre().dataset.etat === 'echec', 9000);
  assert.equal(muette.vu.recharges, 0);
  assert.match(muette.barre().mots(), /Axolithe n’a pas redémarré : fermez-le, puis rouvrez-le Fermer$/);
});

test('la page rechargée au milieu la suit de nouveau ; au retour, « Axolithe 0.7.1 est installé », ou la version d’avant est revenue', async () => {
  const reprise = monde({ etats: [telecharge(30), telecharge(31), PRETE] });
  void reprise.maj.reprendre();
  await finir(() => reprise.vu.recharges === 1);
  // Rien en cours : ce que le fichier de la fois d'avant dit ne la réveille pas.
  for (const state of ['idle', 'done', 'rolled-back']) {
    const repos = monde({ etats: [{ state }] });
    await repos.maj.reprendre();
    assert.equal(repos.barre().hidden, true, state);
  }
  let montre = '';
  const revenue = monde({ traits: { pause: async () => void (montre ||= document.body.de('maj-retour').hidden ? '' : document.body.de('maj-retour').textContent) } });
  await revenue.maj.installeeDite('0.7.1');
  assert.equal(montre, 'Axolithe 0.7.1 est installé');
  assert.equal(revenue.retour().hidden, true);
  // Elle tourne : dite installée, même si la fin n'est pas encore écrite. Coupée avant d'avoir commencé : jamais « installée ».
  const dites = async (fin, ensuite) => {
    const { maj, barre } = monde({ etats: [fin, ensuite].filter(Boolean) });
    await maj.revenue(fin);
    return barre().hidden ? document.body.de('maj-retour').mots() : barre().mots();
  };
  assert.equal(await dites({ state: 'restarting', version: '0.7.0' }), 'Axolithe 0.7.0 est installé');
  assert.match(await dites({ state: 'interrupted', version: '0.7.1' }), /^Axolithe 0\.7\.0 La mise à jour s’est arrêtée : rien n’a changé Réessayer Plus tard$/);
  assert.match(await dites({ state: 'rolled-back', version: '0.7.1', why: 'retenue' }), /Un antivirus a sans doute retenu la 0\.7\.1 Réessayer Plus tard$/);
  assert.match(await dites({ state: 'rolled-back', version: '0.7.1', why: 'arretee' }), /La 0\.7\.1 n’a pas démarré : la 0\.7\.0 est revenue Réessayer Plus tard$/);
  assert.equal(await dites({ state: 'rolled-back', version: '0.7.1', why: 'annulee' }), '', 'demandé : rien à dire');
  // Le lanceur écrit la fin un instant après : elle est attendue.
  assert.equal(await dites({ state: 'installing', version: '0.7.1' }, { state: 'rolled-back', version: '0.7.1', why: 'annulee' }), '');
});

test('une version qui n’a pas démarré ici se redemande d’un clic, au retour et le lendemain', async () => {
  const etats = [telecharge(3), { state: 'idle' }],
    retour = monde({ etats });
  await retour.maj.revenue({ state: 'rolled-back', version: '0.7.1' });
  retour.geste(retour.barre(), 'Réessayer').onclick({});
  await finir(() => retour.barre().dataset.etat === 'telechargement');
  assert.deepEqual(retour.vu.appels.slice(0, 2).map(([route]) => route), ['updates/again', 'updates/install']);

  const lendemain = monde({ etats, offre: { available: false, refused: '0.7.1' } });
  await lendemain.maj.chercher();
  assert.equal(lendemain.bloc.mots(), 'Axolithe 0.7.0 La 0.7.1 n’a pas démarré ici Réessayer');
  assert.equal(lendemain.barre().hidden, true);
  lendemain.geste(lendemain.bloc, 'Réessayer').onclick({});
  await finir(() => lendemain.vu.appels.some(([route]) => route === 'updates/install'));
  assert.equal(lendemain.vu.appels[0][0], 'updates/again');

  // GitHub se fait attendre à ce moment-là : dit aussi, et « Annuler » n'installe rien ensuite.
  let repondre;
  const lent = monde({
    traits: {
      api: async (route, corps) => {
        if (route === 'updates/again') return new Promise(suite => (repondre = suite));
        if (corps) lent.vu.appels.push([route, corps]);
        return Response.json({ available: false, refused: '0.7.1', searching: { quiet: 9, retry: null } });
      },
    },
  });
  await lent.maj.chercher();
  lent.geste(lent.bloc, 'Réessayer').onclick({});
  await finir(() => /depuis 9 s/.test(lent.barre().mots()));
  assert.equal(lent.barre().mots(), 'Axolithe 0.7.1 Connexion à GitHub, depuis 9 s Annuler');
  lent.geste(lent.barre(), 'Annuler').onclick({});
  repondre(Response.json({ available: true, version: '0.7.1' }));
  await new Promise(suite => setTimeout(suite, 20));
  assert.deepEqual(lent.vu.appels.map(([route]) => route), ['updates/cancel']);
});

test('la recherche du lancement pas encore revenue est attendue : la version neuve se voit sans ouvrir les Paramètres', async () => {
  let questions = 0;
  const { maj, vu, heure } = monde({ offre: () => (++questions < 6 ? { available: false, checked: false } : { available: true, version: '0.7.1' }) });
  await maj.chercher();
  assert.deepEqual([vu.trouvees, heure()], [['0.7.1'], 5000]);

  // Relue dans une fenêtre ouverte depuis des heures : l'heure dite est celle où GitHub a répondu, et les Paramètres ouverts
  // cherchent de nouveau.
  const demandes = [],
    ouverte = monde({ offre: route => (demandes.push(route), { available: false, ago: route.includes('refresh') ? 0 : 3600 }) }),
    a = ms => new Date(ms).toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' });
  await ouverte.maj.chercher();
  assert.equal(ouverte.bloc.mots(), `Axolithe 0.7.0 À jour · vérifié à ${a(-3600_000)}`);
  ouverte.maj.ouverts();
  await finir(() => ouverte.bloc.mots().endsWith(a(0)));
  assert.ok(demandes.includes('updates?refresh=1'));
});

test('une recherche qui dure dit ce que GitHub fait attendre', async () => {
  let repondre;
  const { maj, bloc, avance } = monde({
    traits: {
      api: async route =>
        route === 'updates?refresh=1' ? new Promise(suite => (repondre = suite)) : Response.json({ available: false, searching: { quiet: 0, retry: { why: 'silence', in: 8 } } }),
    },
  });
  const cherche = maj.chercher({ encore: true });
  await finir(() => /GitHub/.test(bloc.mots()));
  assert.deepEqual([bloc.mots(), avance(bloc)], ['Axolithe 0.7.0 GitHub ne répond pas, nouvel essai dans 8 s', 'glisse']);
  repondre(Response.json({ available: false }));
  await cherche;
  assert.match(bloc.mots(), /À jour/);
});

test('(0.6.803) le bloc garde sa hauteur dans tous ses états ; une recherche ratée ne dit jamais « À jour »', async () => {
  const css = await page('fenetre/mise-a-jour.css');
  assert.match(css, /\.maj-bloc \{[^}]*\n {2}height: \d+px;/);
  const { maj, bloc, geste } = monde({ offre: { available: false } });
  await maj.chercher();
  assert.match(bloc.mots(), /^Axolithe 0\.7\.0 À jour · vérifié à \d\d:\d\d$/);
  assert.ok(geste(bloc, 'Chercher une mise à jour d’Axolithe'));
  for (const [offre, mots] of [
    [{ available: false, error: 'La source de https://x/canal.json répond 404.' }, 'Axolithe 0.7.0 Vérification impossible'],
    // Une copie dézippée n'a rien demandé à personne : elle ne se dit pas à jour.
    [{ available: false, standalone: true }, 'Axolithe 0.7.0 Cette copie ne se met pas à jour seule Télécharger l’installateur'],
    // Une version plus ancienne que celle qui tourne n'est jamais proposée.
    [{ available: true, version: '0.6.999' }, /^Axolithe 0\.7\.0 À jour/],
  ]) {
    const autre = monde({ offre });
    await autre.maj.chercher({ encore: true });
    if (mots instanceof RegExp) assert.match(autre.bloc.mots(), mots);
    else assert.equal(autre.bloc.mots(), mots);
  }
  const horsLigne = monde({ traits: { api: async () => Promise.reject(new TypeError('offline')) } });
  await horsLigne.maj.chercher({ encore: true });
  assert.equal(horsLigne.bloc.de('maj-mot').dataset.tip, 'Vérification impossible (hors ligne ?)');
});

test('ce que dit la ligne du bloc après une recherche', () => {
  assert.deepEqual(ditDeLaRecherche({ available: false }, '15:48'), { etat: 'repos', version: '', mot: 'À jour · vérifié à 15:48', raison: '', faite: true });
  const refusee = ditDeLaRecherche({ available: false, refused: '0.7.9' }, '15:48');
  assert.deepEqual([refusee.etat, refusee.version], ['refusee', '0.7.9'], 'jamais « À jour » d’une version qui n’a pas démarré');
  const ratee = ditDeLaRecherche({ available: false, error: 'La source de https://x/canal.json répond 404.' }, '15:48');
  assert.deepEqual([ratee.mot, ratee.faite], ['Vérification impossible', true]);
  assert.match(ratee.raison, /répond 404/);
  const attendue = ditDeLaRecherche({ available: false, checked: false }, '15:48');
  assert.deepEqual([attendue.mot, attendue.faite], ['', false]);
  assert.equal(ditDeLaRecherche({ available: true, error: 'x' }, '15:48').mot, '');
});

test('a program of development (x.y.z-dev) is older than its release and than any newer version', () => {
  const newer = (installed, offered) => plusRecente(offered, installed);
  assert.equal(newer('0.7.0-dev', '9.9.999'), true);
  assert.equal(newer('0.7.0-dev', '0.7.0'), true);
  assert.equal(newer('0.7.0', '0.7.0-dev'), false);
  assert.equal(newer('0.7.0-dev', '0.7.0-dev'), false);
  assert.equal(newer('0.7.0-dev', '0.6.999'), false);
  assert.equal(newer('0.6.947', '0.6.948'), true);
  assert.equal(newer('0.6.947', '0.6.947'), false);
  assert.equal(newer('0.6.947', 'b13010'), false);
});

test('les brouillons des autres conversations partent et reviennent, chacun chez lui', () => {
  const image = { name: 'a.png', url: 'data:image/png;base64,AAAA', ref: '#ref1' },
    video = { id: 'e5555555-5555-4555-8555-555555555555', label: '#ref3', name: 'plage.mp4' };
  const laisses = new Map([
    ['a1111111-1111-4111-8111-111111111111', { text: 'un phare', images: [{ ...image, source: { fichier: true } }], videos: [video] }],
    ['new:voyage-2', { text: 'une nouvelle', images: [], videos: [] }],
    ['new:inbox', { text: '  ', images: [], videos: [] }],
  ]);
  const partis = brouillonsAilleurs(laisses, [
    { conversationId: 'b2222222-2222-4222-8222-222222222222', projectId: 'voyage-2', draft: { text: 'pendant sa réponse', images: [], videos: [] } },
    { conversationId: 'c3333333-3333-4333-8333-333333333333', projectId: 'inbox', draft: { text: '', images: [], videos: [] } },
  ]);
  assert.deepEqual(partis[0].images, [image], 'sans le fichier, qui ne s’écrit pas');
  const revenus = brouillonsDeRetour(JSON.parse(JSON.stringify(partis)));
  assert.deepEqual([...revenus.keys()], ['a1111111-1111-4111-8111-111111111111', 'new:voyage-2', 'b2222222-2222-4222-8222-222222222222']);
  assert.deepEqual(revenus.get('a1111111-1111-4111-8111-111111111111'), { text: 'un phare', images: [image], videos: [video] });
  assert.equal(brouillonsDeRetour().size, 0);
});

test('la place dans le fil est celle du message lu, pas un nombre de pixels', () => {
  const boite = (top, bottom) => ({ getBoundingClientRect: () => ({ top, bottom }) }),
    zone = { clientHeight: 500, ...boite(40, 540) },
    messages = { children: [boite(-900, -300), boite(-300, 90), boite(90, 700)] };
  assert.deepEqual(placeDuFil(zone, messages, false), { colle: false, rang: 1, ecart: -340 });
  assert.deepEqual(placeDuFil(zone, messages, true), { colle: true });
  assert.deepEqual(placeDuFil({ ...zone, clientHeight: 0 }, messages, false), { colle: true });
});

test('what an update or « Redémarrer » keeps of the page: the revision read, and without the history the conversations set aside (0.6.103)', async t => {
  const fields = {
    prompt: { value: 'un brouillon' },
    'conversation-title': { textContent: 'Un chat roux' },
    settings: { open: false, dataset: {} },
    'chat-area': {},
    messages: {},
  };
  const aside = {
    conversationId: 'b2222222-2222-4222-8222-222222222222',
    projectId: 'inbox',
    messages: [{ role: 'user', content: 'Un renard' }],
    archiveSnapshot: null,
    conversationInstructions: '',
    title: 'Un renard',
    draft: { text: 'et un loup', images: [], videos: [] },
  };
  const state = {
    view: 'chat',
    stickToBottom: true,
    saveHistory: false,
    conversationId: 'a1111111-1111-4111-8111-111111111111',
    messages: [{ role: 'user', content: 'Un chat roux' }],
    archiveSnapshot: null,
    images: [],
    thinking: true,
    revisions: new Map([['a1111111-1111-4111-8111-111111111111', 3]]),
    // (21/12) Several set aside at once (state.asides), one of them with nothing in it yet.
    asides: new Map([
      [aside.conversationId, aside],
      ['c3333333-3333-4333-8333-333333333333', { conversationId: 'c3333333-3333-4333-8333-333333333333', messages: [], draft: { text: '' } }],
    ]),
  };
  let prise = null;
  const context = {
    state,
    $: id => fields[id],
    allAsides: () => [...state.asides.values()],
    assetsUI: { shownTake: () => prise },
  };
  poserLeMonde({ document: { body: { dataset: {} } } }, t);
  const { sessionOfPage } = restauration(context),
    garde = () => JSON.parse(JSON.stringify(sessionOfPage()));
  const kept = garde();
  assert.equal(kept.revision, 3);
  assert.deepEqual(kept.asides.map(cote => [cote.conversationId, cote.prompt, cote.title]), [[aside.conversationId, 'et un loup', 'Un renard']]);
  assert.deepEqual(kept.brouillons, []);
  // (21/12) One set aside later with messages. (22/12) Les deux reviennent : la dernière seule était gardée.
  const later = { ...aside, conversationId: 'd4444444-4444-4444-8444-444444444444', title: 'Un loup', draft: { text: 'gris', images: [], videos: [] } };
  state.asides.set(later.conversationId, later);
  assert.deepEqual(garde().asides.map(cote => cote.title), ['Un renard', 'Un loup']);
  state.asides.delete(later.conversationId);
  // With the history, the one set aside is on the disk: not kept twice, but what was being written in it is.
  state.saveHistory = true;
  assert.deepEqual(garde().asides, []);
  assert.deepEqual(garde().brouillons.map(({ conversationId, prompt }) => [conversationId, prompt]), [[aside.conversationId, 'et un loup']]);

  // (0.6.293) The draft goes whole: the videos joined, the numbers of its images, the project it is in. A
  // conversation not sent yet is in no list of the history: it came back in « Default project », without its videos.
  const video = { id: 'e5555555-5555-4555-8555-555555555555', label: '#ref3', name: 'plage.mp4' },
    image = { name: 'chat.png', url: 'data:image/png;base64,iVBORw0KGgo=', ref: '#ref4' };
  Object.assign(state, { saveHistory: false, videos: [video], images: [image], projectId: 'voyage-2' });
  aside.draft.videos = [{ ...video, label: '#ref7' }];
  const whole = garde();
  assert.deepEqual([whole.videos, whole.projectId, whole.images[0].ref], [[video], 'voyage-2', '#ref4']);
  assert.deepEqual(whole.asides[0].videos, [{ ...video, label: '#ref7' }]);
  // Before any project is chosen, and for a page that never joined a video: « Default project », none.
  Object.assign(state, { videos: undefined, projectId: undefined });
  const bare = garde();
  assert.deepEqual([bare.videos, bare.projectId], [[], 'inbox']);

  // (22/12) L'endroit où l'on en était : la vue, la prise ouverte, les Paramètres.
  assert.deepEqual(bare.page, { vue: 'chat', chat: false, place: { colle: true }, prise: null, reglages: null, studio: null });
  Object.assign(state, { view: 'library', studio: { garder: () => ({ laisses: [] }) } });
  prise = { record: { id: 'p1', conversationId: 'k1', outputs: [] }, index: 2 };
  fields.settings = { open: true, dataset: { tab: 'application', page: 'systeme' } };
  assert.deepEqual(garde().page, {
    vue: 'library',
    chat: false,
    place: null,
    prise: { conversation: 'k1', id: 'p1', index: 2 },
    reglages: { onglet: 'application', page: 'systeme' },
    studio: { laisses: [] },
  });

  // A page of an older version reloaded keeps the same in its tab (keepForReload), its project too (0.6.293).
  const stored = new Map();
  poserLeMonde({ sessionStorage: { setItem: (key, value) => stored.set(key, value) } }, t);
  restauration({
    state: { ...state, videos: [video], images: [{ ...image, source: {} }], projectId: 'voyage-2', historyItems: [], view: 'chat' },
    $: id => fields[id],
  }).keepForReload();
  const tab = JSON.parse(stored.get(RESUME));
  assert.deepEqual([tab.projectId, tab.videos, tab.images], ['voyage-2', [video], [image]]);
});

test('download failure keeps configuration, file selection and composer controls usable', async t => {
  const nodes = new Map();
  const get = id => {
    if (!nodes.has(id))
      nodes.set(id, {
        disabled: false,
        value: '',
        textContent: '',
        open: false,
        hidden: false,
        children: [],
        dataset: {},
        classList: { toggle() {}, contains: () => false },
        setAttribute() {},
        replaceChildren() {},
        append() {},
        close() {
          this.open = false;
        },
        showModal() {
          this.open = true;
        },
      });
    return nodes.get(id);
  };
  for (const id of ['settings-open', 'settings-close', 'image-input', 'model-path', 'prompt', 'send']) get(id);
  const state = {
    status: { state: 'stopped', busy: false, logs: [] },
    connected: true,
    config: {},
    messages: [],
    images: [],
    videos: [],
    token: 'old',
  };
  const context = {
    projectUI: { sync() {} },
    // (0.6.510) The cards of the films say what they wait for (public/film-card.mjs).
    tuneFilms() {},
    assetsUI: { setBusy() {} },
    // (0.6.802) The buttons of « Ordinateur et moteurs », greyed with their reason: not what is checked here.
    engineControls() {},
    // Ce que la page d'un LLM grise pendant qu'il tourne (tests/llm-page.mjs).
    verrouillerLaPage() {},
    // No answer goes on: a message written now does not wait for it.
    peutAttendre: () => false,
    reponseQuiPrend: () => false,
    state,
    $: get,
    icon: () => ({}),
    node: () => ({}),
    workflowsUI: { setBusy() {} },
    notice: () => {},
    refreshStatus: async () => context.updateControls(),
  };
  poserLeMonde({
    document: {
      // The room reads on the root whether a generation runs (0.6.0).
      documentElement: { dataset: {} },
      querySelectorAll: selector => (selector === 'button,input,textarea,select' ? [...nodes.values()] : []),
    },
  }, t);
  assembler(context, modelesLocaux, registre, moteurs, commandes);
  // Ce que fait `figer` (app.js) : tenue le temps de redémarrer, rendue quand Axolithe ne redémarre pas.
  for (const updating of [true, false]) {
    state.updating = updating;
    context.updateControls();
    assert.equal(get('restart-app').disabled, updating);
  }
  for (const id of ['settings-open', 'settings-close', 'image-input', 'model-path', 'prompt', 'send'])
    assert.equal(!!get(id).disabled, id === 'send', id + ' availability after failure');
  // « Envoyer » greyed by its empty box only: what « Régénérer » reads first is not held (0.6.90).
  assert.equal(state.sendHeld, false);
  get('prompt').value = 'Un renard';
  state.connected = false;
  context.updateControls();
  assert.deepEqual([state.sendHeld, get('send').disabled], [true, true], 'the server away: held, whatever the message');
  state.connected = true;
  context.updateControls();
  assert.deepEqual([state.sendHeld, get('send').disabled], [false, false]);
});

test('l’ancienne vue de la mise à jour est partie en entier, et plus rien ne parle de Lancer-Windows.cmd', async () => {
  const fichiers = (await readdir(new URL('../public/', import.meta.url), { recursive: true })).filter(nom => /\.(mjs|js|css|html)$/.test(nom));
  assert.ok(fichiers.length > 50);
  for (const nom of fichiers) {
    const texte = await page(nom.replaceAll('\\', '/'));
    assert.doesNotMatch(texte, /update-dialog|update-panel|return-band|update-steps|settings-update-install|Lancer-Windows|update-ui/, nom);
  }
});
