/**
 * Les autorisations : Axolithe veut lancer une commande, écrire ou lire un fichier, lire une page ou chercher sur le web.
 * Ce qu'il veut faire est montré tel quel ; dessous, pourquoi il le demande. Trois réponses, jamais plus (Léo, 27/12) : Autoriser,
 * Refuser, ou « Ne plus rien demander », qui dit d'abord ce qui change. « Continuer ? » suit le même chemin quand la réponse s'allonge, mais c'est une question : elle prend
 * la place de la saisie (question.mjs). Le dossier choisi introuvable aussi : le message attend, au bout du fil.
 *
 * La demande vient du serveur (`kind: 'accord'`, `'continuer'` ou `'dossier'` dans l'attente du tour), la réponse y repart
 * (`{accord: {id, choix}}`). « Ne plus rien demander » est un réglage (`tout`) : le serveur juge alors la demande de nouveau.
 */
import { blocDeDemande } from './bloc.mjs';
import { compte, visible } from './mots.mjs';
import { blocDeQuestion } from './question.mjs';
import { estUnRangement, phraseDuRangement, rangementDit } from './rangement.mjs';

/** Un accord qui vaut pour tout le projet (`unique`) le dit dans sa bulle ; hors d'un projet, pour ces conversations. */
const RETENU = 'Retenu pour ce projet, dans toutes ses conversations',
  RETENU_SANS_PROJET = 'Retenu pour toutes vos conversations sans projet',
  TOUT = 'Ne plus rien demander';

/** Qui demande : le nom du sous-agent, sinon '' (Axolithe lui-même). */
export const quiDemande = demande => (typeof demande?.qui === 'string' ? demande.qui.trim() : '');

/** Toute la demande en une question, lue à voix haute. */
export function titreDe(demande) {
  if (demande.kind === 'continuer') return 'Continuer ?';
  if (demande.kind === 'dossier') return `Le dossier «\u00a0${visible(demande.nom)}\u00a0» est introuvable`;
  if (estUnRangement(demande)) return 'Autoriser ce rangement ?';
  // Une lecture, ou une commande qui ne fait que lire, dont l'accord ouvre tous les fichiers d'ailleurs.
  if (demande.unique && (demande.genre === 'lecture' || demande.genre === 'commande'))
    return demande.lieu === 'partout'
      ? 'Autoriser la lecture sur tout l’ordinateur ?'
      : 'Autoriser la lecture hors du dossier ?';
  switch (demande.genre) {
    case 'commande':
      return 'Autoriser cette commande ?';
    case 'web':
      return 'Autoriser la lecture de cette page ?';
    case 'recherche':
      return 'Autoriser cette recherche ?';
    // Chercher dans vos conversations, ou en ouvrir une ; suivre un skill ; se servir d'une extension : le serveur dit ses phrases
    // (titre, pourquoi).
    case 'conversations':
    case 'skill':
    case 'extension':
      return String(demande.titre ?? '');
    case 'envoi':
      return 'Autoriser l’envoi de ces fichiers ?';
    case 'lecture':
      return demande.lieu === 'partout' ? 'Autoriser la lecture sur tout l’ordinateur ?' : 'Autoriser la lecture de ce fichier ?';
    default:
      return demande.lieu === 'partout' ? 'Autoriser l’écriture sur tout l’ordinateur ?' : 'Autoriser l’écriture de ce fichier ?';
  }
}

const VERBES = { commande: 'Lancer', web: 'Lire', lecture: 'Lire', recherche: 'Chercher', skill: 'Suivre', extension: 'Utiliser' };
/** Les icônes de la trace (trace/etapes.mjs), pour un sous-agent : sa ligne porte déjà le signe « À vous ». */
const ICONES = { commande: 'lance', web: 'web', lecture: 'lit', recherche: 'web', skill: 'lit', extension: 'lance' };

