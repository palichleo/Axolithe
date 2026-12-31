/**
 * Un autre programme avait besoin de la carte : le modèle la lui a rendue. La page le dit une fois, là où elle dit ses avis, et
 * le rouvre à la première lettre écrite : il est là quand le message part.
 */

/** `dire(texte)` montre l'avis (vide : l'efface) ; `montre()` : celui qui est affiché ; `ouvrir()` rouvre le modèle. */
export function suivreLaCarteRendue({ dire, montre, ouvrir }) {
  let dit = '',
    demande = false;
  return {
    suivre({ cardGiven } = {}) {
      const phrase = cardGiven || '';
      if (phrase === dit) return;
      if (phrase) dire(phrase);
      else if (montre() === dit) dire('');
      dit = phrase;
      demande = false;
    },
    /** L'utilisateur écrit. Refusé, le message qui partira le rouvre. */
    ecrit() {
      if (!dit || demande) return;
      demande = true;
      void ouvrir().catch(() => {});
    },
  };
}
