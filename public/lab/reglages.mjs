/**
 * Le bas de la page : la taille, le contexte, et ce qui devine les mots suivants ; pendant que la version apprend, où elle s'arrête. Glisser
 * ne demande rien au serveur : tout est déjà dans le modèle. Le devineur, lui, prend sa place aux poids : le mettre ou l'ôter change toutes
 * les tailles, et le serveur les redit.
 */
import { glissiere } from '../composants/glissiere.mjs';
import { interrupteur } from '../composants/interrupteur.mjs';
import { noeud } from '../composants/noeud.mjs';
import { lArret } from './arret.mjs';
import { laCourbe } from './courbe.mjs';
import { avec, contexteDit, enGo } from './mots.mjs';

const DEVINE = 'Il propose les mots suivants, et le modèle les vérifie : il écrit plus vite, et ses réponses ne changent pas. Sa place est gardée sur la carte.',
  SANS = 'Sans lui, toute la place va au modèle, et il écrit moins vite.';

/** Une ligne : son mot, sa glissière sous sa courbe, sa valeur. */
function unReglage({ mot, nom, bouge }) {
  const courbe = laCourbe(),
    tirer = glissiere({ nom, dit: null, grande: true, bouge }),
    rail = noeud('div', { classe: 'lab-rail' }, courbe.element, tirer),
    valeur = noeud('b');
  return {
    element: noeud('div', { classe: 'lab-reglage' }, noeud('span', { texte: mot, 'aria-hidden': 'true' }), rail, valeur),
    rail,
    valeur,
    /** `rang` entre `bornes` ; `dit` : sa valeur en mots ; `butee` : pourquoi elle ne va pas plus loin ; `hauteurs` : la courbe ; `fige` : rien ne se règle. */
    montrer({ rang, bornes: [min, max], dit, butee = '', hauteurs, fige }) {
      Object.assign(tirer.saisie, { min, max, disabled: fige });
      tirer.mettre(rang);
      tirer.saisie.setAttribute('aria-valuetext', butee ? `${dit}. ${butee}` : dit);
      valeur.textContent = dit;
      if (butee) valeur.dataset.tip = butee;
      else delete valeur.dataset.tip;
      courbe.montrer(hauteurs);
    },
  };
}

/** Une ligne courte : le nom du devineur, ce qu'il prend à ce contexte, son interrupteur. */
function leDevineur(deviner) {
  const nom = noeud('span', { 'aria-hidden': 'true' }),
    prend = noeud('b'),
    mis = interrupteur({ nom: 'Deviner les mots suivants', mis: true, change: deviner }),
    element = noeud('div', { classe: 'lab-reglage court' }, nom, prend, mis);
  return {
    element,
    montrer({ devineur, contextes }, contexte, fige) {
      element.hidden = !devineur;
      if (!devineur) return;
      nom.textContent = devineur.nom;
      prend.textContent = enGo(devineur.mis ? contextes.find(un => un.tokens === contexte).devine : 0);
      element.dataset.tip = devineur.mis ? DEVINE : SANS;
      mis.mettre(devineur.mis);
      mis.disabled = fige;
    },
  };
}

/**
 * `regler({ taille })` ou `regler({ contexte })` ; `deviner(oui)` : le devineur a sa place, ou non ; `apprendreJusqua(pas)` : voir arret.mjs.
 * `bulles` : la bulle de la page.
 */
export function lesReglages(etat, { regler, deviner, apprendreJusqua }, bulles) {
  /** Le contexte de ce rang, ou le plus long permis avant lui ; arrêté là, la raison se lit au-dessus de sa valeur. */
  function choisirLeContexte(rang) {
    const { contextes } = etat.modele,
      choisi = contextes.findLast((un, i) => un.permis && i <= rang) ?? contextes.find(un => un.permis);
    regler({ contexte: choisi.tokens });
    if (choisi !== contextes[rang]) bulles.show(contexte.valeur);
  }
  const taille = unReglage({ mot: 'Taille', nom: 'Taille de la carte', bouge: go => regler({ taille: go }) }),
    contexte = unReglage({ mot: 'Contexte', nom: 'Contexte à garder', bouge: choisirLeContexte }),
    /** Les tailles de ses cartes, sous la glissière. */
    reperes = noeud('div', { classe: 'lab-crans' }),
    unRepere = ({ go, mot }) => noeud('button', { classe: 'lab-cran', type: 'button', tabindex: -1, texte: mot, onclick: () => regler({ taille: go }) }),
    devineur = leDevineur(deviner),
    arret = lArret(apprendreJusqua),
    element = noeud('footer', { classe: 'lab-pied' }, taille.element, contexte.element, devineur.element, arret.element);
  taille.rail.append(reperes);
  let cartes = [];
  /** Entre ces deux tailles. */
  function reperer(siennes, premiere, derniere) {
    if (siennes !== cartes) reperes.replaceChildren(...(cartes = siennes).map(unRepere));
    for (const [rang, { go }] of cartes.entries())
      reperes.children[rang].style.left = `calc(var(--lab-poignee) / 2 + (100% - var(--lab-poignee)) * ${((go - premiere) / (derniere - premiere)).toFixed(4)})`;
  }
  return {
    element,
    montrer() {
      const { lecon } = etat;
      element.classList.toggle('vu', etat.apprend);
      arret.element.hidden = !lecon;
      for (const un of [taille, contexte, devineur]) un.element.hidden = Boolean(lecon);
      if (lecon) return arret.montrer(lecon);
      const { modele, occupe } = etat,
        places = modele.tailles(etat.contexte),
        [premiere, derniere] = [places[0].go, places.at(-1).go],
        { contextes } = modele;
      taille.montrer({ rang: etat.taille, bornes: [premiere, derniere], dit: avec(etat.taille, 'Go'), hauteurs: places.map(une => une.hauteur), fige: occupe });
      reperer(modele.cartes, premiere, derniere);
      devineur.montrer(modele, etat.contexte, occupe);
      contexte.element.hidden = !contextes.length;
      if (!contextes.length) return;
      const rang = contextes.findIndex(un => un.tokens === etat.contexte);
      contexte.montrer({
        rang,
        bornes: [0, contextes.length - 1],
        dit: contexteDit(etat.contexte),
        butee: contextes[rang + 1]?.pourquoi,
        hauteurs: contextes.map(un => modele.tailles(un.tokens).find(une => une.go === etat.taille)?.hauteur ?? null),
        fige: occupe,
      });
    },
  };
}
