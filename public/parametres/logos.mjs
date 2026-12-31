/**
 * Devant « Axolithe », en tête des Paramètres, la mascotte ; et le logo du LLM choisi, en tête de « Vos LLM ». Les deux disent où en est ce
 * LLM. Le logo est un seul élément, gardé : la liste se redessine souvent, et son geste ne recommence pas.
 */
import { mascotte } from '../vivant/mascotte.mjs';
import { animer, vif } from '../vivant/vif.mjs';

/** Ce que fait le LLM du chat, `[état, avancée]` : `statut`, celui du serveur ; `repond` : une réponse s'écrit, où que ce soit. */
export function etatDuLLM(statut, repond) {
  const { state, progress, remote } = statut ?? {};
  // (Un modèle en ligne n'a rien à charger : il est toujours prêt.)
  if (!remote && state === 'loading') return ['charge', Number.isInteger(progress) ? progress / 100 : null];
  if (!remote && state !== 'ready') return ['veille'];
  return [repond ? 'travaille' : 'repos'];
}

/** Arrêté, elle dort ; il se charge, elle ouvre l'œil. */
const HUMEURS = { veille: 'endormi', charge: 'curieux' },
  // Prêt, elle sourit un instant ; un clic la surprend. En millisecondes.
  SOURIT = 1900,
  SURPRISE = 1300;
/** `elle` : la mascotte. `suivre(etat)` : ce que fait le LLM ; `toucher()` : un clic sur elle. */
export function humeurs(elle, { setTimeout, clearTimeout } = globalThis) {
  let etat = null,
    retour = 0;
  const sienne = () => HUMEURS[etat] ?? 'calme',
    passer = (humeur, duree) => {
      clearTimeout(retour);
      elle.va({ humeur });
      retour = setTimeout(() => elle.va({ humeur: sienne() }), duree);
    };
  return {
    suivre(neuf) {
      if (neuf === etat) return;
      const [avant, prets] = [etat, ['repos', 'travaille']];
      etat = neuf;
      // (Il répond, il a fini : pour elle, il est prêt.)
      if (prets.includes(avant) && prets.includes(neuf)) return;
      if (avant === 'charge' && prets.includes(neuf)) return passer('content', SOURIT);
      clearTimeout(retour);
      elle.va({ humeur: sienne() }, avant === null);
    },
    toucher: () => passer('surpris', SURPRISE),
  };
}

export function logosDesParametres(axolithe) {
  const { $, state } = axolithe,
    elle = mascotte({ petit: true }),
    humeur = humeurs(elle),
    logoDuLLM = vif('logo', { etat: 'veille', uni: true });
  $('reg-mascotte').append(elle.element);
  $('reg-mascotte').addEventListener('click', humeur.toucher);
  /** Ce qu'ils disent maintenant, d'après le serveur. */
  function direLesLogos() {
    const [etat, part] = etatDuLLM(state.status, state.status?.busy || axolithe.tabsUI?.repond());
    humeur.suivre(etat);
    animer(logoDuLLM, etat, { part });
  }
  return { logoDuLLM, direLesLogos };
}
