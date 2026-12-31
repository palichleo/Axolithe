/**
 * « Qui fait quoi » : pour chaque chose à faire, le modèle qu'Axolithe prend, et ceux qui sauraient la faire ici. Le choix de l'utilisateur passe avant
 * celui d'Axolithe (`choice.defaults` du serveur, /api/capabilities/default). Rien ici ne dessine.
 */
import { GENRES, genresDuVerbe, motsDuGeste } from './mots.mjs';

/** Pourquoi un modèle ne peut pas être pris pour un usage, ou rien. */
function refusDe(entree, usage) {
  if (entree.where !== 'local' && entree.ready === false) return entree.reason || 'Indisponible.';
  if (!usage.hand && entree.offered === false)
    return 'Pas proposé à Axolithe : allumez-le dans ses réglages de départ.';
  return '';
}

const liste = mots => (mots.length > 1 ? `${mots.slice(0, -1).join(', ')} et ${mots.at(-1)}` : mots[0]);
/** Ce qu'un modèle prend et ne prend pas pour un verbe (`said` du serveur), en une phrase, pour une bulle. */
export const ceQuIlPrend = dit =>
  dit
    ? [
        dit.takes?.length ? `Prend ${liste(dit.takes)}.` : 'Seulement depuis un texte.',
        dit.refuses?.length && `Ne prend pas ${liste(dit.refuses)}.`,
      ]
        .filter(Boolean)
        .join(' ')
    : '';

/** Les modèles d'un usage : `nom`, celui de leur famille ; `la`, sur cet ordinateur, ou en ligne par un compte. */
function modelesDe(capacites, usage, familles) {
  const versions = familles.flatMap(famille => famille.versions),
    versionDe = id =>
      versions.find(version => version.entree?.id === id && version.etat === 'la') ??
      versions.find(version => version.entree?.id === id),
    ids = [usage.default?.id, ...(usage.also ?? [])],
    entrees = (capacites.models ?? []).filter(entree => ids.includes(entree.id));
  return entrees.map(entree => {
    const version = versionDe(entree.id),
      enLigne = entree.where !== 'local';
    return {
      id: entree.id,
      nom: version?.famille ?? entree.name,
      par: version?.par ?? '',
      media: entree.media,
      prix: !enLigne ? '' : entree.priceFrom != null ? entree.priceLabel || '' : 'prix inconnu',
      la: enLigne || version?.etat === 'la',
      refus: refusDe(entree, usage),
      dit: ceQuIlPrend(entree.said?.[usage.verb]),
    };
  });
}
/** Deux de la même famille le font : chacun avec le nom de sa version, seul quand il dit déjà la famille. */
const distinguer = modeles =>
  modeles.map(modele => {
    const deux = modele.par && modeles.some(autre => autre.id !== modele.id && autre.nom === modele.nom);
    return !deux
      ? modele
      : { ...modele, nom: modele.par.startsWith(modele.nom) ? modele.par : `${modele.nom} · ${modele.par}` };
  });

/**
 * Les lignes de chaque genre : `{ genre, lignes: [{ usage, mot, pris, choisi, modeles }] }`. `pris` : le modèle d'aujourd'hui, rien quand aucun
 * n'est là ; `choisi` : celui de l'utilisateur ; `aLaMain` : dans le Studio seulement. Un usage de deux genres a une ligne dans chacun, avec les modèles de ce genre ; son choix, un seul pour
 * les deux, se fait là où est le modèle d'aujourd'hui (`ici`).
 */
export function quiFaitQuoi(capacites, familles, voix = null) {
  const usages = capacites?.usages ?? [],
    lignes = usages.flatMap(usage => {
      const genres = genresDuVerbe(usage.verb),
        tous = modelesDe(capacites, usage, familles);
      return genres.map(genre => {
        const media = GENRES.find(un => un.id === genre).media,
          duGenre = tous.filter(modele => genres.length < 2 || !modele.media || modele.media === media),
          choisi = usage.default?.explicit === true ? usage.default.id : null,
          // Celui qu'il avait choisi n'est plus là : son choix reste, dit dans la liste, et Axolithe en prend un autre d'ici là.
          modeles = distinguer(duGenre.filter(modele => modele.la || modele.id === choisi)).map(modele =>
            modele.la ? modele : { ...modele, refus: 'Pas sur cet ordinateur : Axolithe en prend un autre.' },
          ),
          prets = modeles.filter(modele => modele.la),
          pris = prets.find(modele => modele.id === usage.default?.id) ?? prets.find(modele => !modele.refus) ?? null;
        return {
          genre,
          usage: usage.id,
          mot: motsDuGeste(usage.id, usage.label).ligne,
          aLaMain: usage.hand === true,
          pris,
          choisi,
          ici: genres.length < 2 || modeles.some(modele => modele.id === usage.default?.id),
          modeles,
        };
      });
    });
  if (voix)
    lignes.push({
      genre: 'sound',
      usage: 'voice',
      mot: motsDuGeste('voice').ligne,
      pris: voix.installed ? { id: 'voix', nom: voix.model.family || voix.model.name } : null,
      choisi: null,
      modeles: [],
    });
  return GENRES.map(({ id, nom }) => ({ genre: id, nom, lignes: lignes.filter(ligne => ligne.genre === id) }));
}

/** Combien de choix sont ceux de l'utilisateur. */
export const choixDeLUtilisateur = capacites =>
  (capacites?.usages ?? []).filter(usage => usage.default?.explicit === true && !usage.default.inherited).length;
