/**
 * Une sous-page des Paramètres qui se rapporte à un autre onglet que le sien : le serveur à une adresse ouvert depuis
 * Cloud, la page de la dictée ouverte depuis Application. L'onglet que son titre nomme reste allumé.
 */
export function pagesDAilleurs(axolithe) {
  const { $, state } = axolithe;
  function allumerLOnglet() {
    const onglet = axolithe.settingsTabs.current(),
      cloud = onglet === 'ai' && axolithe.settingsPages.page(onglet) === 'adresse' && state.addressFrom?.cloud;
    axolithe.settingsTabs.place(cloud ? 'cloud' : axolithe.settingsPages.elsewhere(onglet));
  }
  // « Installer » de la dictée : sa page est dans Axolithe ; « ‹ Application » ramène ici.
  $('dictation-install').onclick = () => {
    axolithe.settingsTabs.select('ai');
    axolithe.settingsPages.open('ai', 'dictee', { focus: true, from: { tab: 'application', name: 'Application' } });
  };
  return { allumerLOnglet };
}
