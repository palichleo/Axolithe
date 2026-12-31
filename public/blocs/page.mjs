/**
 * Les blocs posés dans la page : le « + » de la barre, leurs lignes dans Paramètres › Application, et ce que la page refait quand la
 * création arrive ou s'en va.
 */
import { leBoutonDesBlocs } from './plus.mjs';
import { lignesDesBlocs } from './reglages.mjs';

export function blocsDeLaPage(page) {
  const { $, state, blocs, updateControls, notice } = page;
  let creait = blocs.apporte('creation');
  leBoutonDesBlocs($('blocs-open'), blocs);
  const lignes = lignesDesBlocs($('blocs-lignes'), blocs, { retenu: () => (state.status?.toolJob ? 'Attendez la fin de la création en cours.' : '') });
  // Ouverts, les Paramètres disent ce qui se passe à cet instant.
  globalThis.MutationObserver && new MutationObserver(() => $('settings').open && lignes.dessiner()).observe($('settings'), { attributes: true, attributeFilter: ['open'] });

  /** Le Studio lu et dessiné hors de vue, comme au démarrage : ouvert, il est là. */
  async function arrivee() {
    state.studio?.invalidate?.({ tools: true });
    await page.workflowsUI.refresh({ table: $('settings').open });
    await page.studioUI.prefetch();
    if (state.view !== 'studio') page.studioUI.render();
  }
  /** Ce qui était ouvert de lui se ferme. */
  function depart() {
    if (state.view === 'studio') page.goTo('chat', page.showChat);
    if (blocs.cache($('settings-tab-' + $('settings').dataset.tab))) page.settingsTabs.select('application');
  }
  blocs.suivre(() => {
    const cree = blocs.apporte('creation');
    if (cree === creait) return;
    creait = cree;
    if (cree) void arrivee().catch(erreur => notice(erreur.message));
    else depart();
    page.tabLine();
    state.autorisations?.peindre();
    state.paintGraphicsCards?.();
    if ($('settings').open) void state.cloudUI?.load().catch(erreur => notice(erreur.message));
    updateControls();
  });
}
