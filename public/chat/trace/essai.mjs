/**
 * Ce que les étapes d'une réponse montrent de son « c'est fait » : a-t-il essayé ce qu'il a changé ? D'après les seules
 * étapes faites, jamais d'après ses mots. Dans le doute, rien.
 */
import { rangementDe } from './rangement.mjs';

/** Un fichier écrit ou modifié : ni raté ni refusé, et pas un simple rangement. */
const change = etape => etape.genre === 'ecrit' && !etape.issue && !rangementDe(etape);
/** Une commande qui ne faisait pas que lire ; `essai` : true quand elle a fini, « fond » quand elle continuait. */
const essaie = etape => etape.genre === 'commande' && Boolean(etape.essai);

/**
 * `{ etat, commande }`, ou null. `etat` : `essaye` ou `rate` (la dernière commande lancée après son dernier changement),
 * `change` (un fichier changé après son essai, rien de relancé ; sans commande).
 */
export function essaiDe(etapes) {
  const dernier = etapes.findLastIndex(change);
  if (dernier < 0) return null;
  const apres = etapes.slice(dernier + 1),
    rang = apres.findLastIndex(essaie),
    // (Un sous-agent peut avoir écrit ou essayé sans que ces étapes le disent.)
    delegue = apres.slice(rang + 1).some(etape => etape.genre === 'delegue');
  if (delegue) return null;
  if (rang >= 0) {
    const { essai, issue, resume } = apres[rang];
    if (essai !== true || (issue && issue !== 'echec' && issue !== 'delai')) return null;
    return { etat: issue ? 'rate' : 'essaye', commande: resume };
  }
  // (Une maquette montrée se voit.)
  if (apres.some(etape => etape.genre === 'montre' && !etape.issue)) return null;
  return etapes.slice(0, dernier).some(etape => essaie(etape) && etape.essai === true) ? { etat: 'change' } : null;
}
