/**
 * Les rangs d'une feuille de calcul ouverte : son nom, ce qu'il contient, son signe, sur la même grille du haut en bas. Un rang se
 * redessine seulement quand ce qu'il dit a changé ; rien n'est caché ni déplacé quand un nombre est impossible, ses résultats se
 * taisent sur place.
 */
import { bouton } from '../composants/bouton.mjs';
import { dessinerLesFormules } from '../composants/formule.mjs';
import { noeud } from '../composants/noeud.mjs';
import { enumeres, jauge, signeDe } from '../composants/jauge.mjs';
import { avecUnite, raisonDite } from '../chat/feuille/mots.mjs';
import { courbe } from './feuille-courbe.mjs';
import { champNombre } from './feuille-nombres.mjs';
import { tableau } from './feuille-tableau.mjs';

/** Ses enfants, sans ceux qui n'ont rien à dire. */
const remplir = (rang, ...enfants) => rang.replaceChildren(...enfants.filter(Boolean));
const formule = tex => noeud('span', { classe: 'formule', texte: `$\\displaystyle ${tex}$` });
const nomme = ({ libelle, aide, nom = '' }) => noeud('span', { classe: 'rang-nom', texte: libelle || nom, data: aide ? { tip: aide } : {} });
const resultat = ({ texte, unite }) => {
  const colle = /^[°′″]/.test(unite);
  return noeud('span', { classe: 'rang-res' }, texte, unite && noeud('span', { texte: (colle ? '' : '\u00a0') + unite }));
};
/** Ce qu'elle valait dans la version d'avant, quand on demande ce qui a changé. */
const ancienne = (avant, valeur) =>
  avant && valeur && (avant.texte !== valeur.texte || avant.unite !== valeur.unite) ? noeud('s', { classe: 'rang-avant', texte: avecUnite(avant) }) : null;

const DOUTES = doutes => `Dépend ${doutes.length > 1 ? 'de nombres non vérifiés' : 'd’un nombre non vérifié'} : ${enumeres(doutes)}.`;
/** Ce que l'on sait d'un résultat, en une phrase courte : la bulle de son signe. */
export function preuveDite({ signe, doutes = [], unitePosee = false }) {
  if (signe === 'faux') return 'Deux calculs ne donnent pas pareil.';
  if (signe === 'plein') return 'Retrouvé par un autre calcul.';
  if (doutes.length) return DOUTES(doutes);
  return unitePosee ? 'Bien compté. Son unité n’est pas contrôlée.' : 'Bien compté. Sa formule n’a pas de second calcul.';
}
function detailDe({ preuve, detail, valeur }) {
  const { recoupee, contredite, doutes = [] } = preuve,
    phrases = [
      contredite && `Un second calcul donne ${avecUnite(contredite[1])}, au lieu de ${avecUnite(contredite[0])}.`,
      recoupee && `Un second calcul, par un autre chemin, donne aussi ${avecUnite(recoupee)}.`,
      !recoupee && !contredite && !valeur.raison && preuveDite({ ...preuve, doutes: [] }),
      doutes.length && DOUTES(doutes),
    ].filter(Boolean);
  return [detail && formule(detail), noeud('p', { texte: phrases.join(' ') })];
}

