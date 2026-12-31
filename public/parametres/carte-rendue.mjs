/**
 * Paramètres › Application : « Rendre la carte quand un jeu démarre ». `montrer(valeur)` : ce que le serveur garde ; rien, ce
 * système ne dit pas quand un autre programme a besoin de la carte.
 */
export function reglerLaCarteRendue({ bascule, state, changer }) {
  bascule.onchange = async () => {
    await changer({ yieldCard: bascule.checked });
    bascule.checked = state.yieldCard === true;
  };
  return {
    montrer(valeur) {
      state.yieldCard = valeur;
      bascule.checked = valeur === true;
      bascule.disabled = typeof valeur !== 'boolean';
      bascule.title = bascule.disabled ? 'Ce système ne dit pas quand un jeu a besoin de la carte.' : '';
    },
  };
}
