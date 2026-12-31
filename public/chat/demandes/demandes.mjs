/**
 * Tout ce qui vous attend dans le Chat. Axolithe veut agir : une autorisation, une création, un message resté sans réponse, la
 * carte graphique restée prise, au bout du fil ; hors de vue, son rappel (rappel.mjs). Il vous pose une question, sur vos prises ou
 * vos fichiers, ou s'il doit continuer : à la place de la saisie (saisie.mjs). Une seule file (file.mjs).
 */
import { reponsesDe } from '../../transcript.mjs';
import { demandesDAccord } from './accords.mjs';
import { blocDeDemande } from './bloc.mjs';
import { blocDuBlocage } from './blocage.mjs';
import { fileDesDemandes } from './file.mjs';
import { blocDesRemarques, blocDuChoix } from './prises.mjs';
import { demandeDUnBloc } from '../../blocs/demande.mjs';
import { blocDesQuestions, bulleDeReponses } from './questions.mjs';
import { rappelDeDemande } from './rappel.mjs';
import { saisieDesQuestions } from './saisie.mjs';

/**
 * Votre réponse à une question sur vos prises, telle que le modèle la lit. Un refus a ses propres mots : « cancelled »
 * est une création arrêtée.
 */
function reponseLue(request, reponse) {
  if (request.kind === 'remarks')
    return reponse.validated
      ? { status: 'validated', items: reponse.items, message: 'L’utilisateur a validé : agis selon ces lignes.' }
      : {
          status: 'not_validated',
          message: 'L’utilisateur a annulé : ne fais rien de ces remarques, demande-lui ce qu’il veut.',
        };
  return Number.isInteger(reponse.take)
    ? { status: 'chosen', take: reponse.take, message: `L’utilisateur a choisi la prise ${reponse.take}.` }
    : { status: 'not_chosen', message: 'L’utilisateur n’a pas choisi.' };
}

/**
 * `racine` : au bout du fil ; `zone` : ce qui défile ; `ou` : où poser le rappel ; `saisie` : celle qui s'ouvre pour une
 * question, `{cadre, texte, chat, libre}` (saisie.mjs) ; `montree(talkId, demande)` : la conversation est à l'écran ;
 * `repondre(tourId, id, choix)` : la réponse à une autorisation ; `repondreAuxQuestions(tourId, id, reponses)` : à celles du
 * modèle ; `choisirUnDossier()` : pour ce projet, au lieu d'autoriser
 * (accords.mjs) ; `tout` : « Ne plus rien demander » (accords.mjs) ; `quandPerdu()` : il est introuvable, ou ne l'est plus ; `prisesDe(talkId)` : `Map(numéro → {thumb, media, mots})` ; `quandChange(bloc, tenait)` : ce qui attend à
 * l'écran a changé (`bloc` : ce qui s'y montre, ou null ; `tenait` : le clavier était dans celui d'avant) ; `quandBloque(talkId, oui)`.
 */