const DESSINER = {
  etape(rang, { bloc, avant, ouvert, gestes }) {
    const { preuve, valeur } = bloc,
      impossible = Boolean(valeur.raison),
      attend = impossible && valeur.raison.genre === 'attend',
      signe = noeud(
        'button',
        { type: 'button', classe: 'rang-signe', 'aria-expanded': String(ouvert), 'aria-label': preuveDite(preuve), data: { tip: preuveDite(preuve) }, onclick: gestes.deplier },
        signeDe(impossible ? 'faux' : preuve.signe),
      );
    remplir(rang,
      nomme(bloc),
      noeud(
        'div',
        { classe: 'rang-corps' },
        formule(`${bloc.tex}${!impossible && bloc.nombres ? `=${bloc.nombres}` : ''}${impossible ? '' : '='}`),
        impossible ? noeud('span', { classe: 'rang-raison', texte: raisonDite(valeur.raison) }) : resultat(valeur),
        ancienne(avant?.valeur, valeur),
      ),
      attend ? noeud('span', { classe: 'rang-signe' }) : signe,
      ouvert &&
        noeud(
          'div',
          { classe: 'rang-detail' },
          ...detailDe(bloc).filter(Boolean),
          noeud(
            'div',
            { classe: 'rang-gestes' },
            ...[
              ['Copier le résultat', gestes.copierLeResultat],
              ['Copier la formule', gestes.copierLaFormule],
              ['Demander pourquoi', gestes.pourquoi],
            ].map(([mot, action]) => bouton({ mot, sorte: 'doux', action })),
          ),
        ),
    );
  },
  limite(rang, { bloc, avant }) {
    const { valeur, tient, part } = bloc,
      impossible = Boolean(valeur.raison);
    remplir(rang,
      nomme(bloc),
      noeud(
        'div',
        { classe: 'rang-corps' },
        formule(bloc.tex + (impossible ? '' : '=')),
        impossible ? noeud('span', { classe: 'rang-raison', texte: raisonDite(valeur.raison) }) : resultat(valeur),
        ancienne(avant?.valeur, valeur),
        tient === false && noeud('strong', { classe: 'rang-depasse', texte: part < 1 ? 'Pas atteinte' : 'Dépassée' }),
      ),
      noeud('span', { classe: 'rang-signe', data: tient === null ? {} : { tip: tient ? 'La limite tient.' : 'La limite ne tient pas.' } }, tient !== null && signeDe(tient ? 'plein' : 'faux')),
      part !== null && noeud('div', { classe: 'rang-large' }, jauge({ part, tient })),
    );
  },
  fonction: (rang, { bloc }) => remplir(rang, nomme(bloc), noeud('div', { classe: 'rang-corps' }, formule(bloc.tex)), noeud('span', { classe: 'rang-signe' })),
  courbe(rang, { bloc }) {
    if (bloc.raison) {
      remplir(rang, nomme(bloc), noeud('div', { classe: 'rang-corps' }, noeud('span', { classe: 'rang-raison', texte: raisonDite(bloc.raison) })), noeud('span', { classe: 'rang-signe' }));
      rang.courbe = null;
      return;
    }
    if (!rang.courbe) {
      rang.courbe = courbe();
      remplir(rang, nomme(bloc), noeud('div', { classe: 'rang-corps' }, rang.courbe.element), noeud('span', { classe: 'rang-signe' }));
    }
    rang.courbe.dire(bloc);
  },
  tableau(rang, { bloc, fige, faux, gestesDe }) {
    if (bloc.raison) {
      remplir(rang, nomme(bloc), noeud('div', { classe: 'rang-corps' }, noeud('span', { classe: 'rang-raison', texte: raisonDite(bloc.raison) })), noeud('span', { classe: 'rang-signe' }));
      rang.tableau = null;
      return;
    }
    if (!rang.tableau) {
      rang.tableau = tableau({ gestes: gestesDe });
      remplir(rang, nomme(bloc), noeud('div', { classe: 'rang-corps' }, rang.tableau.element), noeud('span', { classe: 'rang-signe' }));
    }
    rang.tableau.dire({ bloc, fige, faux });
  },
};

