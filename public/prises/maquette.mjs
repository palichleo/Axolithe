/**
 * Une maquette dans la vue des prises (media-window.mjs) : la même scène, la même barre, le même fil, où les voisines sont les
 * autres versions du même fichier. Ce module tient ce qui lui est propre : elle vit au milieu, son écran se choisit, son
 * fichier peut revenir à cette version, son code se lit, ses textes et ses couleurs se retouchent, des notes s'y posent, et
 * Infos dit ce qui n'y va pas.
 */
import { RETOUCHE, etiquette, nomDit } from '../chat/apercu/mots.mjs';
import { duMemeFichier, imageDe } from '../chat/apercu/versions.mjs';
import { cadreDeLaMaquette } from './maquette-cadre.mjs';
import { codeDeLaMaquette } from './maquette-code.mjs';
import { boiteDeMaquette, celuiDe, ecransDe } from './maquette-ecrans.mjs';
import { bandeDeLaMaquette } from './maquette-gestes.mjs';
import { infosDeLaMaquette } from './maquette-infos.mjs';
import { notesDeLaMaquette } from './maquette-notes.mjs';
import { portDeLaMaquette } from './maquette-port.mjs';
import { repriseDesMaquettes } from './maquette-reprise.mjs';
import { retoucheDeLaMaquette } from './maquette-retouche.mjs';

/** Le temps avant de prendre l'image d'une version qui n'en a pas (ms) : l'agent la fait peut-être vérifier, ou en écrit une autre. */
const ATTENTE_DE_L_IMAGE = 1500,
  /** Le dossier d'une maquette, le temps de lire où mène un lien : rien au-dessus. */
  DOSSIER = 'http://m/d/';

export const nomDeLaPrise = ({ maquette }) => `Maquette ${nomDit(maquette.nom, maquette.version)}`;
/** La page où mène `vers`, un lien de la page `page` : `{ nom, ancre }` ; rien quand elle sort du dossier de la maquette. */
export function pageVisee(vers, page) {
  try {
    const { pathname, hash, origin } = new URL(vers, DOSSIER + page.split('/').map(encodeURIComponent).join('/')),
      nom = decodeURIComponent(pathname);
    return (origin + nom).startsWith(DOSSIER) ? { nom: (origin + nom).slice(DOSSIER.length), ancre: decodeURIComponent(hash) } : null;
  } catch {
    return null;
  }
}
export const etiquetteDeLaPrise = ({ maquette }) => etiquette(maquette.nom, maquette.version);

/**
 * `versions` (chat/apercu/versions.mjs) ; `echelle()` : celle de la scène ; `cadrer(ecran)` : la fenêtre donne au cadre la place
 * de cet écran ; `titre(texte)` : celui du panneau ; `notice(texte)` ; `reculer()` : ce que fait Échap dans la vue ;
 * `suivre(conversation)` : ses versions ont changé, la vue les suit ; `saisie` : les notes dans la saisie du chat.
 */
