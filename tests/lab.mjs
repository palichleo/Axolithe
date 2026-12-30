/**
 * Paramètres › Lab (public/lab/) : ce que la page dit et propose dans chaque état, d'après les réponses du serveur, et ce que chaque geste lui
 * demande. Rien n'est réduit ici. L'étude et la visite : lab-etude.mjs ; la ville : lab-ville.mjs.
 */
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import test from 'node:test';
import { avecUnChat, lu, monter } from './fixtures/lab.mjs';
import { CHAT, GO, K, REPOS, VIDEO, chat, parties, video } from './fixtures/lab-serveur.mjs';
import { attendre } from './fixtures/page.mjs';

const FAITE = VIDEO.replace('.safetensors', '-int8.safetensors'),
  avecUneVideo = async (t, quoi = {}) => {
    const modele = video(quoi),
      f = await monter(t, { 'lab/preview': modele, lab: { card: 24 * GO, files: [modele.file] } });
    await f.lab.prendre(VIDEO);
    return f;
  };

test('la page existe entre « Création » et « Cloud », avec sa fiole, et se trouve en cherchant', async () => {
  const html = await readFile(new URL('../public/index.html', import.meta.url), 'utf8'),
    onglets = [...html.matchAll(/data-settings-tab="(\w+)"/g)].map(([, nom]) => nom);
  assert.deepEqual(onglets, ['ai', 'workflows', 'lab', 'cloud', 'interface', 'application']);
  assert.match(html, /<symbol id="k-lab"/);
  assert.match(html, /data-settings-name="Convertir un modèle"[^>]*data-settings-keywords="[^"]*bf16/);
});

// ------------------------------------------------------------------------------------------------ sans modèle
test('sans modèle : une zone de dépôt, et le reste ne se lit pas ; un fichier refusé dit pourquoi, et quoi faire', async t => {
  const f = await monter(t, {});
  assert.deepEqual(f.depot(), ['Déposez un modèle', 'Axolithe en fera la meilleure version pour votre carte.']);
  assert.deepEqual([f.page.dataset.phase, f.un('.lab-espace').inert], ['vide', true]);
  f.reponses['lab/preview'] = { file: { path: CHAT, method: null, why: { title: 'Essai est déjà en 4 bits', said: 'Il faut l’original, en 16 bits.' } }, forecast: null, layers: null };
  await f.lab.prendre(CHAT);
  assert.deepEqual(f.depot(), ['Essai est déjà en 4 bits', 'Il faut l’original, en 16 bits.']);
  assert.ok(f.un('.lab-depot').classList.contains('refus'));
});

test('une erreur se lit dans la zone de dépôt ; quand le moteur manque, elle dit où aller', async t => {
  const f = await monter(t, {});
  f.refus['lab/preview'] = { message: 'Il manque à ce modèle son vocabulaire.' };
  await f.lab.prendre(CHAT);
  assert.deepEqual(f.depot(), ['Il manque à ce modèle son vocabulaire', 'Déposez-en un autre.']);
  f.refus['lab/preview'] = { message: 'Installez llama.cpp.', code: 'lab-chat-sans-moteur' };
  await f.lab.prendre(CHAT);
  assert.deepEqual(f.depot(), ['Installez llama.cpp', 'Paramètres › Application, à la ligne llama.cpp.']);
  // Le moteur n'a su compter aucun contexte : sa raison.
  delete f.refus['lab/preview'];
  const muet = chat();
  f.reponses['lab/preview'] = { ...muet, grid: [], forecast: null, contexts: muet.contexts.map(un => ({ ...un, available: false, why: 'llama.cpp n’a pas pu compter la place de ce contexte.' })) };
  await f.lab.prendre(CHAT);
  assert.equal(f.depot()[0], 'llama.cpp n’a pas pu compter la place de ce contexte');
});

test('une ouverture longue le dit, avec le nom du modèle ; une courte, non', async t => {
  const modele = chat(),
    f = await monter(t, { 'lab/preview': modele, lab: { card: 24 * GO, files: [modele.file] } });
  let finir;
  f.lent = { 'lab/preview': new Promise(suite => (finir = suite)) };
  const pris = f.lab.prendre(CHAT);
  assert.equal(f.depot()[0], 'Déposez un modèle');
  await attendre(430);
  assert.deepEqual(f.depot(), ['Axolithe étudie Essai 16B', 'La première fois prend quelques secondes.']);
  finir();
  await pris;
  assert.equal(f.page.dataset.phase, 'pret');
  delete f.lent;
  await f.lab.prendre(CHAT);
  await attendre(430);
  assert.equal(f.page.dataset.phase, 'pret', 'une courte ne la rend pas');
});

test('un dossier à plusieurs modèles : la liste s’ouvre une fois, et celui qu’on y prend se montre', async t => {
  const un = chat(),
    autre = { ...un.file, path: 'D:\\LLMs\\Autre-9B.gguf', name: 'Autre 9B', bytes: 18 * GO },
    f = await monter(t, { 'lab/preview': ({ path }) => (path === 'D:\\LLMs' ? { choices: [un.file, autre] } : un) });
  await f.lab.prendre('D:\\LLMs');
  assert.deepEqual(f.depot(), ['Ce dossier contient 2 modèles', 'Choisissez celui à convertir.']);
  const lignes = document.body.querySelectorAll('.menu-lignes button');
  assert.deepEqual(lignes.map(lu), ['Essai 16B30 Go', 'Autre 9B18 Go', 'Un autre fichier…']);
  await f.lab.suivre(REPOS);
  assert.ok(document.body.querySelector('.menu-lignes').montre, 'le reste de la page change, la liste reste ouverte');
  lignes[0].click();
  await attendre();
  assert.deepEqual([f.demandes('lab/preview').at(-1), f.page.dataset.phase], [{ path: CHAT, guess: true }, 'pret']);
});