/** Des fichiers à lire un par un par le modèle en ligne : combien partent, et d'où (la bulle : tout le chemin). */
function envoiDit({ fichiers, detail = '' }) {
  const dossier = String(detail).split(/[\\/]/).filter(Boolean).at(-1) ?? '',
    nomme = dossier && dossier !== '.';
  return {
    verbe: 'Envoyer',
    lignes: [`${compte(fichiers, 'fichier')}${nomme ? ` de « ${visible(dossier)} »` : ''} au modèle en ligne`],
    mono: false,
    ...(nomme && dossier !== detail ? { bulle: visible(detail) } : {}),
  };
}
/** Ce qu'il veut faire, et sur quoi : `{verbe, lignes, mono}`. Rien n'y est résumé ; un rangement se compte, ses lignes suivent. */
export function objetDe(demande) {
  if (estUnRangement(demande)) return rangementDit(demande);
  if (demande.genre === 'envoi') return envoiDit(demande);
  // D'une page, l'adresse entière : le site seul ne dit pas ce qui est lu.
  const objet = String((demande.genre === 'web' && demande.adresse) || demande.detail || '').replace(/\s+$/, '');
  const conversations = demande.genre === 'conversations',
    verbe = conversations ? (demande.ouvre ? 'Lire' : 'Chercher') : (VERBES[demande.genre] ?? 'Écrire');
  return { verbe, lignes: objet.split(/\r\n|\r|\n/).map(visible), mono: !conversations && !['recherche', 'skill', 'extension'].includes(demande.genre) };
}

/**
 * Ce qui sera écrit, d'après le serveur (`write` : le contenu ; `edit` : « - » ôtées, « + » ajoutées ; `move` : un déplacement
 * par ligne) ; rien sinon, ni pour un seul déplacement, déjà dit.
 */
export function ecritDe({ ecrit, outil, rangement }) {
  if (!ecrit || (outil === 'move' && (rangement?.total ?? 1) === 1)) return null;
  const vide = outil === 'edit' ? '(aucune ligne visible ne change)' : '(rien : le fichier sera vide)';
  return { lignes: ecrit.texte ? ecrit.texte.split('\n').map(visible) : [vide], reste: Number(ecrit.reste) || 0, change: outil === 'edit' };
}

/** Demandé où que ce soit, pour ce fichier seulement : il se lancerait tout seul, ou il est à Axolithe. */
const surCeFichier = ({ raison }) => raison === 'se-lance' || raison === 'd-axolithe';

/** Ajouté à la raison d'un accord qui vaut pour tout le projet : ce qu'il ouvre, et où. */
const pourLeProjet = ({ unique, sansProjet }) => {
  const ou = sansProjet ? 'dans toutes vos conversations sans projet' : 'dans tout le projet';
  return unique ? ` L’accord vaut pour tous vos fichiers, ${ou}.` : '';
};