export function maquettesDansLaVue({ $, versions, echelle, cadrer, titre, notice, reculer, suivre = () => {}, saisie = { proposer: () => {} } }) {
  const port = portDeLaMaquette(),
    cadre = cadreDeLaMaquette({ frame: $('media-frame'), quandChange: () => ici && (dire(), prendreLImage()), surEchap: reculer, surLien, relier: element => port.relier(element) }),
    code = codeDeLaMaquette({ zone: $('media-zone'), notice }),
    infos = infosDeLaMaquette({ corps: $('media-panel-body') }),
    reprise = repriseDesMaquettes(),
    bande = bandeDeLaMaquette({
      milieu: $('media-bar-middle'),
      bout: $('media-bar-start'),
      notice,
      gestes: { taille, revenir, code: basculerLeCode, retoucher, relancer, dossier },
    }),
    part = () => boiteDeMaquette(ici.ecran, echelle()).part,
    ecran = () => ici.ecran,
    notes = notesDeLaMaquette({
      zone: $('media-frame'),
      port,
      versions,
      echelle: part,
      ecran,
      page: () => (cadre.ou().page || '').split('#')[0],
      saisie,
      enRetouche: () => retouche.ouverte(),
      notice,
    }),
    retouche = retoucheDeLaMaquette({
      zone: $('media-frame'),
      cadre,
      port,
      versions,
      notice,
      part,
      ecran,
      quandChange: () => ici && dire(),
      quandFinie: finie,
      plus: [notes.bouton],
    });
  port.sur('prete', () => cadre.montree());
  let ici = null,
    // Axolithe répond : rien ne se retouche.
    occupee = false;
  // Écrire à Axolithe clôt la retouche : il la lit avec le message qui suit.
  $('prompt')?.addEventListener('focus', () => void retouche.finir());

  /** Pourquoi elle ne peut pas se retoucher, ou rien. */
  function raison() {
    if (retouche.ouverte()) return '';
    if (occupee) return RETOUCHE.ecrit;
    if (!ici.record.maquette.actuelle) return RETOUCHE.pasActuelle;
    return cadre.arretee() ? RETOUCHE.arretee : '';
  }
  function dire() {
    const { actuelle } = ici.record.maquette;
    bande.dire({ ecran: ici.ecran, actuelle, code: code.ouvert(), retouche: { ouverte: retouche.ouverte(), raison: raison() } });
  }
  /** Une demande au serveur ; ce qu'il refuse se dit. */
  async function demander(faire) {
    const { conversationId, maquette } = ici.record;
    try {
      return await faire(conversationId, maquette.numero, maquette);
    } catch (erreur) {
      notice(erreur.message);
    }
  }
  function placer() {
    cadrer(ici.ecran);
    cadre.placer(ici.ecran, part());
    retouche.placer();
    notes.placer();
  }
  /** Annotée, elle s'ouvre avec de quoi suivre ses pastilles. */
  const suffixeDeVue = () => (ici.record.maquette.notes ? '&notes=1' : '');
  function retoucher() {
    if (retouche.ouverte()) return void retouche.finir();
    code.fermer();
    retouche.commencer(ici.record);
    dire();
  }
  /** La retouche est close et gardée : ses notes vont à la saisie, la vue suit la version qu'elle a faite, sinon la maquette
   * reprend sa vie. */
  async function finie(record, numero) {
    await notes.reporter(record, numero);
    if (!ici) return;
    suivre(record.conversationId);
    if (ici.record.maquette.numero === record.maquette.numero) cadre.rouvrir(suffixeDeVue());
  }
  function taille(ecran) {
    ici.ecran = ecran;
    reprise.choisir(ecran);
    code.fermer();
    placer();
    dire();
  }
  /** Un lien vers une autre de ses pages : gardée avec elle, elle s'ouvre à sa place. */
  function surLien(vers) {
    const { maquette } = ici.record,
      visee = pageVisee(vers, (cadre.ou().page || maquette.nom).split('#')[0]);
    if (visee?.nom === maquette.nom) return cadre.aller(visee.ancre && maquette.nom + visee.ancre);
    if (visee && /\.html?$/i.test(visee.nom) && Object.hasOwn(maquette.voisins ?? {}, visee.nom)) return cadre.aller(visee.nom + visee.ancre);
    notice(`${visee?.nom || vers} n’est pas à côté de cette maquette.`);
  }
  /** Une version que personne n'a fait vérifier n'a pas d'image : la page la prend, une fois sûre qu'elle vit et qu'on y reste. */
  function prendreLImage() {
    const { record } = ici,
      { numero, ecran } = record.maquette,
      sansImage = () => !imageDe(versions.une(record.conversationId, numero), ecran);
    if (document.hidden || cadre.arretee() || !sansImage()) return;
    setTimeout(() => {
      if (ici?.record.id !== record.id || cadre.arretee() || !sansImage()) return;
      void versions.illustrer(record.conversationId, numero, ecran).catch(() => {});
    }, ATTENTE_DE_L_IMAGE);
  }
  async function relancer() {
    await retouche.finir();
    code.fermer();
    cadre.relancer();
    dire();
  }
  function dossier() {
    void demander((conversation, numero) => versions.ouvrirLeDossier(conversation, numero));
  }
  async function revenir() {
    await retouche.finir();
    void demander(async (conversation, numero, { nom, version }) => {
      const gardee = await versions.revenir(conversation, numero);
      notice(`${nom} est revenu à la version ${version}.${gardee ? ` Ce qu’il contenait est gardé en version ${gardee.version}.` : ''}`);
    });
  }
  async function basculerLeCode() {
    if (code.ouvert()) return fermerLeCode();
    await retouche.finir();
    const sienne = ici;
    await demander(async (conversation, numero) => {
      const texte = await versions.code(conversation, numero);
      if (ici === sienne) code.montrer(texte);
    });
    if (ici === sienne) dire();
  }
  /** Le code était ouvert sur la version d'avant : celui de celle-ci prend sa place. */
  async function reprendreLeCode(suite) {
    const sienne = ici,
      { conversationId, maquette } = ici.record,
      texte = await versions.code(conversationId, maquette.numero).catch(() => null);
    if (ici !== sienne || texte === null) return;
    code.montrer(texte, suite);
    dire();
  }
  function fermerLeCode() {
    if (!code.ouvert()) return false;
    code.fermer();
    dire();
    return true;
  }
  /** Son relevé, lu dans la conversation quand la page ne l'a pas encore. */
  async function direLesInfos() {
    const { record } = ici,
      fiche = { maquette: record.maquette, creeLe: record.createdAt };
    infos.dire({ ...fiche, lignes: null });
    const lignes = await versions.releve(record.conversationId, record.maquette.numero).catch(() => []);
    if (ici?.record === record) infos.dire({ ...fiche, lignes });
  }

  return {
    montrer(record) {
      // (Une autre version s'ouvre : la retouche de celle d'avant est gardée.)
      if (retouche.ouverte() && retouche.record().maquette.numero !== record.maquette.numero) void retouche.finir();
      const { maquette } = record,
        ecrans = ecransDe(maquette.ecran),
        derniere = duMemeFichier(versions.toutes(record.conversationId), maquette.numero)[0]?.numero === maquette.numero,
        suite = reprise.arriver(record, derniere),
        // La page où l'on était : la première, ou une autre que cette version a aussi.
        [nom] = (suite?.page || maquette.nom).split('#'),
        autre = Object.hasOwn(maquette.voisins ?? {}, nom);
      ici = { record, ecran: reprise.ecran(record, ecrans) ?? celuiDe(ecrans, maquette.ecran) };
      titre(`${maquette.nom} · v${maquette.version}`, nomDeLaPrise(record));
      bande.dessiner(ecrans);
      cadrer(ici.ecran);
      cadre.montrer(maquette, `${record.conversationId}/${maquette.numero}`, ici.ecran, part(), {
        page: autre ? suite.page : '',
        place: autre || nom === maquette.nom ? suite?.place : '',
        suffixe: suffixeDeVue(),
      });
      dire();
      void notes.montrer(record);
      void direLesInfos();
      if (suite?.code) void reprendreLeCode(suite.code);
    },
    /** La même version, relue : le fichier a pu changer. */
    redire(record) {
      ici.record = record;
      dire();
      void notes.redire(record);
      if (suffixeDeVue() && !cadre.suffixe()) cadre.rouvrir(suffixeDeVue());
    },
    /** Elle se retouche : ses nouvelles versions attendent la fin. */
    enRetouche: () => retouche.ouverte(),
    /** Échap, Ctrl+Z, le clavier à côté de la maquette. Vrai s'ils ont fait quelque chose. */
    finirLaRetouche: () => retouche.ouverte() && (void retouche.finir(), true),
    annulerLaRetouche: () => retouche.ouverte() && (retouche.annuler(), true),
    /** Axolithe répond, ou a fini. */
    reponse(enCours) {
      if (occupee === enCours) return;
      occupee = enCours;
      if (enCours) void retouche.finir();
      if (ici) dire();
    },
    /** La fenêtre a changé de taille. */
    placer: () => ici && placer(),
    /** Échap ferme d'abord le code. Vrai s'il l'était. */
    fermerLeCode: () => Boolean(ici) && fermerLeCode(),
    /** (La main vient sur la bande.) Le fichier a pu changer depuis. */
    relire: () => ici && void versions.lire(ici.record.conversationId).catch(() => {}),
    fermer() {
      notes.fermer();
      void retouche.finir();
      if (ici) reprise.partir({ ...cadre.ou(), code: code.ouvert() ? { defile: code.defile() } : null }, $('original-dialog').open);
      code.fermer();
      cadre.fermer();
      port.fermer();
      ici = null;
    },
  };
}