test('« Choisir un modèle », pressé avant que la liste soit lue, l’attend ; sans aucun modèle, le système en fait choisir un', async t => {
  const modele = chat(),
    f = await monter(t, { 'lab/preview': modele, lab: { card: 24 * GO, files: [modele.file] } }, { choisi: 'E:\\choisi.gguf' });
  let finir;
  f.lent = { lab: new Promise(suite => (finir = suite)) };
  const lue = f.lab.montrer();
  f.bouton('Choisir un modèle').click();
  await attendre();
  assert.equal(document.body.querySelectorAll('.menu-lignes button').length, 0);
  finir();
  await lue;
  await attendre();
  assert.equal(document.body.querySelectorAll('.menu-lignes button').length, 2);
  assert.equal(f.demandes('lab/preview').length, 0);
  const vide = await monter(t, { 'lab/preview': modele }, { choisi: 'E:\\choisi.gguf' });
  vide.bouton('Choisir un modèle').click();
  await attendre();
  assert.deepEqual(vide.demandes('lab/preview'), [{ path: 'E:\\choisi.gguf', guess: true }]);
});

test('une première lecture, lente, n’écrase pas la seconde : ni la liste, ni l’étude commencée entre-temps', async t => {
  const modele = chat({ analysis: 'none', mesure: false }),
    f = await monter(t, { 'lab/preview': modele });
  // La page se montre : la liste du serveur est encore vide, et sa réponse traîne.
  let finir;
  const vieille = { card: 24 * GO, files: [] },
    neuve = { card: 24 * GO, files: [modele.file] };
  f.reponses.lab = vieille;
  f.lent = { lab: new Promise(suite => (finir = suite)) };
  const premiere = f.lab.montrer();
  await attendre();
  // Elle se montre de nouveau, le modèle est là, et on le choisit.
  f.lent = {};
  f.reponses.lab = neuve;
  await f.lab.montrer();
  await f.lab.prendre(CHAT);
  assert.equal(f.page.dataset.phase, 'analyse');
  finir();
  await premiere;
  assert.equal(f.page.dataset.phase, 'analyse', 'l’étude reste montrée');
  f.bouton('Arrêter').click();
  await attendre();
  f.bouton('Choisir un modèle').click();
  await attendre();
  assert.equal(document.body.querySelectorAll('.menu-lignes button').length, 2, 'le modèle est toujours dans la liste');
});

test('déposer : un modèle connu se reconnaît, un dossier aussi ; un autre se choisit par le système ; le reste est refusé', async t => {
  const modele = chat(),
    morceaux = { ...modele.file, name: 'Grand-4B', file: 'model-00001-of-00033.safetensors', path: 'D:\\LLMs\\Grand-4B\\model-00001-of-00033.safetensors', pieces: 33 },
    f = await monter(t, { 'lab/preview': modele, lab: { card: 24 * GO, files: [modele.file, morceaux] } }, { choisi: 'E:\\choisi.gguf' }),
    deposer = async (fichier, dossier = false) => {
      f.page.dire('drop', { dataTransfer: { files: [fichier], items: [{ webkitGetAsEntry: () => ({ isDirectory: dossier }) }] } });
      await attendre();
      return f.demandes('lab/preview').at(-1)?.path;
    };
  assert.equal(await deposer({ name: 'photo.png', size: 3 }), undefined);
  assert.deepEqual(f.depot(), ['photo.png n’est pas un modèle', 'Axolithe lit les fichiers .safetensors et .gguf.']);
  assert.equal(await deposer({ name: modele.file.file, size: 12 }), 'E:\\choisi.gguf', 'même nom, autre poids : ce n’est pas lui');
  assert.equal(await deposer({ name: modele.file.file, size: 30 * GO }), CHAT);
  assert.equal(await deposer({ name: 'Grand-4B', size: 0 }, true), morceaux.path);
  assert.equal(await deposer({ name: 'Inconnu', size: 0 }, true), 'E:\\choisi.gguf');
});

// ------------------------------------------------------------------------------------------------ un modèle de chat
test('prêt : son poids, celui qu’il aura, ses tokens sûrs, la durée ; glisser ne redemande rien au serveur', async t => {
  const f = await avecUnChat(t, chat());
  assert.equal(lu(f.un('.lab-nom')), 'Essai 16B');
  const avant = f.appels.length;
  f.regler(0, 12);
  assert.match(f.passage().dit, /^30 Go[\d,]+ Go$/);
  assert.ok(f.passage().allume);
  assert.match(f.dit(), /^Environ 9\d\d tokens sûrs sur 1 000 identiques à l’original$/);
  assert.equal(lu(f.un('.lab-temps')), '4 min');
  assert.deepEqual(f.gestes(), ['Réduire']);
  f.regler(1, 1);
  assert.deepEqual(f.reglages().map(un => lu(un.children.at(-1))), ['12 Go', '64 K']);
  assert.deepEqual(f.saisies().map(un => un.getAttribute('aria-valuetext').replaceAll('\u00a0', ' ')), ['12 Go', '64 K']);
  assert.equal(f.appels.length, avant);
  f.un('.lab-cran').click();
  assert.equal(lu(f.un('.lab-reglage').children.at(-1)), '24 Go', '« votre carte »');
});