/** Pourquoi il le demande. */
function raisonDite(demande) {
  // (Une commande lancée pour durer : ce qu'elle a de plus, après le reste.)
  if (demande.continue === true) return [raisonDite({ ...demande, continue: false }), 'Continuera après la réponse, jusqu’à ce que vous l’arrêtiez.'].filter(Boolean).join(' ');
  if (demande.surPlace) return 'Axolithe refait la même chose, sans rien trouver de neuf.';
  if (demande.kind === 'continuer') return `Axolithe a déjà répondu ${Number(demande.reponses) || 0} fois dans ce message.`;
  if (demande.genre === 'recherche') return 'Ces mots partent chez Exa.';
  if (['conversations', 'skill', 'extension'].includes(demande.genre)) return String(demande.pourquoi ?? '');
  switch (demande.raison) {
    case 'commande':
      // (Quand le serveur ne voit pas d'effacement, il peut y en avoir un : rien ne dit le contraire.)
      return `${objetDe(demande).lignes.length > 1 ? 'Peuvent' : 'Peut'} ${demande.supprime ? 'effacer' : 'modifier'} des fichiers.`;
    case 'dehors':
      return (
        (demande.choisi ? `C’est hors du dossier «\u00a0${visible(demande.choisi)}\u00a0».` : 'C’est hors du dossier choisi.') +
        pourLeProjet(demande)
      );
    case 'sans-workspace':
      return 'Aucun dossier choisi.' + pourLeProjet(demande);
    case 'adresse':
      return 'L’adresse a été écrite par le modèle.';
    case 'niveau':
      return 'Vous avez choisi « Toujours demander ».';
    case 'se-lance':
      // `.git`, `.vscode`, `.bashrc`… : git, l'éditeur ou le terminal s'en sert de lui-même.
      return 'Ce qui est écrit là peut se lancer tout seul, plus tard.';
    case 'd-axolithe':
      return 'Ce sont les données d’Axolithe.';
    default:
      return '';
  }
}
/** La phrase sous la demande : qui la fait, quand c'est un sous-agent, et pourquoi. */
export function phraseDe(demande) {
  const qui = visible(quiDemande(demande));
  // Coupé avec Axolithe, il n'attend plus : c'est toute la réponse qui reprend, ou s'arrête là. (En fond, il demande lui-même, et dit
  // combien de réponses il a faites.)
  if (qui && demande.kind === 'continuer' && !demande.reponses && !demande.surPlace) return `Le sous-agent « ${qui} » attendait votre accord quand Axolithe s’est fermé.`;
  // (D'un rangement, seulement ce qui compte pour répondre : ce qui se lance tout seul, un accord qui vaut plus que lui.)
  const range = estUnRangement(demande);
  return [qui && `Demandé par « ${qui} ».`, (!range || surCeFichier(demande) || demande.unique) && raisonDite(demande), range && phraseDuRangement(demande)]
    .filter(Boolean)
    .join(' ');
}

const nomDe = demande => [visible(quiDemande(demande)), titreDe(demande)].filter(Boolean).join(' : ');
/** Une autorisation ; `choisir(choix)` : le geste d'un bouton ; `prevenir()` : la confirmation prend sa place. */
function blocDeLAccord(demande, { choisir, prevenir }) {
  return blocDeDemande({
    nom: nomDe(demande),
    ...objetDe(demande),
    ecrit: ecritDe(demande),
    // Ce qui part au-dehors ne se rattrape pas : à qui, et chaque action, sont sous les yeux avant « Autoriser ».
    entier: demande.genre === 'extension',
    phrase: phraseDe(demande),
    marque: quiDemande(demande) ? (ICONES[demande.genre] ?? 'ecrit') : '',
    boutons: [
      {
        mot: 'Autoriser',
        sorte: 'oui',
        action: choisir('allow'),
        bulle: demande.unique ? (demande.sansProjet ? RETENU_SANS_PROJET : RETENU) : '',
      },
      { mot: 'Refuser', sorte: 'creux', action: choisir('deny') },
      ...(prevenir ? [{ mot: TOUT, sorte: 'doux', action: prevenir }] : []),
    ],
  });
}
/** « Ne plus rien demander ? » : pour qui, et ce qui change. `modele` : le nom du service en ligne, '' : vos LLM locaux. */
const blocDuTout = ({ modele, retour, accepter }) =>
  blocDeDemande({
    nom: `${TOUT} ?`,
    titre: `${TOUT} ?`,
    phrase: `${modele ? `${visible(modele)} pourra` : 'Vos LLM locaux pourront'} écrire, effacer et lancer des commandes sans demander, dans toutes vos conversations. Vos extensions aussi pourront envoyer et supprimer sans demander. Vos créations gardent leur propre réglage.`,
    boutons: [
      { mot: 'Retour', sorte: 'creux', action: retour },
      { mot: TOUT, sorte: 'creux', action: accepter },
    ],
  });
/** « Continuer ? » : vos mots y répondent aussi. Ils attendent déjà au serveur, qui les donne au modèle en continuant. */
const blocDeLaSuite = (demande, { choisir }) =>
  blocDeQuestion({
    nom: nomDe(demande),
    phrase: [`${phraseDe(demande)} ${titreDe(demande)}`],
    reponses: [
      { mot: 'Continuer', action: choisir('allow') },
      { mot: 'Arrêter', suite: 'Ce qui est fait le reste', sortie: true, action: choisir('deny') },
    ],
    enMots: choisir('allow'),
    arret: false,
  });

