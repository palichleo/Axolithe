/** La demande d'une création, posée puis attendue : ses réglages se changent d'un clic, et la première réponse vaut partout. */
import { ACCEPTEE, REMPLACEE } from '../../creation-mots.mjs';
import { bouleDeLaDemande, changeDuStudio, priseDeLaDemande } from './angle.mjs';
import { A_VERIFIER, demandeDeCreation, mediaDe, verbeDe } from './demande.mjs';
import { argumentsDe } from './serie.mjs';

/** Sous son cadre : celle que vous lancez vous-même ne prend pas la file de ce qu'Axolithe vous demande. */
export function sousLeCadre(place) {
  let ici = null;
  const montrer = ({ element }) => {
    if (ici) ici.replaceWith(element);
    else place.after(element);
    ici = element;
  };
  return { poser: montrer, changer: montrer, retirer: () => ici?.remove() };
}

/**
 * `api` ; `studio()`, `ouvrirLeStudio()`, `lancerSeul()`, `notice()` : creations.mjs. Rend `demander({ ou, request, signal,
 * redessiner, dansLeStudio, acceptee })` → `creer`, `refuser`, ou `ailleurs` quand une autre page l'a acceptée (`acceptee`).
 * `ou` : `{ poser(bloc), changer(bloc), retirer() }` ; `redessiner()` : son cadre, après un réglage ; `dansLeStudio()` : le
 * Studio à l'écran la montre aussi, préremplie. Arrêtée avec la réponse (`signal`), elle s'en va. `voirDAilleurs(prise, demande)` :
 * le Studio sur cette prise, sa caméra sortie à l'angle proposé (`demande` : `{ boule, taille, signal, creer(args) }`).
 */
export function quiDemande({ api, studio, ouvrirLeStudio, voirDAilleurs = null, lancerSeul, notice, retenirLeChoix }) {
  return function demander({ ou, request, talkId, signal, acceptee = null, redessiner, dansLeStudio = null, dit = '' }) {
    const retrait = new AbortController();
    let bloc = null,
      // De quoi la retirer du Studio, où elle se montre aussi.
      auStudio = null,
      // Son modèle, pris à la main sur la carte.
      pris = false;
    return new Promise((suite, arret) => {
      if (signal.aborted) return arret(signal.reason);
      if (acceptee?.aborted) return suite('ailleurs');
      const finir = reponse => {
        if (retrait.signal.aborted) return;
        ou.retirer();
        // (Le Studio rend ce qu'elle y avait changé, sauf acceptée.)
        retrait.abort(reponse === 'refuser' ? undefined : ACCEPTEE);
        suite(reponse);
        // (Gardé pour ses prochaines créations du même usage : choix-du-modele.mjs.)
        if (pris && reponse === 'creer') void retenirLeChoix?.({ verbe: verbeDe(request), roles: Object.keys(argumentsDe(request.call)), modele: request.workflowId }).catch(() => {});
      };
      acceptee?.addEventListener('abort', () => finir('ailleurs'), { once: true, signal: retrait.signal });
      signal.addEventListener(
        'abort',
        () => {
          ou.retirer();
          retrait.abort(signal.reason);
          arret(signal.reason);
        },
        { once: true, signal: retrait.signal },
      );
      /** La même, dans le Studio, avec ses propres boutons ; `change` : ce qui vient d'en être changé ici. */
      async function proposer(montrer, change = {}) {
        if (auStudio) return;
        const celle = (auStudio = new AbortController());
        try {
          const reponse = await studio().propose(request, AbortSignal.any([retrait.signal, celle.signal]), { said: dit, show: montrer, change });
          if (auStudio === celle) finir(reponse === 'deny' ? 'refuser' : 'creer');
        } catch (erreur) {
          if (auStudio !== celle) return;
          auStudio = null;
          if (!retrait.signal.aborted && montrer) notice(erreur.message);
        }
      }
      /** Vrai quand le serveur l'a pris. */
      async function changer(change, regle) {
        bloc.occuper(true);
        try {
          const { requestId, approvalToken } = request,
            revue = await (await api('tools/revise', { requestId, approvalToken, edits: change })).json();
          // (Une seule prise n'est pas une série, et un modèle jamais utilisé n'a pas de durée : le serveur n'en dit rien.)
          delete request.series;
          delete request.expected;
          Object.assign(request, revue);
          pris ||= regle === 'modele';
          if (!retrait.signal.aborted) remontrer(change, regle);
          return true;
        } catch (erreur) {
          bloc.occuper(false);
          notice(erreur.message);
          return false;
        }
      }
      /** La demande telle que le serveur vient de la revoir, ici et au Studio. */
      function remontrer(change, regle) {
        redessiner();
        const tenait = bloc.element.contains(document.activeElement);
        bloc = dessiner();
        ou.changer(bloc);
        // Le clavier reste sur le réglage qu'on vient de changer.
        if (tenait) bloc.element.querySelector(`[data-cle="${regle}"]`)?.focus();
        if (!auStudio) return;
        auStudio.abort(REMPLACEE);
        auStudio = null;
        void proposer(false, change);
      }
      /** « Créer » : ce que l'utilisateur a changé au Studio compte, et c'est alors le Studio qui répond (proposer). */
      async function creer() {
        if (!auStudio) return finir('creer');
        bloc.occuper(true);
        try {
          const suite = await studio().accepter?.(request);
          if (retrait.signal.aborted) return;
          if (!suite) return finir('creer');
          if (suite === 'partie') return;
          if (suite === 'prix') {
            // Payante, et plus au prix que dit ce bouton : il redit le sien, et attend.
            request.askedAgain = true;
            return remontrer({});
          }
          // Payante, et changée en une autre : son prix se lit au Studio.
          notice(A_VERIFIER);
          await ouvrirLeStudio();
        } catch (erreur) {
          notice(erreur.message);
        }
        bloc.occuper(false);
      }
      /** Au Studio, la caméra sortie sur la prise avec cet angle : son bouton répond ici, avec ce que la main en a fait. */
      function ouvrirLAngle() {
        const { width, height } = request.resolution ?? {};
        voirDAilleurs(priseDeLaDemande(request, talkId), {
          boule: bouleDeLaDemande(request),
          taille: width && height ? `${width}x${height}` : '',
          signal: retrait.signal,
          async creer(args) {
            // (Refusé par le serveur, rien ne part à un autre angle que le sien : la carte attend, et dit pourquoi.)
            if (await changer(changeDuStudio(args, mediaDe(request) === 'video'))) await creer();
          },
        });
      }
      function versStudio() {
        if (bouleDeLaDemande(request)) return voirDAilleurs && priseDeLaDemande(request, talkId) ? ouvrirLAngle : null;
        if (dansLeStudio || !studio()?.accepts?.(verbeDe(request))) return null;
        return async () => {
          await ouvrirLeStudio();
          await proposer(true);
        };
      }
      const dessiner = () =>
        demandeDeCreation(request, {
          creer,
          refuser: () => finir('refuser'),
          changer,
          voir: async rang => URL.createObjectURL(await (await api(`tools/sent/${request.requestId}/${rang}`)).blob()),
          versStudio: versStudio(),
          direct: async () => {
            await lancerSeul().catch(erreur => notice(erreur.message));
            await creer();
          },
        });
      bloc = dessiner();
      ou.poser(bloc);
      // (Le Studio est celui de la conversation à l'écran : partie ailleurs, elle l'attend.)
      dansLeStudio?.(retrait.signal).then(
        () => proposer(false),
        () => {},
      );
    });
  };
}