test('deux cartes : la première, puis les deux ensemble, chacune son repère', async t => {
  const f = await avecUnChat(t, chat({ ensemble: 36 })),
    reperes = f.tous('.lab-crans .lab-cran');
  assert.deepEqual(reperes.map(lu), ['votre carte', 'vos deux cartes']);
  reperes[1].click();
  assert.equal(lu(f.un('.lab-reglage').children.at(-1)), '36 Go');
});

test('les tokens sûrs ne sont jamais plus précis que ce que le serveur sait ; comptés, ils le disent', async t => {
  const phrase = async safe => {
    const f = await avecUnChat(t, chat({ taille: { safe } }));
    f.regler(0, 12);
    return [f.dit().split(' tokens')[0], f.un('.lab-dit').children[0].dataset.tip.split('.')[0]];
  };
  assert.deepEqual(await phrase({ over: 999 }), ['Plus de 999', 'Prévu d’après l’analyse']);
  assert.deepEqual(await phrase({ under: 980 }), ['Moins de 980', 'Prévu d’après l’analyse']);
  assert.deepEqual(await phrase({ about: 992 }), ['Environ 992', 'Prévu d’après l’analyse']);
  assert.deepEqual(await phrase({ about: 993, counted: true }), ['993', 'Compté sur de vrais textes, une fois la version faite']);
});

test('le contexte s’arrête où le modèle s’arrête ; sans carte connue, pas de « votre carte », et la plus petite taille qui tienne', async t => {
  const f = await avecUnChat(t, chat({ max: 256, carte: 0 }));
  assert.ok(f.un('.lab-crans .lab-cran'), 'sa mémoire est connue par la liste');
  f.regler(1, 5);
  assert.deepEqual([lu(f.tous('.lab-reglage')[1].children.at(-1)), f.tous('input')[1].value], ['256 K', '3']);
  assert.equal(f.bulle, 'Ce modèle s’arrête à 256 K.', 'arrêtée là, elle dit pourquoi');
  assert.equal(f.tous('input')[1].getAttribute('aria-valuetext').replaceAll('\u00a0', ' '), '256 K. Ce modèle s’arrête à 256 K.');
  f.regler(1, 2);
  assert.equal(f.tous('.lab-reglage')[1].children.at(-1).dataset.tip, undefined);
  const sans = await avecUnChat(t, chat({ carte: 0 }), {}, { lab: { card: null, files: [] } });
  assert.equal(sans.tous('.lab-crans .lab-cran').length, 0);
  assert.doesNotMatch(sans.dit(), /trop petit/);
  sans.regler(0, Number(sans.tous('input')[0].value) - 1);
  assert.match(sans.dit(), /trop petit/);
});

test('ce qui devine les mots a sa ligne et sa place, qui suit le contexte ; ôté, elle va au modèle, et la version s’écrit ainsi', async t => {
  const f = await avecUnChat(t, chat());
  assert.equal(f.un('.lab-reglage.court').hidden, true, 'ce modèle n’a rien pour deviner');
  f.reponses['lab/preview'] = ({ guess }) => chat({ devineur: 'mtp', devine: guess });
  await f.lab.prendre(CHAT);
  const ligne = f.un('.lab-reglage.court'),
    lignes = () => ligne.children.slice(0, 2).map(lu);
  assert.deepEqual([ligne.hidden, ...lignes()], [false, 'MTP', '1,5 Go']);
  f.regler(1, 0);
  assert.deepEqual(lignes(), ['MTP', '1,1 Go']);
  assert.equal(f.demandes('lab/preview').length, 2, 'glisser ne redemande rien');
  f.regler(1, 2);
  f.regler(0, 12);
  const avant = f.dit();
  await ligne.querySelector('button').onclick();
  await attendre();
  assert.equal(f.demandes('lab/preview').at(-1).guess, false);
  assert.deepEqual(lignes(), ['MTP', '0 Go']);
  assert.match(ligne.dataset.tip, /^Sans lui/);
  assert.notEqual(f.dit(), avant, 'la même carte porte un modèle plus fidèle');
  await f.bouton('Réduire').onclick();
  await attendre();
  assert.deepEqual(f.demandes('lab/convert').at(-1), { path: CHAT, go: 12, context: 128 * K, guess: false });
  // Un autre modèle, ou le même choisi de nouveau : sa place se garde d'office.
  f.reponses['lab/preview'] = ({ guess }) => chat({ devineur: 'dflash', devine: guess });
  f.lab.suivre({ ...REPOS, path: CHAT });
  await attendre();
  await f.lab.prendre(CHAT);
  assert.deepEqual(lignes(), ['DFLASH', '1,5 Go']);
});

