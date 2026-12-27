/**
 * Une feuille de calcul dans la vue des prises (media-window.mjs) : à la place de la scène, toute la largeur ; au-dessus, le fil de ses
 * versions ; en bas, la même bande. Un nombre changé refait tout sans le modèle : le serveur compte, la page montre. Vos
 * changements d'affilée font une seule version, à vous.
 */
import { noeud } from '../composants/noeud.mjs';
import { doutesDits, signeDe } from '../composants/jauge.mjs';
import { avecUnite, nomDit, raisonDite } from '../chat/feuille/mots.mjs';
import { bandeDeLaFeuille } from './feuille-gestes.mjs';
import { rangs } from './feuille-rangs.mjs';

/** Autour d'elle, à côté du petit chat ; et ce qu'il lui faut au moins. */
const BORD = 16,
  ETROITE = 320;

export const nomDeLaFeuille = ({ feuille }) => `Feuille ${nomDit(feuille.titre, feuille.version)}`;

/** Toute la feuille, en texte. */
export function feuilleEnTexte({ titre, blocs, reponse, pasRegarde }) {
  const ligne = ({ libelle, nom = '', cle }, valeur) => `${libelle || nom || cle} : ${valeur.raison ? raisonDite(valeur.raison) : avecUnite(valeur)}`,
    lignes = blocs.flatMap(bloc => {
      if (['donnee', 'etape', 'limite'].includes(bloc.genre)) return [ligne(bloc, bloc.valeur)];
      if (bloc.genre !== 'tableau' || bloc.raison) return [];
      const tete = ['', ...bloc.colonnes.map(({ libelle, unite }) => libelle + (unite ? ` (${unite})` : ''))];
      return ['', bloc.libelle, tete.join('\t'), ...bloc.lignes.map(une => une.join('\t')), ''];
    });
  return [titre, '', ...lignes, '', reponse, pasRegarde && `Pas regardé : ${pasRegarde}`].filter(une => une !== null && une !== undefined && une !== false).join('\n').trim();
}

/**
 * `versions` (chat/feuille/versions.mjs) ; `hote` : la boîte de la vue ; `titre(texte)` : le nom de la fenêtre ; `demander(texte)` : une
 * question posée dans la saisie du Chat ; `copier(texte)`, `imprimer()`.
 */
