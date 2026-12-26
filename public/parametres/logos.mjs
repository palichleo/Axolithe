/**
 * Les deux logos vivants de Paramètres › Axolithe : celui du titre, et celui du LLM choisi, en tête de « Vos LLM ». Chacun est un
 * seul élément, gardé : la liste se redessine souvent, et son geste ne recommence pas.
 */
import { animer, vif } from '../vivant/vif.mjs';

/** Ce que fait le LLM du chat, `[état, avancée]` : `statut`, celui du serveur ; `repond` : une réponse s'écrit, où que ce soit. */
export function etatDuLLM(statut, repond) {
  const { state, progress, remote } = statut ?? {};
  // (Un modèle en ligne n'a rien à charger : il est toujours prêt.)
  if (!remote && state === 'loading') return ['charge', Number.isInteger(progress) ? progress / 100 : null];
  if (!remote && state !== 'ready') return ['veille'];
  return [repond ? 'travaille' : 'repos'];
}

export function logosDesParametres(axolithe) {
  const { $, state } = axolithe;
  const titre = vif('logo', { souris: $('reg-logo') }),
    logoDuLLM = vif('logo', { etat: 'veille', uni: true });
  $('reg-logo').append(titre);
  /** Ce qu'ils disent maintenant : le titre comme la boule (chat/ailleurs.mjs), le LLM d'après le serveur. */
  function direLesLogos() {
    const [etat, part] = etatDuLLM(state.status, state.status?.busy || axolithe.tabsUI?.repond());
    animer(titre, axolithe.petit.boule.dataset.state === 'working' ? 'travaille' : 'repos');
    animer(logoDuLLM, etat, { part });
  }
  return { logoDuLLM, direLesLogos };
}