test('trop petit : ce qui le ferait tenir se propose, là où il reste fidèle ; sinon un contexte plus court', async t => {
  const f = await avecUnChat(t, chat());
  f.regler(0, 7);
  assert.match(f.dit(), /^7 Go, c’est trop petit · il lui en faut au moins \d+ avec ce contexte$/);
  assert.equal(f.passage().allume, false);
  const [propose, reduire] = f.gestes();
  assert.match(propose, /^Prendre \d+ Go$/);
  assert.equal(f.bouton(reduire).dataset.tip, 'Trop petit pour ce modèle.');
  f.bouton(propose).click();
  assert.doesNotMatch(f.dit(), /trop petit/);
  // `change(contexte, go)` : ce que le serveur dirait de cette taille.
  const propositions = async change => {
    const autre = chat();
    autre.grid = autre.grid.map(({ context, sizes }) => ({ context, sizes: sizes.map(une => ({ ...une, already: false, ...change(context / K, une.go) })) }));
    const page = await avecUnChat(t, autre);
    return page.gestes()[0];
  };
  assert.equal(await propositions((_, go) => ({ fits: go > 28, safe: go < 33 ? { under: 980 } : { about: 990 } })), 'Prendre 33 Go');
  assert.equal(await propositions((_, go) => ({ fits: go > 28, safe: { under: 980 } })), 'Prendre 29 Go', 'aucune n’est fidèle : la première qui tienne');
  // Aucune taille n'y suffit à ce contexte : un plus court, de même.
  assert.equal(await propositions(k => ({ fits: k <= 64 })), 'Contexte à 64 K');
  assert.equal(await propositions(k => ({ fits: k <= 64, safe: k === 64 ? { under: 980 } : { about: 990 } })), 'Contexte à 32 K');
  assert.equal(await propositions(() => ({ fits: false })), 'Réduire', 'rien n’y suffit');
  const immense = await avecUnChat(t, chat({ taille: { fits: false, already: false } }));
  assert.equal(immense.dit(), '24 Go, c’est trop petit · même 48 Go n’y suffiraient pas avec ce contexte');
});

test('il tient en entier, ou le disque est plein : « Réduire » reste là, éteint, avec sa raison', async t => {
  const f = await avecUnChat(t, chat());
  f.regler(0, 48);
  assert.equal(f.dit(), 'Il tient en entier · rien à réduire');
  assert.deepEqual([f.passage().allume, f.bouton('Réduire').dataset.tip], [false, 'L’original suffit.']);
  assert.equal(f.bouton('?').getAttribute('aria-disabled'), 'true');
  const plein = await avecUnChat(t, chat({ taille: { short: 5.6 * GO } }));
  assert.equal(plein.dit(), 'Il manque 5,6 Go sur le disque D:');
  assert.equal(plein.bouton('Réduire').dataset.tip, 'Pas assez de place sur le disque.');
  plein.bouton('Réduire').click();
  assert.equal(plein.demandes('lab/convert').length, 0);
});

test('jamais mesuré : « Estimation », rien à comparer, et la partie ne dit pas à quoi elle sert', async t => {
  const f = await avecUnChat(t, chat({ mesure: false, analysis: null }));
  assert.equal(f.dit(), 'Estimation');
  assert.equal(f.bouton('?').dataset.tip, 'Rien à comparer pour l’instant');
  assert.equal(f.panneau(), null);
  assert.equal(f.demandes('lab/analysis').filter(Boolean).length, 0, 'son moteur ne sait pas l’étudier');
});

test('le classement : ouvert d’office, le nom du serveur tel quel ; elle y monte avec la taille ; il se ferme et se rouvre', async t => {
  const f = await avecUnChat(t, chat()),
    lignes = () => f.panneau().querySelectorAll('li').toSorted((a, b) => a.getAttribute('aria-posinset') - b.getAttribute('aria-posinset')),
    rang = () => lignes().findIndex(une => une.classList.contains('sienne'));
  f.regler(0, 12);
  const bas = rang();
  assert.equal(lignes().length, 6);
  assert.deepEqual([lu(lignes()[bas].children[0]), lignes()[bas].dataset.tip], ['NOM D’ESSAI 12/128', 'Bulle d’essai, 12 Go.']);
  assert.match(lu(lignes()[0].children[1]), /^\d+,\d Go$/);
  f.regler(0, 24);
  assert.ok(rang() < bas, 'plus lourde, plus fidèle');
  assert.equal(lu(lignes()[rang()].children[0]), 'NOM D’ESSAI 24/128');
  f.bouton('?').click();
  assert.deepEqual([f.panneau(), f.bouton('?').getAttribute('aria-expanded')], [null, 'false']);
  f.bouton('?').click();
  f.panneau().querySelector('.lab-fermer').click();
  assert.equal(f.panneau(), null);
});

test('sans nom donné par le serveur, la ligne dit « Votre version », et n’a pas de bulle', async t => {
  const f = await avecUnChat(t, chat({ taille: { name: undefined, said: undefined } })),
    sienne = f.panneau().querySelector('li.sienne');
  assert.deepEqual([lu(sienne.children[0]), sienne.dataset.tip], ['Votre version', undefined]);
});

test('la phrase du classement suit le rang et le poids', async t => {
  const phrase = async (rank, bytes, equals) => {
    const f = await avecUnChat(t, chat({ taille: { rank, equals, bytes: bytes * GO, card: bytes * GO, fits: true, already: false } }));
    return lu(f.panneau().querySelector('p'));
  };
  // (Du modèle d'essai : Q8_0 15,9 Go, Q6_K 12,4, Q5_K_M 10,7, Q4_K_M 9,2, Q3_K_M 7,5.)
  assert.equal(await phrase(3, 8), 'Plus légère et plus fidèle qu’un Q4_K_M.');
  assert.equal(await phrase(4, 7.5), 'Le poids d’un Q3_K_M, en plus fidèle.');
  assert.equal(await phrase(4, 8), 'Plus fidèle qu’un Q3_K_M, moins qu’un Q4_K_M.');
  assert.equal(await phrase(0, 19), 'Plus lourde et plus fidèle qu’un Q8_0.');
  assert.equal(await phrase(5, 6), 'Moins fidèle qu’un Q3_K_M.');
  // Ce que la mesure ne distingue pas se dit égal, quel que soit le rang où le hasard l'a mise.
  assert.equal(await phrase(2, 9.5, 'Q6_K'), 'Aussi fidèle qu’un Q6_K, en plus léger.');
  assert.equal(await phrase(1, 9.5, 'Q6_K'), 'Aussi fidèle qu’un Q6_K, en plus léger.');
});

