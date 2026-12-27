/**
 * Le dossier où il travaille (27/12, notes/deuxieme-front/maquettes/dossiers) : la puce et son panneau, les fichiers créés sous la réponse,
 * le dossier introuvable, et où il écrit en ce moment.
 */
import { enCours, finie, passage } from './fil.mjs';

const RECETTES = { name: 'Recettes', path: 'F:\\Documents\\Recettes', exists: true },
  LONG = { name: 'Recettes de famille et menus de fêtes, 2019 à 2026', path: 'F:\\Documents\\Cuisine\\Recettes de famille et menus de fêtes, 2019 à 2026', exists: true },
  TRAVAUX = 'F:\\Axolithe\\Conversations\\travaux',
  AGENT = { agent: true, creation: true, workspace: null, niveaux: {}, retenus: [], avertis: [] },
  DEMANDE = { role: 'user', content: 'Range mes recettes par saison.' },
  SAISONS = ['printemps.md', 'été.md', 'automne.md', 'hiver.md'];
const lui = (a, plus) => a.remplacer('/api/agent?project=', { ...AGENT, ...plus });
/** La réponse finie, ses quatre fichiers dans `dossier`. */
async function rangee(a, dossier, vue) {
  await lui(a, vue);
  const appels = SAISONS.map((_, i) => `appel-${i}`),
    fichiers = SAISONS.map((nom, i) => ({ quoi: 'cree', modifie: true, dossier: false, chemin: `${dossier}\\${nom}`, nom, de: null, appels: [appels[i]], etat: 'fait', raison: null }));
  await a.remplacer('/api/changements/', { reponses: [{ id: 'reponse-1', quand: new Date().toISOString(), appels, fichiers, commande: false, aRemettre: 4, aRetablir: 0 }], oublie: false, enCours: false });
  await finie(
    a,
    [
      DEMANDE,
      ...passage(
        '',
        SAISONS.map((resume, i) => ({
          appel: { id: appels[i], type: 'function', function: { name: 'write', arguments: JSON.stringify({ path: resume, content: '#' }) } },
          resultat: { role: 'tool', tool_call_id: appels[i], content: `Created ${resume} (1 line)` },
          etape: { genre: 'ecrit', ms: 900, resume, appel: appels[i], cree: true, plus: 1, moins: 0 },
        })),
      ),
      { role: 'assistant', content: 'C’est rangé : quatre fichiers, un par saison.', etapes: [], bilan: { ms: 42_000, lus: 915, ecrits: 64 } },
    ],
    'Recettes par saison',
  );
  await a.pause(900);
}
const surLaPuce = async a => {
    await a.survol('#workspace-choice');
    await a.pause(900);
  },
  panneau = async a => {
    await a.clic('#workspace-choice');
    await a.souris(8, 300);
    await a.pause(700);
  },
  introuvable = (a, encore = false) =>
    lui(a, { workspace: { ...RECETTES, exists: false } })
      .then(() => enCours(a, [DEMANDE], { ms: 1000, etat: 'attente', etape: { genre: 'attend', resume: '', ms: 1000 }, attente: { kind: 'dossier', id: 'd1', nom: 'Recettes', chemin: RECETTES.path, encore } }, { titre: 'Recettes par saison' }))
      .then(() => a.pause(900)),
  seule = faire => Object.assign(faire, { seule: true });

export default {
  'd-aucun': seule(async a => {
    await rangee(a, TRAVAUX + '\\recettes-par-saison', { travaux: TRAVAUX, travail: TRAVAUX + '\\recettes-par-saison' });
    await surLaPuce(a);
  }),
  'd-choisi': seule(a => rangee(a, RECETTES.path, { workspace: RECETTES }).then(() => surLaPuce(a))),
  'd-long': seule(a => rangee(a, LONG.path, { workspace: LONG }).then(() => surLaPuce(a))),
  'd-panneau': seule(a => rangee(a, RECETTES.path, { workspace: RECETTES, retenus: [{ genre: 'site', commande: 'docs.rs' }] }).then(() => panneau(a))),
  'd-panneau-aucun': seule(a => rangee(a, TRAVAUX + '\\recettes', { travaux: TRAVAUX, travail: TRAVAUX + '\\recettes' }).then(() => panneau(a))),
  'd-perdu': seule(a => introuvable(a)),
  'd-perdu-encore': seule(a => introuvable(a, true).then(() => surLaPuce(a))),
  'd-ecrit': seule(async a => {
    await lui(a, { workspace: RECETTES });
    await enCours(a, [DEMANDE, { role: 'assistant', content: 'Je crée un fichier par saison.', etapes: [] }], { ms: 21_000, etape: { genre: 'ecrit', resume: 'automne.md', ms: 400 } }, { titre: 'Recettes par saison' });
    await a.pause(900);
  }),
};
