/**
 * Les extensions : leur page dans les Paramètres, et ce qu'Axolithe demande avant qu'une d'elles agisse. La maquette ne les a pas.
 * La page parle au vrai serveur ; l'agenda qu'il joint est imité ici, d'après la spécification (MCP, 2026-07-28).
 */
import { createServer } from 'node:http';
import { enCours, passage } from './fil.mjs';

const OUTILS = ['list_events', 'create_event', 'update_event', 'delete_event'];
/** Un agenda sur cet ordinateur : `{adresse, fermer}`. */
async function agenda() {
  const serveur = createServer(async (demande, reponse) => {
    let corps = '';
    for await (const morceau of demande) corps += morceau;
    const { id, method } = JSON.parse(corps || '{}'),
      rendus = { 'server/discover': { supportedVersions: ['2026-07-28'] }, 'tools/list': { tools: OUTILS.map(name => ({ name, inputSchema: { type: 'object' } })) } };
    reponse.writeHead(200, { 'Content-Type': 'application/json' }).end(JSON.stringify({ jsonrpc: '2.0', id, result: rendus[method] ?? {} }));
  });
  await new Promise(pret => serveur.listen(0, '127.0.0.1', pret));
  return { adresse: `http://127.0.0.1:${serveur.address().port}/mcp`, fermer: () => serveur.close() };
}

/** Collées comme les sites les donnent : un agenda qui marche, un programme absent, une à relire avec son dossier. */
async function page(a) {
  const { adresse, fermer } = await agenda();
  const colle = {
    agenda: { url: adresse, headers: { Authorization: 'Bearer cle-d-essai' } },
    mails: { command: 'serveur-de-mails-absent', args: ['--boite', 'Boîte de réception'], env: { MAILS_TOKEN: 'cle-d-essai' } },
    notes: { command: './lancer', args: ['--lecture-seule'], cwd: '\\\\serveur\\partage\\notes' },
  };
  await a.clic('#settings-open');
  await a.attendre(`document.getElementById('settings').open`);
  await a.clic('#settings-tab-ai');
  await a.clic('#extensions-ouvrir');
  await a.js(`document.getElementById('extensions-texte').value = ${JSON.stringify(JSON.stringify({ mcpServers: colle }))}`);
  await a.clic('#extensions-ajouter');
  await a.attendre(`document.querySelectorAll('#extensions-liste .settings-card').length === 3`);
  for (const rang of [1, 2]) {
    await a.js(`[...document.querySelectorAll('#extensions-liste .settings-card:nth-child(${rang}) .bouton')].find(bouton => bouton.textContent === 'Autoriser').click()`);
    await a.attendre(`!document.querySelector('#extensions-liste .settings-card:nth-child(${rang})').textContent.includes('autorisez-la') && !document.querySelector('#extensions-liste').textContent.includes('Elle démarre')`, 15_000);
  }
  fermer();
}

const question = (mots, attente) => a =>
  enCours(a, [{ role: 'user', content: mots }, ...passage('Je m’en occupe.')], {
    ms: 6_000,
    etat: 'attente',
    etape: { genre: 'attend', pour: 'utilise', resume: attente.detail, accord: true, ms: 1000 },
    attente: { kind: 'accord', id: 'extension-1', outil: 'use_extension', genre: 'extension', lieu: 'dehors', raison: 'extension', unique: false, fournisseur: 'local', pourquoi: 'Ce qu’une extension fait, Axolithe ne peut pas le défaire.', ...attente },
  }).then(() => a.pause(700));
const MAIL = question('Réponds à Claire que je viens dimanche.', {
    detail: 'mails/send_message',
    titre: 'Autoriser cette action ?',
    ecrit: { texte: 'cc : paul@exemple.test\nsubject : Re: Déjeuner de dimanche\nto : claire@exemple.test\nbody :\n  Bonjour Claire,\n  \n  Avec plaisir, je viens dimanche à 12 h 30. J’apporte le dessert.\n  \n  À dimanche !', reste: 0 },
  }),
  jour = (titre, heure) => `agenda/create_event\n  end : 2027-01-04T${heure + 1}:00\n  start : 2027-01-04T${heure}:00\n  title : ${titre}`,
  PLUSIEURS = question('Note mes trois rendez-vous de lundi.', {
    detail: 'agenda/create_event (+2)',
    titre: 'Autoriser ces 3 actions ?',
    ecrit: { texte: [jour('Dentiste', 10), jour('Banque', 14), jour('Piscine', 18)].join('\n\n'), reste: 0 },
  });

const LECTURE = question('Lis mes mails de la banque.', {
  detail: 'mails/search',
  titre: 'Autoriser cette action ?',
  ecrit: { texte: 'query : banque', reste: 0 },
  pourquoi: 'L’extension dit ne faire que lire. Axolithe ne peut pas le vérifier. Elle pourra continuer à lire ainsi jusqu’à la fin de cette réponse.',
});

export default Object.fromEntries(
  Object.entries({
    'extensions-page': page,
    'extensions-question': MAIL,
    'extensions-plusieurs': PLUSIEURS,
    'extensions-lecture': LECTURE,
    'extensions-tout': async a => {
      await MAIL(a);
      await a.clic('.demande-gestes .bouton:nth-of-type(3)');
    },
  }).map(([nom, scene]) => [nom, Object.assign(a => scene(a), { seule: true })]),
);