test('une grande table lue sur le disque ne se compte pas sur la carte : le classement, la phrase et le haut le disent', async t => {
  const f = await avecUnChat(t, chat({ table: 20, taille: { rank: 3, bytes: 28 * GO, card: 8 * GO, fits: true, already: false } })),
    colonnes = () => lu(f.panneau().querySelector('.lab-colonnes')),
    poids = () => [...f.panneau().querySelectorAll('li')].map(ligne => lu(ligne.children[1]));
  assert.match(colonnes(), /Sur la carte$/);
  assert.equal(poids().at(-1), '8,0 Go');
  // (Q4_K_M : 9,2 Go sur la carte, 29,2 en tout.)
  assert.ok(poids().includes('9,2 Go'), poids().join(' '));
  assert.equal(lu(f.panneau().querySelector('p')), 'Plus légère et plus fidèle qu’un Q4_K_M.');
  assert.match(f.dit(), / · 8 Go sur la carte$/);
  assert.match(f.un('.lab-dit').children.at(-1).dataset.tip, /lue sur le disque/);
  // Sans elle, le poids est celui du fichier, et rien de plus ne se dit.
  const sans = await avecUnChat(t, chat());
  assert.match(lu(sans.panneau().querySelector('.lab-colonnes')), /Poids$/);
  assert.doesNotMatch(sans.dit(), /sur la carte/);
});

// ------------------------------------------------------------------------------------------------ ce qu'il faut savoir de plus
test('une version qui ne verra pas les images le dit, prête, pendant la réduction, puis faite et prise', async t => {
  const f = await avecUnChat(t, chat({ vision: false }));
  f.regler(0, 12);
  assert.match(f.dit(), /identiques à l’original · texte seul$/);
  await f.lab.suivre({ ...REPOS, state: 'running', path: CHAT, written: GO, total: 8 * GO });
  assert.match(f.dit(), /identiques à l’original · texte seul$/);
  const fait = chat({ vision: false, faites: ['12/128'] });
  f.reponses['lab/preview'] = fait;
  await f.lab.suivre({ ...REPOS, state: 'done', path: CHAT });
  assert.match(f.dit(), /^Prêt pour 12 Go · environ .* · texte seul$/);
  f.reponses.lab = { card: 24 * GO, files: [fait.file, { path: fait.grid[2].sizes[6].made, used: true }] };
  await f.lab.montrer();
  assert.equal(f.dit(), 'C’est votre modèle · contexte 128 K · texte seul');
  // Celle qui les voit, ou dont le serveur ne dit rien : rien de plus.
  for (const vision of [true, null]) assert.match((await avecUnChat(t, chat({ vision }))).dit(), /identiques à l’original$/);
});

test('une vidéo dont une part attend en mémoire vive le dit, et plus quand elle tient ; ce qui l’empêche de tourner passe avant', async t => {
  const f = await avecUneVideo(t);
  f.regler(0, 12);
  assert.match(f.dit(), / · avec l’aide de la mémoire vive$/);
  await f.lab.suivre({ ...REPOS, state: 'running', path: VIDEO, written: GO, total: 20 * GO });
  assert.match(f.dit(), / · avec l’aide de la mémoire vive$/);
  await f.lab.suivre({ ...REPOS, state: 'cancelled', path: VIDEO });
  f.regler(0, 32);
  assert.equal(f.dit(), 'Comme l’original, estimation');
  const muet = await avecUneVideo(t, { file: { runs: false } });
  muet.regler(0, 12);
  assert.equal(muet.dit(), 'Comme l’original, estimation · Axolithe ne sait pas encore le faire tourner');
  // La moitié d'une paire : le serveur dit ce qui manque, et c'est cela qui est vrai.
  const moitie = await avecUneVideo(t, { file: { runs: false, missing: 'wan-high.safetensors ne sert pas seul.' } });
  assert.match(moitie.dit(), / · il lui manque son second fichier$/);
  assert.equal(moitie.un('.lab-dit').children.at(-1).dataset.tip, 'wan-high.safetensors ne sert pas seul.');
});

test('trop longue pour la fenêtre, ce que la phrase dit de plus passe dans sa bulle, et en revient quand la fenêtre s’élargit', async t => {
  const f = await avecUneVideo(t),
    phrase = f.un('.lab-dit'),
    bulle = () => phrase.children.at(-1).dataset.tip;
  assert.equal(phrase.children[0].dataset.tipSide, 'under', 'sa bulle ne couvre pas le nom');
  Object.assign(phrase, { clientWidth: 300, scrollWidth: 420 });
  f.placer(920);
  assert.equal(f.dit(), 'Comme l’original, estimation');
  assert.equal(bulle(), 'Personne ne l’a encore comparé à l’original. Avec l’aide de la mémoire vive.');
  phrase.clientWidth = 500;
  f.placer(1100);
  assert.equal(f.dit(), 'Comme l’original, estimation · avec l’aide de la mémoire vive');
  // Ce que le serveur dit passe dans la bulle sans changer d'une lettre : un nom de fichier garde sa minuscule.
  const moitie = await avecUneVideo(t, { file: { runs: false, missing: 'wan-high.safetensors ne sert pas seul.' } });
  Object.assign(moitie.un('.lab-dit'), { clientWidth: 300, scrollWidth: 420 });
  moitie.placer(920);
  assert.equal(moitie.un('.lab-dit').children.at(-1).dataset.tip, 'Personne ne l’a encore comparé à l’original. wan-high.safetensors ne sert pas seul.');
});