/** Les données, toujours en haut : une case par nombre. */
function rangDesDonnees({ gestesDe }) {
  const place = noeud('div', { classe: 'donnees' }),
    element = noeud('section', { classe: 'rang rang-donnees', 'aria-label': 'Données' }, noeud('span', { classe: 'rang-nom', texte: 'Données' }), place, noeud('span', { classe: 'rang-signe' })),
    cases = new Map();
  let forme = '';
  function neuve(bloc) {
    const nom = bloc.libelle || bloc.nom,
      champ = champNombre({ nom, unite: bloc.valeur.unite, gestes: gestesDe({ nom: bloc.nom }) }),
      doute = noeud('span', { classe: 'donnee-doute', data: { tip: 'Non vérifié : Axolithe l’a écrit de mémoire.' } }, signeDe('vide')),
      avant = noeud('s', { classe: 'rang-avant' }),
      raison = noeud('span'),
      remettre = bouton({ mot: 'Remettre', sorte: 'doux', action: () => gestesDe({ nom: bloc.nom }).remettre(champ) }),
      faux = noeud('div', { classe: 'donnee-faux', role: 'alert', hidden: true }, raison, remettre);
    return {
      element: noeud(
        'div',
        { classe: 'donnee', data: { nom: bloc.nom } },
        noeud(
          'div',
          { classe: 'donnee-nom' },
          noeud('span', { classe: 'coupe', texte: nom, data: bloc.aide ? { tip: bloc.aide } : {} }),
          bloc.symbole && bloc.libelle && noeud('span', { classe: 'formule', texte: `$${bloc.symbole}$` }),
          doute,
          avant,
        ),
        champ.element,
        faux,
      ),
      dire({ bloc: { valeur, douteuse }, avant: ancien, fige, faux: ici }) {
        doute.hidden = !douteuse;
        const change = ancienne(ancien?.valeur, valeur);
        avant.hidden = !change;
        avant.textContent = change?.textContent ?? '';
        champ.dire({ texte: ici ? ici.texte : valeur.texte, fige, faux: Boolean(ici), bulle: fige ? 'Revenez à cette version pour changer un nombre.' : 'Tapez, ou tirez à gauche et à droite.' });
        faux.hidden = !ici;
        raison.textContent = ici?.raison ?? '';
        remettre.lastElementChild.textContent = `Remettre ${valeur.texte}`;
      },
    };
  }
  return {
    element,
    dire(blocs, { avantDe, fige, faux }) {
      const liste = blocs.map(({ nom, libelle, valeur, aide }) => [nom, libelle, valeur.unite, aide]);
      if (JSON.stringify(liste) !== forme) {
        forme = JSON.stringify(liste);
        cases.clear();
        for (const bloc of blocs) cases.set(bloc.nom, neuve(bloc));
        place.replaceChildren(...[...cases.values()].map(une => une.element));
        dessinerLesFormules(place);
      }
      for (const bloc of blocs) cases.get(bloc.nom).dire({ bloc, avant: avantDe(bloc.cle), fige, faux: faux?.nom === bloc.nom ? faux : null });
      element.hidden = !blocs.length;
    },
  };
}

/**
 * `gestesDe(place)` : ceux d'un nombre, et `remettre(champ)` ; `gestesDuRang(bloc)` : `deplier`, `copierLeResultat`, `copierLaFormule`,
 * `pourquoi`. Rend `{ element, dire(vue, options) }`.
 */
export function rangs({ gestesDe, gestesDuRang }) {
  const donnees = rangDesDonnees({ gestesDe }),
    element = noeud('div', { classe: 'feuille-corps', tabindex: '0' }, donnees.element),
    /** cle → `{ element, dit, valeur }`. */
    connus = new Map();
  return {
    element,
    /** `avant` : la vue de la version d'avant, à comparer ; `ouverts` : les rangs dépliés ; `eclairer` : ce qui bouge s'éclaire. */
    dire(vue, { avant = null, ouverts, fige, faux, eclairer }) {
      const avantDe = cle => avant?.blocs.find(bloc => bloc.cle === cle) ?? null,
        blocs = vue.blocs.filter(({ genre }) => genre !== 'donnee');
      donnees.dire(vue.blocs.filter(({ genre }) => genre === 'donnee'), { avantDe, fige, faux });
      for (const [cle, { element: ancien }] of connus)
        if (!blocs.some(bloc => bloc.cle === cle)) {
          ancien.remove();
          connus.delete(cle);
        }
      let precedent = donnees.element;
      for (const bloc of blocs) {
        let rang = connus.get(bloc.cle);
        if (!rang || rang.genre !== bloc.genre) {
          rang?.element.remove();
          rang = { genre: bloc.genre, element: noeud('section', { classe: `rang rang-${bloc.genre}`, data: { cle: bloc.cle }, 'aria-label': bloc.libelle || null }), dit: '', valeur: '' };
          connus.set(bloc.cle, rang);
        }
        if (precedent.nextElementSibling !== rang.element) precedent.after(rang.element);
        precedent = rang.element;
        const ouvert = ouverts.has(bloc.cle),
          dit = JSON.stringify([bloc, avantDe(bloc.cle)?.valeur, ouvert, fige, faux?.table === undefined ? null : faux]);
        if (dit === rang.dit) continue;
        const valeur = JSON.stringify(bloc.valeur ?? bloc.points?.[bloc.repere] ?? bloc.lignes?.at(-1));
        rang.dit = dit;
        DESSINER[bloc.genre](rang.element, { bloc, avant: avantDe(bloc.cle), ouvert, fige, faux, gestesDe, gestes: gestesDuRang(bloc) });
        dessinerLesFormules(rang.element);
        if (eclairer && rang.valeur && rang.valeur !== valeur) {
          rang.element.classList.remove('bouge');
          void rang.element.offsetWidth;
          rang.element.classList.add('bouge');
        }
        rang.valeur = valeur;
      }
    },
  };
}
