/**
 * (lot 351) Ce qu'une suppression de conversation retire aux bobines, dit avant le clic : une phrase, et dessous les
 * vignettes de ces prises, deux rangées au plus, le reste défile dans le bloc. La question des projets, celle de tout
 * l'historique et la Corbeille le montrent de la même façon.
 */
import { icone, noeud } from '../composants/noeud.mjs';
import { KINDS, removalWords } from '../take-delete.mjs';

const ILLISIBLE = 'Impossible de vérifier ce que vos bobines utilisent.';
/** L'icône d'une prise sans vignette, par genre. */
const SIGNES = { image: 'grille', video: 'film', audio: 'son', object: 'objet' };

/** La réponse du serveur pour `demande` (`{ids}` ou `{toutes: true}`) ; rien quand elle ne se lit pas. */
export async function lireLesBobines(api, demande) {
  try {
    const dit = await (await api('history/bobines', demande)).json();
    return Array.isArray(dit?.bobines) ? dit : null;
  } catch {
    return null;
  }
}

/** Le bloc à montrer sous la question, `de` : une seule conversation de la réponse. Rien quand aucune bobine n'en a. */
export function blocDesBobines(dit, de = null) {
  const bobines = (dit?.bobines ?? [])
    .map(bobine => ({ nom: bobine.nom, prises: bobine.prises.filter(prise => !de || prise.de === de) }))
    .filter(bobine => bobine.prises.length);
  const medias = new Map(bobines.flatMap(bobine => bobine.prises.map(prise => [prise.cle, prise.media]))),
    phrase = removalWords(
      [...medias.values()],
      bobines.map(bobine => bobine.nom),
    ),
    illisible = !dit || dit.illisible;
  if (!phrase && !illisible) return null;
  const bloc = noeud('div', { classe: 'bobines-touchees' });
  if (phrase) bloc.append(noeud('p', { classe: 'bobines-phrase', texte: phrase }), vignettes(bobines));
  if (illisible) bloc.append(noeud('p', { classe: 'bobines-phrase', texte: ILLISIBLE }));
  return bloc;
}

function vignette(prise) {
  const signe = SIGNES[prise.media] ?? 'grille',
    mot = KINDS[prise.media]?.[0] ?? 'prise',
    nom = prise.numero ? `Prise ${prise.numero}` : mot[0].toUpperCase() + mot.slice(1),
    case_ = noeud('span', { classe: 'bobines-vignette', role: 'img', 'aria-label': nom, data: { tip: nom } });
  if (!prise.image) case_.append(icone(signe));
  else {
    const image = noeud('img', { alt: '', loading: 'lazy', decoding: 'async', src: prise.image });
    image.onerror = () => case_.replaceChildren(icone(signe));
    case_.append(image);
  }
  return case_;
}

function vignettes(bobines) {
  const plusieurs = bobines.length > 1,
    zone = noeud(
      'div',
      { classe: 'bobines-prises defile', role: 'group', 'aria-label': 'Les prises concernées', data: plusieurs ? { plusieurs: '' } : {} },
      ...bobines.flatMap(bobine => [
        plusieurs && noeud('p', { classe: 'bobines-nom coupe', texte: bobine.nom, data: { tip: bobine.nom } }),
        noeud('div', { classe: 'bobines-grille' }, ...bobine.prises.map(vignette)),
      ]),
    );
  // Le bord se fond du côté où il en reste ; le clavier ne s'y arrête que s'il y a à parcourir.
  const mesurer = () => {
    const reste = zone.scrollHeight - zone.clientHeight;
    zone.toggleAttribute('data-avant', zone.scrollTop > 2);
    zone.toggleAttribute('data-apres', reste - zone.scrollTop > 2);
    if (reste > 2) zone.setAttribute('tabindex', '0');
    else zone.removeAttribute('tabindex');
  };
  zone.addEventListener('scroll', mesurer);
  // Posé dans la page, il a enfin une taille.
  if (typeof ResizeObserver === 'function') new ResizeObserver(mesurer).observe(zone);
  // Les flèches le font défiler : la liste autour ne les prend pas.
  zone.addEventListener('keydown', evenement => {
    if (/^(Arrow|Page|Home|End)/.test(evenement.key)) evenement.stopPropagation();
  });
  return zone;
}
