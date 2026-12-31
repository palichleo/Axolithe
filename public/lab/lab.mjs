/**
 * Paramètres › Lab (maquette « lab-espace » du 29/12/2026) : un modèle d'origine, montré comme une ville de nuit que l'on traverse, son
 * étude et sa réduction en direct. Ici, l'assemblage : chaque morceau a son fichier, et ne connaît que `etat`.
 *
 *   etat.mjs, serveur.mjs    ce que la page sait, et d'où elle le tient
 *   modele/                  un modèle, quelle que soit la façon de le réduire
 *   ville.mjs, scene/        ce qu'on voit ; eclairage.mjs, ce que montre chaque tour ; plat.mjs, sans carte graphique
 *   tete, reglages, panneau/, visite, depot, liste, clavier
 *
 * La page ne calcule rien sur le modèle : `POST /api/lab/preview` dit d'un coup chaque taille à chaque contexte.
 */
import { noeud } from '../composants/noeud.mjs';
import { leClavier } from './clavier.mjs';
import { leDepot, recevoir } from './depot.mjs';
import { Etat } from './etat.mjs';
import { ouvrirLaListe } from './liste.mjs';
import { avec, pourcent } from './mots.mjs';
import { laPartie } from './panneau/partie.mjs';
import { lesVersions } from './panneau/versions.mjs';
import { intituler } from './parties.mjs';
import { laPreparation } from './preparation.mjs';
import { lesReglages } from './reglages.mjs';
import { resumer } from './resume.mjs';
import { leServeur } from './serveur.mjs';
import { laTete } from './tete.mjs';
import { Ville } from './ville.mjs';
import { laVisite } from './visite.mjs';

const VERSIONS = 'lab-versions',
  /** Autour de la ville : ce que prennent le haut, le bas, les bords, un panneau ouvert, la phrase de la visite, et la courbe de la leçon. */
  AIR = { bord: 48, haut: 78, bas: 112, panneau: 24, visite: 90, lecon: 62 },
  /** De la liste au nom qu'elle déroule : la phrase d'en dessous passe derrière. */
  SOUS_LE_NOM = 16;

/**
 * `page` : son bloc. `avance` : ce qui se lit à côté de « Lab » dans la colonne. `api(route, demande)`, `choisir()`, `change(genre)` :
 * voir serveur.mjs. `vues` : voir visite.mjs. `bulles` : la bulle de la page (help-tips.mjs).
 */
export function setupLab({ page, avance, api, choisir, change = () => {}, vues, bulles, blocs }) {
  const etat = new Etat(),
    serveur = leServeur(etat, { api, choisir, change }),
    scene = noeud('div', { classe: 'lab-scene' }),
    /** Où se pose la bulle d'une tour : elle n'a pas d'élément à elle. */
    pointe = noeud('i', { classe: 'lab-pointe', 'aria-hidden': 'true' }),
    ville = new Ville(scene, etat, { cadre, nommer: direLaTour }),
    visite = laVisite(etat, ville, vues),
    /** La liste des modèles, sous `ancre`. (Pressé avant qu'elle soit lue, on l'attend : sans elle, seul un autre fichier se choisirait.) */
    choisirUnModele = async (ancre, options) => {
      await serveur.listeLue();
      ouvrirLaListe(ancre, etat, serveur, options);
    },
    regler = neufs => etat.occupe || etat.changer({ ...neufs, echec: '' }),
    fermerLaPartie = () => etat.changer({ choisie: -1, libre: false }),
    fermerLeClassement = () => etat.changer({ classement: false }),
    tete = laTete(
      {
        ...serveur,
        regler,
        utiliser: () => serveur.utiliser().then(() => etat.phase === 'fini' && etat.utilisee && ville.saluer()),
        changerDeModele: ancre => void choisirUnModele(ancre, { ecart: SOUS_LE_NOM }),
        vueEntiere: fermerLaPartie,
        basculerLeClassement: () => (etat.panneau === 'versions' ? fermerLeClassement() : etat.changer({ classement: true, choisie: -1, libre: false })),
      },
      VERSIONS,
    ),
    reglages = lesReglages(etat, { ...serveur, regler }, bulles),
    partie = laPartie(fermerLaPartie),
    versions = lesVersions(VERSIONS, fermerLeClassement),
    depot = leDepot(etat, ancre => void choisirUnModele(ancre, { aligne: 'center' }), laPreparation(blocs, { change: () => etat.changer({}), reprendre: serveur.reprendre })),
    voile = ou => noeud('i', { classe: `lab-voile ${ou}`, 'aria-hidden': 'true' }),
    espace = noeud('div', { classe: 'lab-espace' }, tete.element, scene, voile('haut'), voile('bas'), partie.element, versions.element, visite.element, reglages.element, pointe);
  page.append(depot.element, espace);

  /** Le rectangle où la ville tient, sous ce qui est posé autour. */
  function cadre() {
    const { offsetWidth: large, offsetHeight: haut } = scene,
      panneau = { partie, versions }[etat.panneau],
      droite = panneau ? panneau.element.offsetWidth + AIR.panneau : 0;
    const dessous = AIR.bas + (etat.visite >= 0 ? AIR.visite : etat.apprend ? AIR.lecon : 0);
    return { x: AIR.bord, y: AIR.haut, large: large - 2 * AIR.bord - droite, haut: haut - AIR.haut - dessous };
  }
  function direLaTour(k, x, y) {
    if (k < 0) return bulles.hide();
    const { modele, phase, place } = etat,
      { nom, couche } = modele.parties[k];
    pointe.dataset.tip = `${intituler(nom)}, layer ${couche}${phase === 'analyse' ? '' : ` : ${avec(modele.bits(place, modele.parties[k]), 'bits')}`}`;
    Object.assign(pointe.style, { left: `${x}px`, top: `${y}px` });
    bulles.show(pointe);
  }

  function montrer() {
    const { modele, phase } = etat;
    avance.textContent = etat.apprend ? resumer(etat).avance : etat.reduit || (etat.etudie && !etat.arrive) ? pourcent(etat.part) : '';
    page.dataset.phase = phase;
    espace.inert = !modele;
    depot.montrer();
    if (modele) for (const morceau of [tete, partie, versions]) morceau.montrer(etat);
    if (modele) reglages.montrer();
    ville.montrer();
    visite.montrer();
  }
  etat.suivre(montrer);
  recevoir(page, etat, serveur);
  leClavier(page, etat, ville, visite);
  montrer();

  // Cachée, la page n'a pas de largeur : la ville s'en va, et la carte graphique avec elle.
  new ResizeObserver(() => {
    if (!page.offsetWidth) return ville.fermer();
    if (ville.vue) return;
    ville.ouvrir();
    visite.reprendre();
    montrer();
  }).observe(page);

  return {
    montrer: serveur.montrer,
    prendre: serveur.prendre,
    suivre: serveur.suivre,
    suivreLEtude: serveur.suivreLEtude,
    /** La page se voit : ce qu'elle a manqué se relit. */
    relire: () => page.offsetWidth > 0 && serveur.montrer(),
  };
}
