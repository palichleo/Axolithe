/**
 * La mise à jour d'Axolithe, sans jamais prendre la page : le petit bloc en bas à gauche des Paramètres, la barre en bas à
 * gauche de la fenêtre pendant qu'elle se prépare, la notification avant qu'Axolithe redémarre, et un mot au retour. Partout la
 * même pièce sobre : son nom, une phrase vraie (mise-a-jour-mots.mjs), un trait fin (composants/trait.mjs), un geste.
 *
 * Le serveur sait où elle en est (`GET /api/updates/install`) : la page le relit, et le dit. Une page rechargée au milieu
 * la reprend. Axolithe ne redémarre que quand tout est prêt, que plus rien n'est en cours, et que la notification a eu le
 * temps d'être lue ; la page donne alors tout ce qu'elle tient (`session`), et la page suivante le reprend. Entre les deux, qui a
 * la main répond à la même adresse par ce qu'il fait (axolithe-setup, `en_attendant`), et « Annuler » lui arrive.
 */
import { bouton, boutonIcone } from '../composants/bouton.mjs';
import { noeud } from '../composants/noeud.mjs';
import { trait } from '../composants/trait.mjs';
import { ditDeLEchec, ditDeLaMiseAJour, ditDeLaRecherche, plusRecente } from './mise-a-jour-mots.mjs';

/** Le pas des questions au serveur, le temps de lire la notification, et le temps qu'elle reste quand rien ne se passe. */
export const PAS = 500,
  LIRE = 8000,
  RESTE = 14000;
/** Sans un mot de personne : après une minute, revenir à la version d'avant se propose ; ensuite, Axolithe n'a pas redémarré. */
const REVENIR = 60_000,
  SANS_UN_MOT = 180_000;
const MOTS_DU_RETOUR = 4600;
/** La page de la dernière version, avec son installateur. */
const INSTALLATEUR = 'https://github.com/palichleo/Axolithe/releases/latest';
const secondes = ms => Math.floor(ms / 1000);

/**
 * Le bloc, la barre et la notification, branchés. `bloc` : la section des Paramètres. Ce que la page donne :
 * - `api(route, corps)`, `suivant()` (ce que dit qui répond maintenant : jeton, `updating`, `update`), `jeton()` ;
 * - `installee()` : la version qui tourne ; `trouvee(version)` : celle qui est proposée, ou '' ;
 * - `occupeIci()` : ce que la page fait et que le serveur ne voit pas encore ('creation'…), ou '' ;
 * - `permettre(acceptes, { seul })` : faux, Axolithe ne doit pas redémarrer et la version reste proposée ; demandé au clic, et de
 *   nouveau juste avant de redémarrer (`seul` : sans geste de personne). `acceptes` : ce qui l'a déjà été, d'une fois à l'autre ;
 * - `figer(oui)` : plus rien ne se lance, le temps de redémarrer ; `enregistrer()` : tout ce qui se garde est gardé (faux :
 *   ce n'est pas possible) ; `session()` : ce que la page suivante reprendra ; `rendre(jeton, session)` : la session telle
 *   qu'elle est au dernier instant, donnée au serveur suivant ; `recharger()` ;
 * - `annoncee(oui)` : le redémarrage est annoncé, ou ne l'est plus ; `dire(mots)` : pour un lecteur d'écran ;
 * - `revenir()` : la fenêtre ramène la version d'avant, sans serveur (absent dans un navigateur).
 */