test('une erreur trop longue pour la fenêtre se lit entière dans sa bulle ; après elle, la phrase revient', async t => {
  const f = await avecUneVideo(t),
    phrase = f.un('.lab-dit'),
    avant = f.dit();
  f.refus['lab/convert'] = { message: 'Le disque ne répond plus.' };
  f.bouton('Réduire').click();
  await attendre();
  assert.equal(f.dit(), 'Le disque ne répond plus.');
  const [erreur] = phrase.children;
  erreur.dire('pointerover', {});
  assert.equal(erreur.dataset.tip, undefined, 'entière à l’écran : rien à redire');
  Object.assign(phrase, { clientWidth: 100, scrollWidth: 300 });
  erreur.dire('pointerover', {});
  assert.equal(erreur.dataset.tip, 'Le disque ne répond plus.');
  Object.assign(phrase, { clientWidth: 0, scrollWidth: 0 });
  f.regler(0, 24);
  assert.equal(f.dit(), avant);
});

// ------------------------------------------------------------------------------------------------ réduire, puis s'en servir
test('réduire : la taille et le contexte partent, la page suit le fil, et rien ne se règle ni ne se choisit ailleurs', async t => {
  const f = await avecUnChat(t, chat(), {}, { 'lab/convert': { ...REPOS, state: 'running', path: CHAT, total: 8 * GO } });
  f.regler(0, 12);
  f.bouton('Réduire').click();
  await attendre();
  assert.deepEqual(f.demandes('lab/convert'), [{ path: CHAT, go: 12, context: 128 * K, guess: true }]);
  assert.deepEqual([f.page.dataset.phase, f.gestes(), lu(f.un('.lab-temps')), f.panneau()], ['cours', ['Arrêter'], '0 %', null]);
  await f.lab.suivre({ ...REPOS, state: 'running', path: CHAT, written: 3.6 * GO, total: 8 * GO, parts: parties(20) });
  assert.deepEqual([lu(f.un('.lab-temps')), lu(f.avance)], ['45 %', '45 %']);
  assert.match(f.dit(), /tokens sûrs/);
  assert.equal(f.un('.lab-nom').getAttribute('aria-disabled'), 'true');
  assert.ok(f.saisies().every(un => un.disabled));
  await f.lab.prendre(VIDEO);
  assert.equal(f.page.dataset.phase, 'cours', 'un autre modèle attend');
  // Les cartes sont prises : ce qu'elle attend.
  await f.lab.suivre({ ...REPOS, state: 'running', path: CHAT, written: 3.6 * GO, total: 8 * GO, why: 'La carte est prise : la suite viendra.' });
  assert.equal(f.dit(), 'La carte est prise : la suite viendra');
  f.bouton('Arrêter').click();
  await attendre();
  assert.equal(f.demandes('generation/conversion/cancel').length, 1);
  await f.lab.suivre({ ...REPOS, state: 'cancelled', path: CHAT });
  assert.deepEqual([f.page.dataset.phase, f.gestes(), lu(f.avance)], ['pret', ['Réduire'], '']);
  assert.equal(lu(f.un('.lab-reglage').children.at(-1)), '12 Go', 'la taille choisie reste');
});

/** Écrite, la version apprend de son original : tel que le serveur le dit après chaque pas. */
const enLecon = (learning, plus = {}) => ({ ...REPOS, state: 'running', path: CHAT, go: 12, context: 128 * K, written: 8 * GO, total: 8 * GO, learning, ...plus }),
  COMMENCE = { step: 0, most: 400, pace: 0, gains: [[0, 0]], coming: [], ends: 400 },
  AVANCE = { step: 120, most: 400, pace: 1.5, gains: [[0, 0], [40, 0.05], [120, 0.068]], coming: [[200, 0.075], [400, 0.085]], ends: 400 },
  /** La page ouverte pendant ce temps. */
  pendantLaLecon = (t, learning, modele = chat()) =>
    monter(t, { 'lab/preview': modele, 'generation/conversion': enLecon(learning), 'generation/conversion/learning': ({ until }) => enLecon({ ...AVANCE, until }) });

test('écrite, elle apprend : ce qu’elle a gagné, la courbe, et où elle s’arrête ; tirer ne demande rien avant de lâcher', async t => {
  const f = await pendantLaLecon(t, COMMENCE);
  assert.deepEqual([f.dit(), lu(f.un('.lab-temps')), f.gestes()], ['Elle apprend de l’original', '', ['S’arrêter là']], 'rien ne se mesure encore');
  const [reglage] = f.reglages(),
    valeur = () => lu(reglage.children.at(-1)),
    courbe = reglage.querySelector('.lab-courbe'),
    [tirer] = f.saisies();
  assert.deepEqual([f.reglages().length, lu(reglage.children[0]), valeur(), courbe.classList.contains('connue')], [1, 'S’arrêter à', '', false]);
  await f.lab.suivre(enLecon(AVANCE));
  assert.deepEqual([f.dit(), lu(f.un('.lab-temps')), lu(f.avance)], ['Elle apprend de l’original · 7 % plus proche', '7 min', '7 min']);
  assert.deepEqual([valeur(), tirer.value, courbe.classList.contains('connue')], ['10 min · 9 %', '400', true]);
  assert.ok(reglage.querySelector('.lab-cran').classList.contains('dessus'), 'elle s’arrête seule');
  f.regler(0, 200);
  assert.deepEqual([valeur(), f.demandes('generation/conversion/learning')], ['5 min · 8 %', []]);
  // Ce qui est appris ne se défait pas.
  f.regler(0, 10);
  assert.equal(valeur(), '3 min · 7 %');
  const lacher = async pas => {
    f.regler(0, pas);
    tirer.onchange();
    await attendre();
    return f.demandes('generation/conversion/learning').at(-1);
  };
  assert.deepEqual(await lacher(200), { until: 200 });
  assert.deepEqual([valeur(), lu(f.un('.lab-temps'))], ['5 min · 8 %', '2 min']);
  assert.deepEqual(await lacher(398), { until: null }, 'ramené là où elle s’arrête seule');
  await lacher(300);
  reglage.querySelector('.lab-cran').click();
  await attendre();
  assert.deepEqual([f.demandes('generation/conversion/learning').at(-1), valeur()], [{ until: null }, '10 min · 9 %']);
});

