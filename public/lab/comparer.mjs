/** La version choisie, en une phrase, face aux versions ordinaires : ce que la mesure, son rang et les poids disent, rien de plus. */

/** À deux centièmes près, c'est le même poids. */
const PRES = 0.02;

/**
 * `connues` : de la plus fidèle à la moins fidèle. `rang` : combien de celles-ci sont plus fidèles qu'elle. `vaut` : le nom de la plus fidèle,
 * parmi les plus lourdes qu'elle, dont la mesure ne la distingue pas ; '' quand il n'y en a pas. Le poids qui compte est celui que la carte
 * porte : ce qui reste sur le disque ne coûte que de la place.
 */
export function situer({ rang, porte, vaut }, connues) {
  if (vaut) return `Aussi fidèle qu’un ${vaut}, en plus léger.`;
  const devant = connues[rang - 1],
    derriere = connues[rang];
  if (!derriere) return `Moins fidèle qu’un ${devant.name}.`;
  const rapport = derriere.card / porte;
  if (rapport > 1 + PRES) return `Plus légère et plus fidèle qu’un ${derriere.name}.`;
  if (rapport > 1 - PRES) return `Le poids d’un ${derriere.name}, en plus fidèle.`;
  return devant ? `Plus fidèle qu’un ${derriere.name}, moins qu’un ${devant.name}.` : `Plus lourde et plus fidèle qu’un ${derriere.name}.`;
}
