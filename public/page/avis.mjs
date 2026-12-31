import { bouton } from '../composants/bouton.mjs';

/**
 * L'avis de la page : ce qu'il dit, et comment il se retire.
 */
export function avis(axolithe) {
  const { $, state } = axolithe;
  /** `geste` : `{ mot, action }`, un bouton à côté du texte. */
  function notice(message, geste = null) {
    $('notice-text').textContent = message;
    $('notice-geste').replaceChildren(
      ...(geste
        ? [
            bouton({
              mot: geste.mot,
              sorte: 'doux',
              action: () => {
                notice('');
                void geste.action();
              },
            }),
          ]
        : []),
    );
    $('notice').hidden = !message;
    // La vue des prises couvre la page : le mot s'y dit aussi, et reste ici pour qui la ferme.
    if (message) state.direDansLaVue?.(message);
  }
  /** Un avis qui n'est plus vrai, retiré s'il est encore celui qu'on lit. */
  function oublierAvis(message) {
    if ($('notice-text').textContent === message) notice('');
  }
  const avisMontre = () => ($('notice').hidden ? '' : $('notice-text').textContent);
  return { notice, oublierAvis, avisMontre };
}
