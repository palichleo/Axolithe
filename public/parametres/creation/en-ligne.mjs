/**
 * « Modèles en ligne » : le catalogue de chaque compte qui crée. Une pastille par modèle, avec son prix ; un clic l'ajoute à vos modèles (il entre dans « Qui
 * fait quoi » et, proposé, chez Axolithe), un modèle déjà ajouté ouvre sa page. Sans compte, rien n'est demandé à aucun service.
 */
import { icone, noeud } from '../../composants/noeud.mjs';
import { bloc, geste, ligne } from './blocs.mjs';

export const NOMS_DES_COMPTES = Object.freeze({ openrouter: 'OpenRouter', runware: 'Runware' });
export const SANS_COMPTE = 'Les modèles en ligne demandent un compte qui crée : OpenRouter ou Runware.';

export const comptesDe = entree =>
  [...new Set((entree?.routes ?? []).map(route => NOMS_DES_COMPTES[route.account] ?? route.account))].join(' ou ');

function pastille(modele, { ajoute, usages, ajouter, ouvrir }) {
  const fait = (modele.usages ?? [])
      .map(id => usages.find(usage => usage.id === id)?.label)
      .filter(Boolean)
      .join(' · '),
    // (Runware : son prix est lu quand il est ajouté, il n'est pas inconnu.)
    prix = modele.priceFrom != null ? modele.priceLabel : modele.unread ? 'prix lu à l’ajout' : 'prix inconnu',
    dit = [fait, modele.priceLabel, ajoute ? 'Dans vos modèles : ouvrir sa page' : 'Ajouter à vos modèles']
      .filter(Boolean)
      .join(' · ');
  return noeud(
    'button',
    {
      type: 'button',
      classe: 'mx-btn mx-chip',
      'aria-label': `${ajoute ? 'Ouvrir' : 'Ajouter'} ${modele.name} · ${dit}`,
      data: {
        where: 'cloud',
        model: modele.id,
        tip: dit,
        geste: 'en-ligne-' + modele.id,
        ...(ajoute && { default: 'axolithe' }),
      },
      onclick: () => (ajoute ? ouvrir : ajouter)(modele.id),
    },
    icone(ajoute ? 'coche' : 'plus'),
    noeud(
      'span',
      { classe: 'mx-chip-words' },
      noeud('span', { texte: modele.name }),
      noeud('span', { classe: 'mx-chip-price', texte: prix }),
    ),
  );
}

export function dessinerEnLigne({ comptes, catalogues, capacites, ajouter, ouvrir, auxComptes }) {
  if (!comptes.length) {
    const rien = ligne('Aucun compte qui crée', 'Un compte OpenRouter ou Runware apporte ses modèles ici.', [
      geste('Ouvrir Cloud', auxComptes, { dessin: 'nuage' }),
    ]);
    rien.dataset.off = 'true';
    return [bloc('Vos comptes', [rien])];
  }
  const siens = new Set((capacites?.models ?? []).filter(entree => entree.where === 'cloud').map(entree => entree.id));
  return comptes.map(compte => {
    const modeles = catalogues[compte.id],
      dedans = !modeles
        ? ligne('Catalogue illisible', 'Son service ne répond pas : il est relu à la prochaine ouverture.')
        : modeles.length
          ? noeud(
              'div',
              { classe: 'mx-chips mx-cloud-chips' },
              ...modeles.map(modele =>
                pastille(modele, { ajoute: siens.has(modele.id), usages: capacites?.usages ?? [], ajouter, ouvrir }),
              ),
            )
          : ligne('Aucun modèle', 'Ce compte ne propose rien qu’Axolithe sache utiliser.');
    return bloc('Cloud · par votre compte ' + compte.name, [dedans]);
  });
}