export function setupMiseAJour({
  bloc,
  api,
  suivant,
  jeton,
  installee,
  trouvee = () => {},
  occupeIci = () => '',
  permettre = async () => true,
  figer = () => {},
  enregistrer = async () => true,
  session = () => ({}),
  rendre = async () => {},
  recharger = () => location.reload(),
  annoncee = () => {},
  dire = () => {},
  revenir = null,
  doc = document,
  pause = ms => new Promise(suite => setTimeout(suite, ms)),
  maintenant = () => Date.now(),
}) {
  let suivi = { etat: 'repos', version: '', mot: '' },
    // Au repos : la version proposée, sinon ce que la dernière recherche a dit.
    offre = suivi,
    verifieLe = 0,
    // Chaque suivi a son numéro : annulé, celui d'avant s'arrête de lui-même.
    numero = 0,
    enCours = false,
    demande = false,
    acceptes = new Set(),
    annonce = false;
  const lire = async (route, corps) => (await api(route, corps)).json();

  const doux = (mot, action) => bouton({ mot, sorte: 'doux', action: () => void action() });
  const GESTES = {
    installer: () => bouton({ mot: 'Mettre à jour', action: () => void installer() }),
    annuler: () => doux('Annuler', annuler),
    reessayer: () => doux('Réessayer', installer),
    'plus-tard': () => doux('Plus tard', annuler),
    fermer: () => doux('Fermer', annuler),
    revenir: () => doux('Revenir à la version d’avant', () => (poser({ ...suivi, annulee: maintenant(), la: 0 }), revenir())),
    chercher: () => boutonIcone({ icone: 'refaire', nom: 'Chercher une mise à jour d’Axolithe', action: () => void chercher({ encore: true }) }),
    // (Un lien : la fenêtre l'ouvre dans le navigateur du système, external-links.mjs.)
    installateur: () => noeud('a', { classe: 'neuf bouton doux', href: INSTALLATEUR, target: '_blank', rel: 'noopener', texte: 'Télécharger l’installateur' }),
  };
  /** Le bloc ou la barre : les mêmes mots, la même avancée, les mêmes gestes ; chacun sa place (mise-a-jour.css). */
  function piece(classe) {
    const titre = noeud('p', { classe: 'maj-titre' }),
      mot = noeud('p', { classe: 'maj-mot' }),
      avance = trait('Mise à jour d’Axolithe'),
      gestes = noeud('div', { classe: 'maj-gestes' }),
      element = noeud('div', { classe: 'neuf ' + classe }, titre, mot, avance.element, gestes);
    let montres = '';
    return {
      element,
      peindre(dit, etat) {
        element.dataset.etat = etat;
        if (titre.textContent !== dit.titre) titre.textContent = dit.titre;
        if (mot.textContent !== dit.mot) mot.textContent = dit.mot;
        if (dit.bulle) mot.dataset.tip = dit.bulle;
        else delete mot.dataset.tip;
        avance.element.hidden = dit.fait === undefined;
        if (dit.fait !== undefined) avance.dire(dit.fait);
        // Les gestes ne sont refaits que quand ils changent : un bouton visé reste sous la souris et garde le clavier.
        if (montres === dit.gestes.join()) return;
        montres = dit.gestes.join();
        gestes.replaceChildren(...dit.gestes.map(geste => GESTES[geste]()));
      },
    };
  }
  const auBloc = piece('maj-bloc'),
    barre = piece('maj-barre');
  bloc.replaceChildren(auBloc.element);
  barre.element.hidden = true;
  doc.body.append(barre.element);

  /** Ce qui en est montré : le bloc toujours, la barre tant que quelque chose se prépare ou a manqué. */
  function poser(suite) {
    const avant = suivi.etat;
    suivi = { ...suite };
    const dit = ditDeLaMiseAJour(suivi, installee()),
      montree = ['telechargement', 'installation', 'attend', 'annonce', 'redemarrage', 'echec'].includes(suivi.etat);
    auBloc.peindre(dit, suivi.etat);
    barre.peindre(dit, suivi.etat);
    barre.element.hidden = !montree;
    if (montree) doc.body.dataset.maj = 'oui';
    else delete doc.body.dataset.maj;
    if (montree && suivi.etat !== avant) dire(suivi.etat === 'telechargement' ? 'Téléchargement de la mise à jour.' : dit.mot);
  }
  const auRepos = () => poser(offre);

  const libre = () => !enCours && !['echec', 'redemarrage'].includes(suivi.etat);
  /** Ce que rend `reponse`, une recherche chez GitHub. Tant qu'elle dure, `montrer` reçoit ce que le serveur en dit. */
  async function pendant(reponse, montrer) {
    let finie = false;
    const fin = reponse.then(() => (finie = true), () => (finie = true));
    while (!finie) {
      await Promise.race([fin, pause(PAS)]);
      const lu = finie ? null : await Promise.race([fin, lire('updates').catch(() => null)]);
      if (lu?.searching && !finie) montrer(lu.searching);
    }
    return reponse;
  }
  /** Celle du lancement n'est pas forcément revenue : elle est attendue, sinon la version neuve ne se verrait qu'aux Paramètres. */
  async function celleDuLancement() {
    for (;;) {
      const lu = await lire('updates');
      if (lu.checked !== false) return lu;
      await pause(PAS * 2);
    }
  }
  /** Ce qu'une recherche a donné devient l'offre ; vrai : une version à installer. */
  function retenir(lu) {
    // Proposée seulement si elle est plus récente que celle qui tourne.
    const disponible = lu.available === true && plusRecente(lu.version, installee()),
      // (`ago` : le serveur a cherché il y a tant de secondes.)
      quand = maintenant() - (lu.ago ?? 0) * 1000,
      dit = ditDeLaRecherche({ ...lu, available: disponible }, new Date(quand).toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' }));
    if (dit.faite) verifieLe = quand;
    offre = disponible ? { etat: 'disponible', version: lu.version, date: lu.date, size: lu.size } : dit;
    trouvee(disponible ? lu.version : '');
    return disponible;
  }
  /** `encore` : le bouton, ou les Paramètres ouverts longtemps après ; sinon, ce que le serveur a déjà lu. */
  async function chercher({ encore = false } = {}) {
    if (encore && libre()) poser({ etat: 'cherche', version: '' });
    try {
      const lu = await (encore ? pendant(lire('updates?refresh=1'), searching => libre() && poser({ etat: 'cherche', version: '', searching })) : celleDuLancement()),
        disponible = retenir(lu);
      if (encore) dire(disponible ? 'Mise à jour disponible.' : lu.error ? 'Vérification impossible.' : 'Aucune mise à jour trouvée.');
    } catch {
      if (offre.etat !== 'disponible') offre = { etat: 'repos', version: '', mot: 'Vérification impossible', raison: 'Vérification impossible (hors ligne ?)' };
    }
    // (Celle que l'utilisateur a demandée reste à l'écran jusqu'à sa réponse.)
    if (libre() && (encore || suivi.etat !== 'cherche')) auRepos();
  }

  // ---------- la notification : en haut à droite, au-dessus de tout, même des Paramètres ouverts
  const avisAvance = trait('Axolithe va redémarrer'),
    avis = noeud(
      'div',
      { classe: 'neuf maj-avis', role: 'alert', popover: 'manual' },
      noeud('p', { classe: 'maj-titre', texte: 'Axolithe va redémarrer' }),
      noeud('p', { classe: 'maj-mot', texte: 'Ne lancez pas de création. Tout ce que vous faites est enregistré et revient au retour.' }),
      avisAvance.element,
    );
  avisAvance.dire(null);
  doc.body.append(avis);
  let paruLe = null,
    fenetreDessus = null;
  const visible = () => paruLe !== null;
  function montrerAvis() {
    if (!visible()) paruLe = maintenant();
    avis.classList.remove('part');
    fenetreDessus = doc.querySelector('dialog:modal');
    avis.showPopover?.();
  }
  /** Une fenêtre ouverte depuis passerait dessus : elle est remise au-dessus, sans rejouer son arrivée. */
  function garderDessus() {
    const dessus = doc.querySelector('dialog:modal');
    if (!visible() || dessus === fenetreDessus) return;
    fenetreDessus = dessus;
    avis.classList.add('la');
    avis.hidePopover?.();
    avis.showPopover?.();
  }
  async function replierAvis() {
    if (!visible()) return;
    paruLe = null;
    avis.classList.add('part');
    await pause(260);
    if (visible()) return;
    avis.classList.remove('part', 'la');
    avis.hidePopover?.();
  }

  function annoncer(oui) {
    if (annonce === oui) return;
    annonce = oui;
    annoncee(oui);
    if (oui) montrerAvis();
    else void replierAvis();
  }

  function rater(quoi, { raison = '', version = suivi.version, sansReprise = false, refusee = false } = {}) {
    enCours = false;
    numero++;
    annoncer(false);
    poser({ etat: 'echec', version, mot: ditDeLEchec(quoi, { version, installee: installee() }), raison, sansReprise, refusee });
  }

  /** « Mettre à jour », « Réessayer ». */
  async function installer() {
    if (enCours || demande) return;
    // « Réessayer » garde ce qui a été accepté.
    if (suivi.etat !== 'echec') acceptes = new Set();
    const refusee = suivi.refusee || suivi.etat === 'refusee';
    demande = true;
    const permis = await permettre(acceptes, { seul: false }).finally(() => (demande = false));
    if (!permis || enCours) return;
    enCours = true;
    const ce = ++numero;
    const depart = { etat: 'telechargement', version: offre.version || suivi.version, fait: 0, total: offre.size ?? 0 };
    poser(depart);
    try {
      // Une version qui n'avait pas démarré ici n'est plus proposée : ce clic la redemande.
      if (refusee) retenir(await pendant(lire('updates/again', {}), searching => ce === numero && poser({ ...depart, ...searching })));
      if (ce !== numero) return;
      await api('updates/install', {});
    } catch (erreur) {
      if (ce === numero) rater('', { raison: erreur.message, refusee });
      return;
    }
    if (ce === numero) await suivre(ce);
  }
  /** « Annuler », « Plus tard » : la version reste proposée, et la file des créations repart. */
  async function annuler() {
    if (suivi.etat === 'redemarrage') {
      // Il n'y a plus de serveur à garder : celui d'avant est rouvert, et `redemarrer` l'attend.
      poser({ ...suivi, annulee: maintenant(), la: 0 });
      return void (await api('updates/cancel', {}).catch(() => {}));
    }
    numero++;
    enCours = false;
    annoncer(false);
    auRepos();
    await api('updates/cancel', {}).catch(() => {});
  }

  async function suivre(ce) {
    let aAttendu = false;
    for (;;) {
      let dit = null;
      try {
        dit = await lire('updates/install');
      } catch {
        // Un serveur occupé un instant : la question suivante.
      }
      if (ce !== numero) return;
      const etape = dit?.step === 'install' ? 'installation' : 'telechargement',
        version = dit?.version;
      if (dit?.state === 'error') return rater(['silence', 'refus'].includes(dit.why) ? dit.why : suivi.etat, { raison: dit.error, version });
      if (dit && !['preparing', 'waiting', 'ready', 'restarting'].includes(dit.state)) {
        // Annulée d'une autre page.
        enCours = false;
        annoncer(false);
        return auRepos();
      }
      if (dit?.state === 'preparing') poser({ etat: etape, version, fait: dit.received, total: dit.total, retry: dit.retry, quiet: dit.quiet });
      if (dit && (dit.state !== 'preparing' || etape === 'installation')) annoncer(true);
      garderDessus();
      if (['waiting', 'ready'].includes(dit?.state)) {
        const attend = dit.state === 'waiting' ? dit.for || 'travail' : occupeIci();
        if (attend) {
          aAttendu = true;
          poser({ etat: 'attend', version, attend });
        } else {
          poser({ etat: 'annonce', version });
          // Repliée pendant l'attente, elle revient avant qu'Axolithe ne redémarre.
          montrerAvis();
          if (maintenant() - paruLe >= LIRE) {
            const permis = await permettre(acceptes, { seul: true });
            if (ce !== numero) return;
            if (!permis) return annuler();
            if (await redemarrer(ce, version)) return;
          }
        }
      }
      if (aAttendu && suivi.etat === 'attend' && visible() && maintenant() - paruLe > RESTE) void replierAvis();
      await pause(PAS);
      if (ce !== numero) return;
    }
  }

  /** Vrai : Axolithe redémarre, ou ne le peut pas ; faux : quelque chose vient de commencer, il attend encore. */
  async function redemarrer(ce, version) {
    figer(true);
    const avant = jeton();
    try {
      if (!(await enregistrer())) throw Object.assign(new Error('La conversation n’a pas pu être enregistrée.'), { quoi: 'session' });
      if (ce !== numero) {
        figer(false);
        return true;
      }
      await api('updates/restart', { session: session() });
    } catch (erreur) {
      figer(false);
      if (erreur?.busy) return false;
      await api('updates/cancel', {}).catch(() => {});
      if (ce === numero) rater(erreur?.quoi ?? '', { raison: erreur.message, version });
      return true;
    }
    if (await leSuivant(avant, version)) return true;
    figer(false);
    rater('muet', { version, sansReprise: true });
    return true;
  }
  /** Le nouvel Axolithe, ou celui d'avant s'il revient : la page se recharge sur lui. Faux : plus personne ne dit rien. */
  async function leSuivant(avant, version) {
    const debut = maintenant();
    let entendu = debut,
      quoi = '',
      change = debut;
    // (Dit avant de demander : la première réponse peut tarder deux secondes.)
    poser({ etat: 'redemarrage', version, total: 0 });
    while (maintenant() - entendu < SANS_UN_MOT) {
      const la = await suivant().catch(() => null),
        heure = maintenant(),
        update = la?.update ?? null;
      if (la) entendu = heure;
      if (la?.token && la.token !== avant && !la.updating) {
        // Ce qui a été écrit pendant qu'Axolithe redémarrait.
        await rendre(la.token, session()).catch(() => {});
        recharger();
        return true;
      }
      if ((update?.what ?? '') !== quoi) [quoi, change] = [update?.what ?? '', heure];
      const { annulee } = suivi,
        // Depuis quand il le dit ; sans un mot de personne, depuis qu'Axolithe est parti ; annulée, depuis le clic.
        depuis = annulee ?? (update ? change : debut);
      poser({ etat: 'redemarrage', version, update, la: secondes(heure - depuis), total: secondes(heure - debut), muet: Boolean(revenir) && heure - entendu >= REVENIR, annulee });
      await pause(PAS);
    }
    return false;
  }

  // ---------- au retour, sous la roue
  const retour = noeud('p', { classe: 'neuf maj-retour', role: 'status', hidden: true });
  doc.body.append(retour);
  async function installeeDite(version = installee()) {
    retour.textContent = `Axolithe ${version} est installé`;
    retour.hidden = false;
    await pause(MOTS_DU_RETOUR);
    retour.classList.add('part');
    await pause(400);
    retour.hidden = true;
    retour.classList.remove('part');
  }

  auRepos();
  return {
    chercher,
    /** Les Paramètres s'ouvrent : cherchée de nouveau si la dernière recherche a dix minutes. */
    ouverts: () => maintenant() - verifieLe > 600_000 && void chercher({ encore: true }),
    /** « Redémarrer » : la barre le dit pendant ce temps. */
    redemarre: oui => (oui ? poser({ etat: 'redemarrage', version: '' }) : auRepos()),
    /** La page rechargée au milieu d'une mise à jour : elle la suit de nouveau. */
    async reprendre() {
      const dit = await lire('updates/install').catch(() => null);
      if (enCours || demande || !['preparing', 'waiting', 'ready'].includes(dit?.state)) return;
      enCours = true;
      await suivre(++numero);
    },
    installeeDite,
    /**
     * De retour après un redémarrage : `fin`, ce que `GET /api/updates/install` en garde. La nouvelle version tourne : dite
     * installée, et rien d'autre ne le dit ; sinon, ce qui l'a empêchée, et de quoi recommencer.
     */
    async revenue(fin) {
      if (fin.version === installee() && !['rolled-back', 'error'].includes(fin.state)) return void installeeDite();
      // (Le lanceur écrit la fin un instant après que le serveur a répondu.)
      for (let i = 0; i < 10 && ['installing', 'restarting', 'rolling-back'].includes(fin.state); i++) {
        await pause(PAS);
        fin = await lire('updates/install').catch(() => fin);
      }
      if (fin.why === 'annulee') return;
      rater({ retenue: 'retenue', arretee: 'retour', muette: 'retour' }[fin.why] ?? 'coupee', { raison: fin.error, version: fin.version, refusee: true });
    },
    enCours: () => enCours,
  };
}
