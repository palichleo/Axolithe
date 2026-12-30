/**
 * Ce que les étapes d'une réponse montrent de son « c'est fait » : a-t-il essayé ce qu'il a changé ? D'après les seules
 * étapes faites, jamais d'après ses mots. Dans le doute, rien.
 */
import { rangementDe } from './rangement.mjs';

/** Un fichier écrit ou modifié : ni raté ni refusé, et pas un simple rangement. */
const change = etape => etape.genre === 'ecrit' && !etape.issue && !rangementDe(etape);
/**
 * Une commande qui ne faisait pas que lire, ou une maquette où des gestes ont été joués. `essai` : true quand la commande a fini
 * ou que la maquette a répondu à chacun ; « fond » quand la commande continuait ; d'une maquette, « rate » quand son script a fait
 * une erreur et « doute » quand rien ne permet de dire.
 */
const essaie = etape => (etape.genre === 'commande' || etape.genre === 'montre') && Boolean(etape.essai);

/**
 * `{ etat, commande }`, ou null. `etat` : `essaye` ou `rate` (le dernier essai après son dernier changement ; `commande` : ce
 * qui a été lancé, ou les gestes joués), `change` (un fichier changé après son essai, rien de relancé ; sans commande).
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
    const { genre, essai, issue, resume, apercu } = apres[rang],
      rate = essai === 'rate' || (essai === true && (issue === 'echec' || issue === 'delai'));
    if (!rate && (essai !== true || issue)) return null;
    return { etat: rate ? 'rate' : 'essaye', commande: genre === 'montre' ? apercu?.gestes : resume };
  }
  // (Une maquette montrée sans geste se voit.)
  if (apres.some(etape => etape.genre === 'montre' && !etape.issue)) return null;
  return etapes.slice(0, dernier).some(etape => essaie(etape) && etape.essai !== 'fond') ? { etat: 'change' } : null;
}