test('« S’arrêter là » garde ce qu’elle a appris ; puis elle se compte, et elle est prête', async t => {
  const f = await pendantLaLecon(t, AVANCE, chat({ faites: ['12/128'], taille: { learnt: 0.068 } }));
  f.bouton('S’arrêter là').click();
  await attendre();
  assert.deepEqual(f.demandes('generation/conversion/learning'), [{ until: 0 }]);
  assert.deepEqual([f.dit(), f.gestes(), f.un('.lab-pied').classList.contains('vu')], ['Elle garde ce qu’elle a appris', [], false]);
  await f.lab.suivre(enLecon(AVANCE, { why: 'Elle répond aux textes qui la jugent.' }));
  assert.deepEqual([f.dit(), f.gestes()], ['Elle répond aux textes qui la jugent', ['Arrêter']]);
  await f.lab.suivre(enLecon(AVANCE, { state: 'done' }));
  assert.match(f.dit(), /^Prêt pour 12 Go · /);
  assert.match(f.un('.lab-dit').children[1].dataset.tip, /Apprendre l’a rapprochée de l’original de 7.%\.$/);
  assert.equal(f.reglages().length, 2, 'la taille et le contexte reviennent');
});

test('une version qui n’a pas appris le dit, dit pourquoi, et peut le faire sans rien refaire ; elle peut aussi apprendre encore', async t => {
  const pourquoi = 'Elle n’a pas appris de l’original : la mémoire a manqué.',
    faite = plus => chat({ faites: ['12/128'], taille: { teachable: true, ...plus } }),
    f = await avecUnChat(t, faite({ unlearnt: pourquoi })),
    { made } = faite().grid[2].sizes[6];
  f.regler(0, 12);
  assert.match(f.dit(), /^Prêt pour 12 Go · n’a pas appris de l’original · environ 9\d\d tokens sûrs/);
  assert.equal(f.un('.lab-dit').children[1].dataset.tip, pourquoi);
  assert.deepEqual(f.gestes(), ['Ouvrir le dossier', 'Faire apprendre', 'L’utiliser']);
  f.reponses['lab/learn'] = enLecon(null, { target: made, why: 'Elle se prépare à apprendre de l’original.' });
  f.bouton('Faire apprendre').click();
  await attendre();
  assert.deepEqual(f.demandes('lab/learn'), [{ path: CHAT, target: made }]);
  assert.equal(f.demandes('lab/convert').length + f.demandes('lab/analysis').filter(Boolean).length, 0, 'rien ne se refait');
  // (Tout est écrit : ce qu'elle attend ne se compte pas en octets.)
  assert.deepEqual([f.page.dataset.phase, f.dit(), lu(f.un('.lab-temps')), f.gestes()], ['cours', 'Elle se prépare à apprendre de l’original', '', ['Arrêter']]);
  await f.lab.suivre(enLecon(AVANCE));
  assert.deepEqual(f.gestes(), ['S’arrêter là']);
  f.reponses['lab/preview'] = faite({ learnt: 0.068 });
  await f.lab.suivre(enLecon(AVANCE, { state: 'done' }));
  assert.doesNotMatch(f.dit(), /pas appris/);
  assert.deepEqual(f.gestes(), ['Ouvrir le dossier', 'Apprendre encore', 'L’utiliser']);
  // Elle n'y gagnerait presque rien : ce n'est pas un défaut, et le geste reste, avec sa raison.
  const pareille = await avecUnChat(t, faite({ needless: true }));
  pareille.regler(0, 12);
  assert.doesNotMatch(pareille.dit(), /pas appris/);
  assert.match(pareille.bouton('Faire apprendre').dataset.tip, /presque rien/);
  assert.deepEqual([f.un('.lab-reglage').hidden, lu(f.un('.lab-reglage').children.at(-1))], [false, '12 Go'], 'la taille reste');
});

test('ce que l’analyse garde pour les prochaines versions se voit dans la liste, et se libère', async t => {
  const f = await avecUnChat(t, chat({ garde: 23 * GO })),
    lignes = async () => {
      f.un('.lab-nom').click();
      await attendre();
      return document.body.querySelectorAll('.menu-lignes button');
    },
    garde = (await lignes()).at(-1);
  assert.match(lu(garde), /^Libérer la place gardée23 Go$/);
  assert.match(garde.dataset.tip, /quelques minutes/);
  f.reponses['lab/release'] = { freed: 23 * GO };
  f.reponses['lab/preview'] = chat();
  garde.click();
  await attendre();
  assert.deepEqual(f.demandes('lab/release'), [{ path: CHAT }]);
  assert.match(lu((await lignes()).at(-1)), /^Un autre fichier/);
});

