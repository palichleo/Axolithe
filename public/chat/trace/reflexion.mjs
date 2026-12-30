/**
 * La réflexion d'Axolithe : une seule ligne, la dernière de sa réponse. Il travaille : son logo vivant (il lit, il écrit, son
 * modèle se charge), ce qu'il fait en ce moment, depuis quand, et ses tokens par seconde. Il a fini, ou ses étapes sont
 * montrées : son temps, le signet de ce qu'il a retenu, s'il a essayé ce qu'il a changé, la frise, ses vitesses. Un clic montre ses étapes sous elle, un
 * autre les cache. C'est le même bouton du début à la fin : le clavier ne le perd pas.
 */
import { noeud, icone } from '../../composants/noeud.mjs';
import { signe as signeDEtat } from '../../composants/signe.mjs';
import { animer, vif } from '../../vivant/vif.mjs';
import { commandeDite } from './commande.mjs';
import { tempsDit } from './etapes.mjs';
import { frise } from './frise.mjs';

/** Une vitesse, en tokens par seconde : « 1 760 », « 58 ». */
export const vitesseDite = valeur => Math.round(valeur).toLocaleString('fr-FR');
const positif = valeur => (Number.isFinite(valeur) && valeur > 0 ? valeur : null);
/**
 * Les vitesses que dit un morceau du moteur (`timings`) : `{lus, ecrits}`, chacune ou null ; null s'il n'en dit pas. Un
 * premier jeton n'a pas de vitesse : son temps part de lui (un million par seconde).
 */
export function vitessesLues(timings) {
  const lues = { lus: positif(timings?.prompt_per_second), ecrits: timings?.predicted_n < 2 ? null : positif(timings?.predicted_per_second) };
  return lues.lus === null && lues.ecrits === null ? null : lues;
}

/** La marque de chaque état (essai.mjs) : son signe, ses mots, ce que dit sa bulle. */
const ESSAIS = {
  essaye: [() => icone('coche', 'petite'), 'essayé', 'Lancé après son dernier changement, sans erreur :'],
  rate: [() => signeDEtat('rate'), 'dernier essai raté', 'Après son dernier changement, ceci a échoué :'],
  change: [() => icone('refaire', 'petite'), 'changé depuis l’essai', 'Il a changé un fichier après son dernier essai, sans le relancer.'],
};
/** Au-delà, la bulle coupe la commande : sa ligne dans la trace la dit en entier. */
const COMMANDE_EN_BULLE = 160;
function commandeEnBulle(commande) {
  const [premiere, ...suite] = commandeDite(commande).split('\n');
  return premiere.length > COMMANDE_EN_BULLE ? `${premiere.slice(0, COMMANDE_EN_BULLE)}…` : premiere + (suite.length ? ' …' : '');
}

const chevron = () => noeud('span', { classe: 'reflexion-chev' }, icone('chev', 'petite'));