/** Le dossier choisi n'est plus là. Un autre, choisi ici ou par la puce, y répond : le serveur l'apprend tout seul. */
const blocDuDossier = (demande, { choisir, choisirUnDossier }) =>
  blocDeDemande({
    nom: titreDe(demande),
    titre: titreDe(demande),
    phrase: `${demande.encore ? 'Toujours introuvable.' : 'Renommé, supprimé, ou disque débranché.'} Votre message attend.`,
    seule: true,
    boutons: [
      choisirUnDossier && { mot: 'Choisir un dossier', sorte: 'oui', action: choisirUnDossier },
      { mot: 'Réessayer', sorte: 'creux', action: choisir('retry') },
      { mot: 'Répondre sans fichiers', sorte: 'doux', action: choisir('deny') },
    ].filter(Boolean),
  });

/** Le bloc de chaque sorte de demande que le tour attend. */
const BLOCS = { accord: blocDeLAccord, continuer: blocDeLaSuite, dossier: blocDuDossier };
export const estUnAccord = demande => Object.hasOwn(BLOCS, demande?.kind ?? '');

/**
 * `file` : ce qui vous attend (file.mjs) ; `repondre(tourId, id, choix)` envoie la réponse (`allow`,
 * `deny`, `retry`) ; `choisirUnDossier()` : vrai, le projet a maintenant un Workspace, et le serveur juge la demande de nouveau ;
 * `tout` : `{nom(fournisseur), regler(fournisseur)}`, ne plus rien demander pour ce fournisseur, et son nom ('' : vos LLM locaux) ;
 * `quandPerdu()` : le dossier du projet est introuvable, ou ne l’est plus ; `notice` dit une erreur.
 */
export function demandesDAccord({ file, repondre, choisirUnDossier = null, tout = null, quandPerdu = () => {}, notice = () => {} }) {
  /** Chaque tour a au plus une demande : `tourId → la sienne`. */
  const posees = new Map();

  function blocDe(tourId, demande) {
    let parti = false;
    /** `faire()` : faux, rien n'est parti. */
    const geste = faire => async () => {
      if (parti) return;
      parti = true;
      bloc.occuper(true);
      try {
        if ((await faire()) !== false) return;
      } catch (erreur) {
        notice(erreur?.message ?? String(erreur));
      }
      parti = false;
      bloc.occuper(false);
    };
    const choisir = choix => geste(() => repondre(tourId, demande.id, choix));
    /** Le bloc `autre` prend la place de celui à l'écran, et le clavier avec lui. */
    const passer = autre => () => {
      const tenait = bloc.element.contains(document.activeElement);
      file.changer(tourId, (bloc = autre()));
      if (tenait) bloc.element.focus({ preventScroll: true });
    };
    const question = () =>
        BLOCS[demande.kind](
          demande,
          { choisir, choisirUnDossier: choisirUnDossier && geste(choisirUnDossier), prevenir: tout && demande.fournisseur && passer(prevenir) },
        ),
      prevenir = () => blocDuTout({ modele: tout.nom(demande.fournisseur), retour: passer(question), accepter: geste(() => tout.regler(demande.fournisseur)) });
    let bloc = question();
    return bloc;
  }

  return {
    /** Le tour `tourId` attend l'accord `demande` ; redite, elle ne change rien. */
    montrer({ tourId, talkId, demande }) {
      if (!estUnAccord(demande)) return;
      if (posees.get(tourId)?.id === demande.id && file.de(tourId)) return;
      posees.set(tourId, demande);
      file.poser(tourId, { talkId, demande, bloc: blocDe(tourId, demande) });
      if (demande.kind === 'dossier') quandPerdu();
    },
    /** Le tour n'attend plus d'accord : répondu ici ou ailleurs, arrêté, fini. */
    retirer(tourId) {
      const posee = posees.get(tourId);
      if (!posees.delete(tourId)) return;
      file.retirer(tourId);
      if (posee.kind === 'dossier') quandPerdu();
    },
  };
}