test('finie : prête pour cette taille seulement ; « L’utiliser » la choisit sans quitter la page', async t => {
  const f = await avecUnChat(t, chat());
  f.regler(0, 12);
  await f.lab.suivre({ ...REPOS, state: 'running', path: CHAT, total: 8 * GO });
  const fait = chat({ faites: ['12/128'] }),
    { made } = fait.grid[2].sizes[6];
  f.reponses['lab/preview'] = fait;
  await f.lab.suivre({ ...REPOS, state: 'done', path: CHAT, written: 8 * GO, total: 8 * GO });
  assert.match(f.dit(), /^Prêt pour 12 Go · environ 9\d\d tokens sûrs/);
  assert.deepEqual([f.gestes(), f.changes], [['Ouvrir le dossier', 'L’utiliser'], ['llm']]);
  f.bouton('Ouvrir le dossier').click();
  f.reponses.lab = { card: 24 * GO, files: [fait.file, { ...fait.file, path: made, method: null, used: true }] };
  f.bouton('L’utiliser').click();
  await attendre();
  assert.deepEqual([f.demandes('lab/folder'), f.demandes('lab/use')], [[{ path: made }], [{ path: CHAT, target: made }]]);
  assert.equal(f.dit(), 'C’est votre modèle · contexte 128 K');
  assert.equal(f.bouton('Utilisé').dataset.tip, 'Il répond déjà dans le chat.');
  f.regler(0, 13);
  assert.deepEqual(f.gestes(), ['Réduire'], 'une autre taille est une autre version');
});

test('ratée, elle dit pourquoi jusqu’au geste suivant, et peut recommencer ; un geste refusé aussi', async t => {
  const f = await avecUnChat(t, chat());
  await f.lab.suivre({ ...REPOS, state: 'running', path: CHAT });
  await f.lab.suivre({ ...REPOS, state: 'error', path: CHAT, error: 'Le disque est plein.' });
  assert.deepEqual([f.dit(), f.gestes()], ['Le disque est plein.', ['Réduire']]);
  f.regler(0, 13);
  assert.match(f.dit(), /tokens sûrs/);
  f.refus['lab/convert'] = { message: 'Le moteur de génération n’est pas encore installé.' };
  f.bouton('Réduire').click();
  await attendre();
  assert.deepEqual([f.page.dataset.phase, f.dit()], ['pret', 'Le moteur de génération n’est pas encore installé.']);
});

test('ouverte au milieu d’une réduction, la page montre son modèle, sa taille, son contexte et ce qui est écrit', async t => {
  const f = await monter(t, { 'lab/preview': chat(), 'generation/conversion': { ...REPOS, state: 'running', path: CHAT, go: 14, context: 64 * K, written: 2 * GO, total: 8 * GO, parts: parties(60) } });
  assert.deepEqual([f.page.dataset.phase, lu(f.un('.lab-temps'))], ['cours', '25 %']);
  assert.deepEqual(f.reglages().map(un => lu(un.children.at(-1))), ['14 Go', '64 K']);
});

test('une réduction commencée ailleurs éteint « Réduire »', async t => {
  const f = await avecUnChat(t, chat());
  await f.lab.suivre({ ...REPOS, state: 'running', path: 'E:\\autre.safetensors', written: GO, total: 4 * GO });
  assert.deepEqual([f.page.dataset.phase, f.bouton('Réduire').dataset.tip, lu(f.avance)], ['pret', 'Une conversion est déjà en cours.', '25 %']);
});

// ------------------------------------------------------------------------------------------------ une image, une vidéo
test('une vidéo : pas de contexte, sa note et « estimation », rien à comparer ; réduite, elle se prend par son fichier', async t => {
  const f = await avecUneVideo(t);
  assert.ok(f.tous('.lab-reglage')[1].hidden);
  assert.deepEqual([f.dit(), f.passage().dit, f.panneau()], ['Comme l’original, estimation · avec l’aide de la mémoire vive', '39,1 Go20 Go', null]);
  assert.equal(f.un('.lab-dit').children[0].dataset.tip, 'Personne ne l’a encore comparé à l’original.');
  f.regler(0, 6);
  assert.deepEqual([f.dit(), f.gestes()], ['6 Go, c’est trop petit · il lui en faut au moins 8', ['Prendre 8 Go', 'Réduire']]);
  f.bouton('Prendre 8 Go').click();
  f.bouton('Réduire').click();
  await attendre();
  assert.deepEqual(f.demandes('lab/convert'), [{ path: VIDEO }]);
  const faite = await avecUneVideo(t, { faite: FAITE });
  faite.bouton('L’utiliser').click();
  await attendre();
  assert.deepEqual(faite.demandes('lab/use'), [{ path: FAITE }]);
});

test('un modèle qu’Axolithe ne sait pas faire tourner se réduit, et ne s’utilise pas', async t => {
  const muet = { fits: null, ram: 0, layers: null, already: false, quality: 3 },
    f = await avecUneVideo(t, { taille: muet, file: { name: 'tout-neuf-14b', kind: null, runs: false } });
  assert.deepEqual([f.dit(), f.gestes()], ['Comme l’original, estimation · Axolithe ne sait pas encore le faire tourner', ['Réduire']]);
  const fait = await avecUneVideo(t, { faite: FAITE, taille: { ...muet, made: FAITE }, file: { runs: false } });
  assert.deepEqual(fait.gestes(), ['Ouvrir le dossier']);
  const plein = await avecUneVideo(t, { forecast: { disk: { needed: 22 * GO, free: 16.4 * GO, enough: false } } });
  assert.equal(plein.dit(), 'Il manque 5,6 Go sur le disque F:');
});