/** `ouvrir()` : un clic sur la ligne ; `anime` : ce qui fait vivre le logo. */
export function ligneDeReflexion({ ouvrir, anime = animer }) {
  const signe = noeud('span', { classe: 'reflexion-signe' }),
    verbe = noeud('b'),
    objet = noeud('span', { classe: 'reflexion-objet' }),
    // Le dossier où il écrit.
    ou = noeud('span', { classe: 'reflexion-ou', hidden: true }),
    phrase = noeud('span', { classe: 'reflexion-phrase' }, verbe, objet, ou, chevron()),
    temps = noeud('span'),
    // La réponse a retenu ou changé quelque chose ; sa bulle le dit.
    marque = noeud('span', { classe: 'reflexion-signet', role: 'img', hidden: true }, icone('signet', 'petite')),
    essaye = noeud('span', { classe: 'reflexion-essai', role: 'img', hidden: true }),
    duree = noeud('span', { classe: 'reflexion-duree' }, temps, marque, essaye, chevron()),
    traits = frise(),
    // `chiffres` : la place que son nombre garde ; elle grandit s'il en faut plus, elle ne rend rien.
    vitesse = (dessin, dit, chiffres) => {
      const nombre = noeud('b');
      return { chiffres, nombre, element: noeud('span', { data: { tip: dit }, hidden: true }, icone(dessin), nombre) };
    },
    lus = vitesse('descend', 'Tokens d’entrée par seconde', 5),
    ecrits = vitesse('monte', 'Tokens de sortie par seconde', 2),
    vitesses = noeud('span', { classe: 'reflexion-vitesses', hidden: true }, lus.element, ecrits.element, noeud('em', { texte: 'tok/s' })),
    element = noeud(
      'button',
      { type: 'button', classe: 'reflexion', 'aria-expanded': 'false', 'aria-description': 'Voir ou cacher ce qu’Axolithe a fait', onclick: ouvrir },
      signe,
      phrase,
      duree,
      traits.element,
      vitesses,
    );
  let toile = null,
    // Le chemin entier de ce qu'il fait, quand la ligne ne le dit pas en entier.
    entier = '';

  const ecrire = (ou, mots) => ou.textContent !== mots && (ou.textContent = mots);
  function poser(part, valeur, enCours, enDirect) {
    part.element.hidden = valeur === null;
    part.element.classList.toggle('en-cours', enCours);
    if (valeur === null) return;
    ecrire(part.nombre, valeur);
    part.chiffres = Math.max(part.chiffres, valeur.length);
    // (Finie sous vos yeux, rien ne bouge non plus ; relue, « ↓ 912 » se lit sans trou.)
    if (enDirect) part.nombre.style.minWidth = `${part.chiffres}ch`;
  }
  objet.addEventListener('pointerover', () => {
    const dit = entier || (objet.scrollWidth > objet.clientWidth + 1 ? objet.textContent : '');
    if (dit) objet.dataset.tip = dit;
    else delete objet.dataset.tip;
  });
  marque.addEventListener('animationend', () => marque.classList.remove('naissant'));

  return {
    element,
    frise: traits,
    /**
     * `travaille` : il n'a pas fini ; `ouvrable`, `ouverte` : ses étapes ; `ms` : son temps, ou null ; `fait` : ce qu'il fait en ce
     * moment (`{verbe, objet, entier, aide}` ; `ou` : `{nom, chemin}`, le dossier où il écrit), montré tant qu'il travaille et que ses étapes sont cachées.
     */
    dire({ travaille, ouvrable, ouverte, ms, fait }) {
      const enCours = travaille && !ouverte;
      element.dataset.etat = enCours ? 'cours' : 'fini';
      element.disabled = !ouvrable;
      element.setAttribute('aria-expanded', String(ouverte));
      phrase.hidden = !enCours;
      traits.element.hidden = enCours;
      ecrire(temps, ms === null ? '' : tempsDit(ms));
      if (!enCours) return;
      ecrire(verbe, fait.verbe);
      ecrire(objet, fait.objet);
      entier = fait.entier ?? '';
      ou.hidden = !fait.ou;
      if (fait.ou) {
        ecrire(ou, `dans «\u00a0${fait.ou.nom}\u00a0»`);
        ou.dataset.tip = fait.ou.chemin;
      }
      if (fait.aide) phrase.dataset.tip = fait.aide;
      else delete phrase.dataset.tip;
    },
    /** Ce que fait son logo (vivant/logo.mjs). Une réponse relue n'en a pas : il est déjà parti. */
    logo(etat, options) {
      if (!toile) {
        if (etat === 'parti' || etat === 'perdu') return;
        signe.append((toile = vif('logo', { etat })));
      }
      if (signe.dataset.fait !== etat) signe.dataset.fait = etat;
      anime(toile, etat, options);
    },
    /** `textes` : les souvenirs de la réponse (aucun : pas de signet) ; `arrive` : il vient d'être pris, il descend à sa place. */
    signet(textes, arrive = false) {
      const dit = textes.join(' ');
      if (dit && marque.hidden && arrive) marque.classList.add('naissant');
      if (!dit) marque.classList.remove('naissant');
      else if (marque.dataset.tip !== dit) {
        marque.dataset.tip = dit;
        marque.setAttribute('aria-label', 'Retenu : ' + dit);
      }
      marque.hidden = !dit;
    },
    /** `dit` : `{etat, commande}` (essai.mjs), ou null : rien à dire. */
    essai(dit) {
      essaye.hidden = !dit;
      if (!dit) return;
      const [dessin, mots, aide] = ESSAIS[dit.etat],
        bulle = dit.commande ? `${aide}\n${commandeEnBulle(dit.commande)}` : aide;
      if (essaye.dataset.tip === bulle) return;
      essaye.dataset.etat = dit.etat;
      essaye.dataset.tip = bulle;
      essaye.setAttribute('aria-label', `${mots}. ${bulle}`);
      essaye.replaceChildren(dessin(), noeud('span', { classe: 'reflexion-essai-mots', texte: mots }));
    },
    /**
     * Les vitesses : `lus`, `ecrits` (null : pas connue) ; `sens` : celle qui se fait est allumée (`lit`, `ecrit`), l'autre grise ;
     * '' : les deux le sont (un outil travaille, il attend, il a fini). `enDirect` : il n'a pas fini, leur largeur ne bouge pas.
     */
    vitesses({ lus: entree, ecrits: sortie, sens = '', enDirect = false }) {
      poser(lus, entree === null ? null : vitesseDite(entree), sens === 'lit', enDirect);
      // Pendant sa première lecture, il n'a rien écrit encore : « – ». Ensuite, la dernière connue reste.
      poser(ecrits, sortie !== null ? vitesseDite(sortie) : sens === 'lit' ? '–' : null, sens === 'ecrit', enDirect);
      vitesses.hidden = lus.element.hidden && ecrits.element.hidden;
    },
  };
}