export function demandesDuChat({
  racine,
  zone,
  ou,
  saisie,
  montree = () => true,
  repondre,
  repondreAuxQuestions,
  blocs = null,
  choisirUnDossier = null,
  tout = null,
  quandPerdu = () => {},
  prisesDe = async () => new Map(),
  notice = () => {},
  quandChange = () => {},
  quandBloque = () => {},
}) {
  const rappel = rappelDeDemande({ racine, zone, ou }),
    file = fileDesDemandes({
      racine,
      saisie: saisieDesQuestions(saisie),
      montree: (talkId, demande) => montree(talkId, demande),
      quandChange: (premiere, tenait) => {
        rappel.suivre();
        quandChange(premiere?.bloc ?? null, tenait);
      },
    }),
    accords = demandesDAccord({ file, repondre, choisirUnDossier, tout, quandPerdu, notice }),
    cleBloquee = talkId => `bloquee-${talkId}`,
    cleDesQuestions = tourId => `questions-${tourId}`,
    cleDuBloc = tourId => `bloc-${tourId}`,
    /** Les cartes des blocs à ajouter, par tour : de quoi cesser de les suivre. */
    proposees = new Map();

  /** Un bloc à ajouter pour ce que vous demandez (blocs/demande.mjs) ; redite, la carte ne change pas. */
  function proposer({ tourId, talkId, demande }) {
    const cle = cleDuBloc(tourId);
    if (file.de(cle)?.demande.id === demande.id || !blocs?.de(demande.bloc)) return;
    const { bloc, finir } = demandeDUnBloc(demande.bloc, blocs, {
      change: neuf => file.changer(cle, neuf),
      plusTard: () => void Promise.resolve(repondreAuxQuestions(tourId, demande.id, 'plus-tard')).catch(erreur => notice(erreur?.message ?? String(erreur))),
    });
    proposees.set(tourId, finir);
    file.poser(cle, { talkId, demande, bloc });
  }
  function retirerLaProposition(tourId) {
    proposees.get(tourId)?.();
    if (proposees.delete(tourId)) file.retirer(cleDuBloc(tourId));
  }

  /** Les questions du modèle ; redites, seul change `placer(bulle)` : où vont vos réponses dans la réponse en cours, redessinée peut-être. */
  function interroger({ tourId, talkId, demande, placer }) {
    const cle = cleDesQuestions(tourId),
      deja = file.de(cle);
    if (deja?.demande.id === demande.id) return void (deja.bloc.placer = placer);
    const bloc = blocDesQuestions(demande, {
      texte: saisie.texte,
      quandChange: () => file.enCours()?.bloc === bloc && quandChange(bloc, false),
      async partir(rendues, lues) {
        // (Celles d'un sous-agent sont dans sa conversation.)
        const bulle = bloc.placer && !demande.qui ? bulleDeReponses(lues) : null;
        if (bulle) bloc.placer(bulle);
        try {
          await repondreAuxQuestions(tourId, demande.id, rendues);
        } catch (erreur) {
          bulle?.remove();
          if (file.de(cle)?.bloc !== bloc) return;
          notice(erreur?.message ?? String(erreur));
          return false;
        }
      },
    });
    bloc.placer = placer;
    file.poser(cle, { talkId, demande, bloc });
  }

  return {
    /** Le tour `tourId` attend l'accord `demande`, ou vos réponses ; sans elle, il n'attend plus rien. */
    accord({ tourId, talkId, demande, placer = null }) {
      if (demande?.kind !== 'questions' && file.de(cleDesQuestions(tourId))) file.retirer(cleDesQuestions(tourId));
      if (demande?.kind !== 'bloc') retirerLaProposition(tourId);
      if (demande?.kind === 'bloc') {
        accords.retirer(tourId);
        proposer({ tourId, talkId, demande });
      } else if (demande?.kind === 'questions') {
        accords.retirer(tourId);
        interroger({ tourId, talkId, demande, placer });
      } else if (demande) accords.montrer({ tourId, talkId, demande });
      else accords.retirer(tourId);
    },

    /**
     * Une question sur vos prises (`request`, de tours.mjs) : ce que le modèle lira de votre réponse, ou null si elle est
     * retirée avant (`signal` : le tour ne l'attend plus). `placer(bulle)` : votre réponse dans celle du modèle.
     */
    async demander({ request, tourId, talkId, signal, placer = null }) {
      const images = await prisesDe(talkId).catch(() => new Map());
      if (signal?.aborted) return null;
      const cle = `prises-${tourId}`,
        avecImage = prise => ({ ...prise, ...images.get(prise.take) });
      try {
        return await new Promise(dire => {
          const repondu = reponse => {
              const lue = reponseLue(request, reponse),
                dites = reponse.mots ? null : reponsesDe(request.call, lue);
              if (dites) placer?.(bulleDeReponses(dites));
              dire(lue);
            },
            bloc =
              request.kind === 'remarks'
                ? blocDesRemarques({ prises: request.items.map(avecImage), repondre: repondu })
                : blocDuChoix({ question: request.question, prises: request.takes.map(take => avecImage({ take })), repondre: repondu });
          file.poser(cle, { talkId, demande: request, bloc });
          signal?.addEventListener?.('abort', () => dire(null), { once: true });
        });
      } finally {
        file.retirer(cle);
      }
    },

    /** Le message de `talkId` est resté sans réponse : `dit` (blocage.mjs, `blocageDit`), et ce que fait chaque bouton. */
    bloquer(talkId, dit, gestes) {
      file.poser(cleBloquee(talkId), { talkId, demande: { kind: 'blocage' }, bloc: blocDuBlocage(dit, gestes) });
      quandBloque(talkId, true);
    },
    /** Il repart, revient dans la saisie, ou un autre part après lui. */
    debloquer(talkId) {
      if (!file.de(cleBloquee(talkId))) return;
      file.retirer(cleBloquee(talkId));
      quandBloque(talkId, false);
    },
    bloquee: talkId => Boolean(file.de(cleBloquee(talkId))),

    /** La dernière création a gardé la carte graphique (`prise`), où qu'on soit ; `liberer` la rend. */
    carte(prise, { dit, liberer } = {}) {
      if (prise === Boolean(file.de('carte'))) return;
      if (!prise) return file.retirer('carte');
      const bloc = blocDeDemande({
        nom: dit,
        titre: dit,
        seule: true,
        boutons: [
          {
            mot: 'Libérer le GPU',
            sorte: 'oui',
            action: async () => {
              bloc.occuper(true);
              await liberer();
              bloc.occuper(false);
            },
          },
        ],
      });
      file.poser('carte', { talkId: null, demande: { kind: 'carte' }, bloc });
    },

    /** Une création proposée (chat/creations/), ou tout autre bloc conduit ailleurs : posé, redessiné, retiré. */
    poser: (cle, attente) => file.poser(cle, attente),
    changer: (cle, bloc) => file.changer(cle, bloc),
    retirer: cle => file.retirer(cle),

    /** La conversation à l'écran a changé. */
    suivre() {
      file.suivre();
      rappel.suivre();
    },
    /** Ce qui attend à l'écran : `{talkId, demande, bloc}`, sinon null. */
    enCours: () => file.enCours(),
    /** La question qui tient la place de la saisie (question.mjs), sinon null. */
    question: () => (file.enCours()?.bloc.saisie ? file.enCours().bloc : null),
  };
}
