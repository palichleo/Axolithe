/** Le haut de la page : quel modèle, ce qu'il pèse et ce qu'il pèsera, une phrase, et les gestes. Ce qui s'y dit vient de resume.mjs. */
import { bouton } from '../composants/bouton.mjs';
import { eteindre, eteint, icone, noeud } from '../composants/noeud.mjs';
import { wholeWhenCut } from '../help-tips.mjs';
import { enGo } from './mots.mjs';
import { replier, resumer } from './resume.mjs';
import { trait } from './trait.mjs';

const COMPARER = 'Votre version, face aux autres';

/**
 * `faire` : ce que chaque geste fait, par son nom (resume.mjs), et `changerDeModele(ancre)`, `vueEntiere()`, `basculerLeClassement()`.
 * `classement` : l'identifiant du panneau que « ? » ouvre.
 */
export function laTete(faire, classement) {
  const nomDit = noeud('b', { classe: 'coupe' }),
    nom = noeud('button', { classe: 'lab-nom', type: 'button', 'aria-haspopup': 'menu', 'aria-expanded': 'false', onclick: () => !eteint(nom) && faire.changerDeModele(nom) }, nomDit, icone('chev', 'petite')),
    avant = noeud('span', { data: { tip: 'Son poids dans la VRAM tel qu’il est, lu dans son fichier.' } }),
    apres = noeud('b', { data: { tip: 'Son poids dans la VRAM une fois réduit. Le contexte s’y ajoute.' } }),
    fleche = trait('svg', { viewBox: '0 0 36 12', 'aria-hidden': 'true' }, trait('path', { d: 'M0 6h34M29 1.5 34.5 6 29 10.5' })),
    passage = noeud('span', { classe: 'lab-passage' }, avant, fleche, apres),
    dit = noeud('p', { classe: 'lab-dit', role: 'status' }),
    entiere = bouton({ mot: 'Vue entière', sorte: 'doux', action: () => faire.vueEntiere() }),
    temps = noeud('span', { classe: 'lab-temps' }),
    gestes = noeud('span', { classe: 'lab-actions' }),
    comparer = bouton({ mot: '?', sorte: 'sombre', bulle: COMPARER, action: () => faire.basculerLeClassement() }),
    element = noeud('header', { classe: 'lab-tete' }, noeud('div', { classe: 'lab-qui' }, noeud('div', { classe: 'lab-ligne' }, nom, passage), dit), noeud('div', { classe: 'lab-gestes' }, entiere, temps, gestes, comparer));
  comparer.setAttribute('aria-label', COMPARER);
  comparer.setAttribute('aria-controls', classement);
  wholeWhenCut(nom, nomDit);

  /** Refait ces enfants seulement quand ce qu'ils disent a changé : un bouton garde le clavier, une bulle reste ouverte. */
  function poser(boite, contenu, dessiner) {
    const cle = JSON.stringify(contenu);
    if (boite.dite === cle) return;
    const tenait = boite.contains(document.activeElement);
    boite.dite = cle;
    boite.replaceChildren(...contenu.map(dessiner));
    // Le bouton pressé n'est plus là : le clavier reste dans le haut de la page.
    if (tenait) nom.focus({ preventScroll: true });
  }
  /** Un morceau de la phrase. Sa bulle s'ouvre en dessous : au-dessus, elle couvrirait le nom et les poids. */
  function morceau({ mot, fort, bulle }, rang) {
    const un = noeud(fort ? 'b' : 'span', { classe: rang ? 'suite' : '', texte: mot, data: { tipSide: 'under', ...(bulle && { tip: bulle }) } });
    if (!bulle) wholeWhenCut(un, dit, mot);
    return un;
  }
  let phrase = [],
    mesuree = '';
  /** La phrase, sur une ligne. Trop longue pour la fenêtre, ce qu'elle dit de plus passe dans sa bulle. */
  function direLaPhrase() {
    const cle = JSON.stringify([phrase, dit.clientWidth]);
    if (cle === mesuree) return;
    mesuree = cle;
    poser(dit, phrase, morceau);
    if (phrase.some(un => un.aussi) && dit.scrollWidth > dit.clientWidth) poser(dit, replier(phrase), morceau);
  }
  new ResizeObserver(direLaPhrase).observe(dit);
  return {
    element,
    montrer(etat) {
      const { modele, phase, place, comparable, panneau } = etat,
        resume = resumer(etat);
      nomDit.textContent = modele.file.name;
      eteindre(nom, phase === 'cours' ? 'La conversion est en cours.' : '');
      avant.textContent = enGo(modele.file.bytes);
      passage.classList.toggle('reduit', resume.reduit);
      // (Rien à réduire : le dernier poids s'efface sans changer.)
      if (resume.reduit) apres.textContent = enGo(place.octets);
      apres.setAttribute('aria-hidden', String(!resume.reduit));
      entiere.hidden = !etat.libre || etat.visite >= 0;
      temps.textContent = resume.avance || resume.temps;
      temps.classList.toggle('fort', Boolean(resume.avance));
      poser(gestes, resume.gestes, un => bouton({ mot: un.mot, sorte: un.sorte, eteint: un.eteint, bulle: un.bulle, action: () => faire[un.geste](un.avec) }));
      eteindre(comparer, comparable ? '' : 'Rien à comparer pour l’instant');
      comparer.setAttribute('aria-expanded', String(panneau === 'versions'));
      // (En dernier : ce qui lui reste de place dépend des boutons.)
      phrase = resume.dit;
      direLaPhrase();
    },
  };
}
