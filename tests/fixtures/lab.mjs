/** Paramètres › Lab : la page, et un serveur qui répond ce que l'essai lui a mis (tests/lab.mjs, tests/lab-chat.mjs). */
import { setupLab } from '../../public/parametres/lab.mjs';
import { poserPage } from './page.mjs';

export const GO = 2 ** 30,
  REPOS = { state: 'idle', written: 0, total: 0, error: '' },
  /** Une espace insécable se lit comme une autre. */
  lu = element => element.textContent.replaceAll('\u00a0', ' ');

/** `reponse` : celle de `lab/preview`, ou une fonction de la demande. `f.lent` : une promesse que la prévision attend. */
export function monter(t, { reponse, original, choisi = original, fichiers }) {
  poserPage(t);
  const page = document.createElement('div'),
    avance = document.createElement('span'),
    appels = [],
    f = { page, avance, appels, reponse, choisi, refus: {}, travail: REPOS, changes: 0, choix: 0 };
  document.body.append(page, avance);
  f.fichiers = fichiers ?? [reponse.file ?? reponse({}).file];
  f.lab = setupLab({
    page,
    avance,
    async api(route, demande) {
      appels.push([route, demande]);
      if (f.refus[route]) throw Object.assign(new Error(f.refus[route].dit ?? f.refus[route]), { code: f.refus[route].code });
      if (f.lent && route === 'lab/preview') await f.lent;
      const reponse = typeof f.reponse === 'function' ? f.reponse(demande ?? {}) : f.reponse;
      const rend = { lab: { card: 12 * GO, files: f.fichiers }, 'lab/preview': reponse, 'generation/conversion': f.travail, 'lab/convert': { ...REPOS, state: 'running', path: original, total: 20 * GO }, 'lab/original': { freed: 39.1 * GO } }[route];
      return { json: async () => structuredClone(rend ?? {}) };
    },
    choisir: async () => (f.choix++, f.choisi),
    change: genre => (f.changes++, (f.genre = genre)),
  });
  f.un = selecteur => page.querySelector(selecteur);
  f.bouton = mot => page.querySelectorAll('button').find(un => lu(un) === mot);
  f.resultat = () => {
    const bloc = f.un('.lab-phrase');
    return { titre: lu(bloc.querySelector('.lab-titre')), dit: lu(bloc.querySelector('.lab-dit')), gestes: bloc.querySelectorAll('button').map(lu) };
  };
  f.demandes = route => appels.filter(([sienne, demande]) => sienne === route && demande).map(([, demande]) => demande);
  return f;
}