export function feuillesDansLaVue({ $, hote, versions, notice, titre, demander, copier = texte => navigator.clipboard.writeText(texte), imprimer = () => globalThis.print() }) {
  const tete = noeud('header', { classe: 'feuille-tete' }),
    corps = rangs({ gestesDe, gestesDuRang }),
    pied = noeud('footer', { classe: 'feuille-pied', role: 'status' }),
    element = noeud('section', { classe: 'feuille neuf', 'aria-label': 'Feuille de calcul', hidden: true }, tete, corps.element, pied),
    bande = bandeDeLaFeuille({
      milieu: $('media-bar-middle'),
      bout: $('media-bar-start'),
      notice,
      gestes: { comparer, revenir, copier: () => void copie(feuilleEnTexte(ici.version.vue)), imprimer },
    });
  hote.append(element);
  /** `{ conversation, version, faux, ouverts, avant }` ; `faux` : le nombre impossible qu'on vient de taper ; `avant` : à comparer. */
  let ici = null,
    /** Le geste qui attend que le précédent soit revenu : le dernier gagne. */
    attendu = null,
    enRoute = false;

  async function copie(texte) {
    try {
      await copier(texte);
      notice('Copié.');
    } catch {
      notice('La copie n’a pas pu se faire.');
    }
  }
  const siennes = () => versions.toutes(ici.conversation).filter(({ titre: autre }) => autre === ici.version.titre);
  const laPrecedente = () => siennes().filter(({ numero }) => numero < ici.version.numero).at(-1) ?? null;

  // ------------------------------------------------------------------ changer un nombre
  const meme = (a, b) => ['nom', 'table', 'colonne', 'ligne'].every(cle => a[cle] === b[cle]);
  function changer(geste) {
    if (geste.crans && attendu?.crans && meme(geste, attendu)) attendu.crans += geste.crans;
    else attendu = geste;
    if (!enRoute) void partir();
  }
  async function partir() {
    const sienne = ici;
    enRoute = true;
    try {
      while (attendu && ici === sienne) {
        const geste = attendu;
        attendu = null;
        const { version, raison } = await versions.changer(sienne.conversation, sienne.version.numero, geste, version => Object.assign(sienne, { version, faux: null }));
        if (ici !== sienne) return;
        if (!version && geste.texte !== undefined) ici.faux = { ...geste, raison: raisonDite(raison) };
        dire({ eclairer: true });
      }
    } catch (erreur) {
      notice(erreur.message);
    } finally {
      enRoute = false;
      attendu = null;
    }
  }
  function gestesDe(place) {
    return {
      taper: texte => changer({ ...place, texte }),
      pousser: crans => changer({ ...place, crans }),
      /** Le clavier s'en va : ce qui est montré redevient ce qui est gardé. */
      quitter: () => setTimeout(() => ici && !ici.faux && dire()),
      remettre(champ) {
        const { texte } = ici.version.vue.blocs.find(({ nom }) => nom === place.nom).valeur;
        ici.faux = null;
        dire();
        champ.remettre(texte);
      },
    };
  }
  function gestesDuRang(bloc) {
    const nom = bloc.libelle || bloc.cle;
    return {
      deplier() {
        if (!ici.ouverts.delete(bloc.cle)) ici.ouverts.add(bloc.cle);
        dire();
        element.querySelector(`[data-cle="${CSS.escape(bloc.cle)}"] .rang-signe`)?.focus({ preventScroll: true });
      },
      copierLeResultat: () => void copie(avecUnite(bloc.valeur)),
      copierLaFormule: () => void copie(bloc.tex),
      pourquoi: () => demander(`Dans la feuille « ${ici.version.titre} », pourquoi « ${nom} » vaut ${avecUnite(bloc.valeur)} ?`),
    };
  }

  // ------------------------------------------------------------------ la bande
  async function comparer() {
    const sienne = ici,
      avant = laPrecedente();
    if (ici.avant || !avant) ici.avant = null;
    else {
      try {
        const lue = await versions.entiere(ici.conversation, avant.numero);
        if (ici !== sienne) return;
        ici.avant = lue;
      } catch (erreur) {
        return notice(erreur.message);
      }
    }
    dire();
  }
  async function revenir() {
    const sienne = ici,
      { version } = ici.version;
    try {
      const reprise = await versions.revenir(sienne.conversation, sienne.version.numero, reprise => Object.assign(sienne, { version: reprise, faux: null }));
      if (ici !== sienne) return;
      poser(reprise);
      notice(`La version ${version} est reprise${reprise.version === version ? '' : ` en version ${reprise.version}`}.`);
    } catch (erreur) {
      notice(erreur.message);
    }
  }

  // ------------------------------------------------------------------ à côté du petit chat
  /** La feuille prend le plus large côté du petit chat ; trop étroit des deux, elle garde sa place dessous. */
  function placer() {
    const chat = $('chat-panel'),
      ouvert = document.body.dataset.chat === 'open' && chat,
      [debut, fin] = ouvert ? [chat.offsetLeft, chat.offsetLeft + chat.offsetWidth] : [0, 0],
      large = hote.clientWidth,
      a_gauche = debut >= large - fin,
      cote = ouvert && Math.max(debut, large - fin) - 2 * BORD >= ETROITE;
    element.classList.toggle('a-cote', cote);
    element.style.setProperty('--libre-gauche', `${a_gauche ? BORD : fin + BORD}px`);
    element.style.setProperty('--libre-droite', `${a_gauche ? large - debut + BORD : BORD}px`);
  }
  if (globalThis.MutationObserver) {
    const suivre = new MutationObserver(() => element.hidden || placer());
    suivre.observe(document.body, { attributes: true, attributeFilter: ['data-chat'] });
    if ($('chat-panel')) suivre.observe($('chat-panel'), { attributes: true, attributeFilter: ['style'] });
    new ResizeObserver(() => element.hidden || placer()).observe(hote);
  }

  // ------------------------------------------------------------------ montrer
  function poser(version) {
    ici.version = version;
    ici.faux = null;
    if (ici.avant && ici.avant.numero !== laPrecedente()?.numero) ici.avant = null;
    dire();
  }
  function dire({ eclairer = false } = {}) {
    const { version, faux, avant, ouverts } = ici,
      { vue } = version,
      rate = !faux && vue.blocs.some(bloc => bloc.preuve?.signe === 'faux'),
      empeche = faux ? { libelle: vue.blocs.find(({ nom }) => nom && nom === faux.nom)?.libelle || faux.nom || 'un nombre' } : vue.empeche;
    titre(`${version.titre} · v${version.version}`, nomDeLaFeuille({ feuille: version }));
    tete.replaceChildren(
      noeud('h2', { classe: 'coupe', texte: version.titre }),
      noeud('span', { classe: 'feuille-version', texte: `v${version.version}`, data: { tip: version.auteur === 'vous' ? 'Votre changement' : 'Faite par Axolithe' } }),
      rate ? noeud('span', { classe: 'feuille-doute' }, signeDe('faux'), noeud('span', { texte: 'Faux' })) : (doutesDits(vue.doutes) ?? ''),
    );
    element.classList.toggle('en-panne', Boolean(faux));
    corps.dire(vue, { avant: avant?.vue ?? null, ouverts, fige: !version.derniere, faux, eclairer });
    const dit = empeche ? `Pas de réponse : voyez « ${empeche.libelle} ».` : vue.reponse;
    pied.replaceChildren(
      noeud('span', { classe: 'rang-nom', texte: 'Réponse' }),
      noeud('div', { classe: 'pied-dit' }, noeud('p', { texte: dit ?? '' }), vue.pasRegarde && !empeche && noeud('p', { classe: 'pas-regarde', texte: `Pas regardé : ${vue.pasRegarde}` })),
      noeud('span', { classe: 'rang-signe' }, (empeche || vue.tient === false) && signeDe('faux')),
    );
    pied.hidden = !dit;
    bande.dire({ premiere: !laPrecedente(), derniere: version.derniere, comparee: Boolean(avant) });
  }

  return {
    async montrer({ conversationId, feuille }) {
      const suite = ici?.conversation === conversationId && ici.version.titre === feuille.titre ? ici : null;
      ici = { conversation: conversationId, version: { ...feuille, vue: { blocs: [], doutes: [] } }, faux: null, ouverts: suite?.ouverts ?? new Set(), avant: null };
      const sienne = ici;
      attendu = null;
      bande.dessiner();
      if (!suite) {
        element.hidden = true;
        corps.element.scrollTop = 0;
      }
      try {
        const version = await versions.entiere(conversationId, feuille.numero);
        if (ici !== sienne) return;
        element.hidden = false;
        placer();
        poser(version);
        if (suite?.avant) void comparer();
      } catch (erreur) {
        if (ici === sienne) notice(erreur.message);
      }
    },
    /** Ses versions ont changé : le numéro de celle à montrer. Celui qui regarde la dernière suit ; sinon il reste où il est. */
    suivre(liste) {
      const elle = liste.find(({ numero }) => numero === ici.version.numero),
        [derniere] = liste;
      if (!derniere) return ici.version.numero;
      return !elle || (ici.version.derniere && derniere.numero > elle.numero) ? derniere.numero : elle.numero;
    },
    /** La même version, relue dans la liste. */
    redire(feuille) {
      if (!ici.version.vue.blocs.length) return;
      ici.version = { ...ici.version, derniere: feuille.derniere, version: feuille.version };
      dire();
    },
    numero: () => ici?.version.numero ?? null,
    fermer() {
      element.hidden = true;
      attendu = null;
    },
    oublier: () => (ici = null),
  };
}
