/** Une version sur la page de sa famille : sa scène, ce qu'elle fait, et ce qu'on peut faire d'elle. */
import { bouton, boutonIcone } from '../../composants/bouton.mjs';
import { ouvrirMenu } from '../../composants/menu.mjs';
import { noeud } from '../../composants/noeud.mjs';
import { wholeWhenCut } from '../../help-tips.mjs';
import { engineOnly, engineText, preparation, resteAPreparer, roomText } from '../../missing-file.mjs';
import { progressText, sizeText } from '../../models-page.mjs';
import { lien } from './demandes.mjs';
import { estLa, manqueDe } from './familles.mjs';

/** « 3,2 Go sur 28,5 Go », puis « Préparation… 43 % » quand il s'en fait une ; le moteur d'une première fois dit ce qu'il fait. */
export function avancee(job) {
  if (!job?.total) return 'Il commence…';
  if (job.engine === 'preparing') return job.current || 'Préparation du moteur';
  return preparation(job)?.dit ?? `${job.received > 0 ? sizeText(job.received) : '0'} sur ${sizeText(job.total)}`;
}
/** Ce que sa bulle ajoute : ce qui reste, ou ce que coûte de l'arrêter. */
export const bulleDeLAvancee = (job, vitesse) =>
  preparation(job)
    ? 'Tout est téléchargé. Si vous l’arrêtez, seule la préparation recommencera.'
    : progressText(job, vitesse) || 'Le téléchargement reprend où il en était si vous l’arrêtez.';

/** « Télécharger 28,5 Go » : ce qui manque vraiment ; tout ce qu'elle pèse est dans la bulle. « Préparer » quand tout est arrivé. */
function boutonTelecharger(version, telecharger) {
  const { offer } = version.offre,
    { bytes = 0, here = 0 } = version.poids ?? {},
    // (Des miettes communes ne valent pas d'être dites.)
    dit = engineOnly(offer)
      ? engineText(offer, sizeText)
      : bytes
        ? `${sizeText(bytes)} en tout${here > bytes * 0.01 ? `, dont ${sizeText(here)} déjà là` : ''}`
        : '',
    arrive = resteAPreparer(offer),
    element = bouton({
      mot: arrive ? 'Préparer' : 'Télécharger',
      bulle: arrive ? 'Tout est téléchargé : il reste à le préparer.' : [dit, roomText(offer)].filter(Boolean).join('. '),
      action: () => telecharger(version),
    });
  if (!arrive) element.append(noeud('span', { classe: 'mono', texte: sizeText(manqueDe(version)) }));
  element.classList.add('model-download');
  element.setAttribute(
    'aria-label',
    arrive ? `Préparer ${version.titre}` : `Télécharger ${version.titre} (${sizeText(manqueDe(version))})`,
  );
  return element;
}

function pied(version, gestes) {
  const { etat, raison } = version,
    points = boutonIcone({
      icone: 'points',
      nom: 'Réglages, fichiers, effacer',
      action: () => ouvrirMenu(points, gestes.menu(version), { nom: 'Que faire de cette version' }),
    }),
    dire = (mot, { creux = false } = {}) => {
      const dit = noeud('span', { classe: 'modeles-etat' + (creux ? ' creux' : ''), texte: mot });
      if (raison) (Object.assign(dit.dataset, { tip: raison }), dit.setAttribute('tabindex', '0'));
      return dit;
    };
  points.setAttribute('aria-haspopup', 'menu');
  if (etat === 'telecharge') {
    const job = gestes.job(version),
      chiffres = noeud('span', { classe: 'mono modeles-avancee', texte: avancee(job) });
    chiffres.dataset.tip = bulleDeLAvancee(job, gestes.vitesse());
    return [
      chiffres,
      bouton({
        mot: 'Arrêter',
        sorte: 'doux',
        classe: 'model-stop',
        bulle: 'Il reprendra où il en était.',
        action: () => gestes.arreter(version),
      }),
    ];
  }
  if (gestes.attend(version))
    return [
      noeud('span', { classe: 'mono', texte: 'À la suite' }),
      bouton({ mot: 'Retirer', sorte: 'doux', action: () => gestes.retirer(version) }),
    ];
  if (etat === 'absente') {
    const refusee = gestes.refusee(version);
    return [
      noeud(
        'span',
        { classe: 'modeles-autre' },
        refusee ? lien('Accepter ses conditions', refusee) : (version.autreLicence ?? ''),
      ),
      noeud('span', { classe: 'modeles-boutons' }, boutonTelecharger(version, gestes.telecharger), points),
    ];
  }
  if (etat === 'impossible') return [dire('Demande une carte NVIDIA', { creux: true })];
  if (etat === 'probleme') return [dire('Indisponible', { creux: true }), points];
  return [dire('Sur cet ordinateur', { creux: etat === 'autre' }), points];
}

/** `gestes` : ce que la page sait faire d'elle (page.mjs). */
export function carteDeLaVersion(version, { son, cartes, gestes }) {
  const { carte, corps, part } = cartes.carte('version ' + version.id, {
      gestes: version.gestes,
      son,
      pas: version.pas,
      muette: version.etat === 'impossible',
      balise: 'article',
      classe: 'version',
    }),
    titre = noeud('h3', { classe: 'modeles-nom', texte: version.titre }),
    par = noeud('span', { classe: 'mono modeles-par', texte: version.par });
  wholeWhenCut(titre);
  wholeWhenCut(par);
  corps.replaceChildren(
    noeud('div', { classe: 'modeles-haut' }, titre, par),
    noeud('p', { texte: version.dit }),
    noeud('div', { classe: 'modeles-pied' }, ...pied(version, gestes)),
  );
  carte.dataset.version = version.id;
  carte.dataset.etat = version.etat;
  part(gestes.part(version));
  return carte;
}

/** Les lignes du menu « … ». `garde` : pourquoi elle ne s'efface pas, ou rien. */
export function menuDeLaVersion(version, { garde, reglages, localiser, effacer, utiliser }) {
  const { here = 0, free = 0 } = version.poids ?? {};
  return [
    version.etat === 'autre' && { mot: 'Utiliser celle-ci', action: utiliser, bulle: version.raison },
    version.record && { mot: 'Réglages de départ', action: reglages },
    {
      mot: 'Localiser ses fichiers',
      note: here ? sizeText(here) : '',
      bulle: version.voix?.folder ?? '',
      action: localiser,
    },
    // (Un téléchargement arrêté en route a pu laisser des fichiers à elle seule : ils s'effacent aussi.)
    (estLa(version) || free > 0) && {
      mot: 'Effacer',
      note: garde ? '' : `libère ${sizeText(free)}`,
      eteint: garde,
      action: effacer,
    },
  ].filter(Boolean);
}
