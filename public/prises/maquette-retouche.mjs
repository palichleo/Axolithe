/**
 * Une séance de retouche à la main : la maquette s'ouvre avec de quoi la retoucher (`&retouche=1`) et un port que la page seule
 * tient ; chaque retouche part au serveur avec toutes celles d'avant, comptées depuis la version ouverte, qui en garde une seule
 * version pour la séance. Close, l'agent le lit. Rien de ce que dit la maquette n'est cru : chaque champ est relu.
 */
import { RETOUCHE } from '../chat/apercu/mots.mjs';
import { barreDeRetouche } from './maquette-retouche-barre.mjs';

/** Le temps qu'un texte encore en cours d'écriture a pour arriver quand la séance se ferme (ms). */
const DERNIER_MOT = 300;
const TEXTE_MAX = 20_000,
  NOM_MAX = 200,
  HEXA = /^#[0-9a-f]{6}$/i,
  RAISONS = ['', 'degrade', 'image', 'script'];
/** La phrase n'est dite qu'à la première retouche de la page. */
const DEJA_DITE = 'axolithe.retouche';

const entier = n => Number.isSafeInteger(n) && n >= 0;
const texte = (dit, max = TEXTE_MAX) => (typeof dit === 'string' && dit.length <= max ? dit : null);

export function rectLu(rect) {
  const { x, y, l, h } = rect ?? {};
  return [x, y, l, h].every(Number.isFinite) ? { x, y, l, h } : null;
}
export function couleursLues(couleurs) {
  const une = couleur =>
    HEXA.test(couleur?.valeur) && RAISONS.includes(couleur.raison)
      ? { valeur: couleur.valeur, alpha: Number.isFinite(couleur.alpha) ? couleur.alpha : 1, raison: couleur.raison }
      : null;
  const lues = { texte: une(couleurs?.texte), fond: une(couleurs?.fond) };
  return lues.texte && lues.fond ? lues : null;
}
/** Une retouche telle que le serveur la lit ; rien quand elle n'en a pas la forme. */
export function retoucheLue(retouche) {
  const { quoi, balise = null, rang, avant, apres, cible, propriete, alpha, nom } = retouche ?? {};
  if (quoi === 'texte') {
    if ((balise !== null && !entier(balise)) || !entier(rang) || texte(avant) === null || texte(apres) === null) return null;
    return { quoi, balise, rang, avant, apres };
  }
  if (quoi !== 'couleur' || !['texte', 'fond'].includes(propriete) || !HEXA.test(avant) || !HEXA.test(apres)) return null;
  if (!(alpha >= 0 && alpha <= 1) || texte(nom, NOM_MAX) === null) return null;
  const ou = entier(cible?.balise)
    ? { balise: cible.balise }
    : entier(cible?.regle) && texte(cible.fichier, NOM_MAX) !== null
      ? { fichier: cible.fichier, regle: cible.regle }
      : null;
  return ou && { quoi, cible: ou, propriete, avant, apres, alpha, nom };
}

/**
 * `zone` : le cadre de la prise ; `cadre` : la maquette vivante (maquette-cadre.mjs) ; `versions` ; `part()` et `ecran()` : la
 * réduction et la taille de la maquette ; `quandChange()` : la séance s'ouvre ou se ferme ; `quandFinie(record)` : close, le
 * serveur l'a ; `notice(texte)`.
 */
export function retoucheDeLaMaquette({ zone, cadre, versions, part, ecran, quandChange, quandFinie, notice }) {
  let seance = null;
  const barre = barreDeRetouche({
    zone,
    essayer: (propriete, valeur) => poster({ quoi: 'couleur', propriete, valeur, fini: false }),
    choisir: (propriete, valeur) => poster({ quoi: 'couleur', propriete, valeur, fini: true }),
    annuler: () => annuler(),
  });
  const poster = message => seance?.port?.postMessage(message);

  /** La liste entière, à la suite des envois d'avant ; `fin` : la séance est close. */
  function envoyer(sienne, fin = false) {
    const vues = [...sienne.liste];
    sienne.file = sienne.file.then(async () => {
      const liste = vues.filter(une => sienne.liste.includes(une));
      const corps = { retouches: liste.map(({ retouche }) => retouche), seance: sienne.numero, fin, ...(sienne.page && { page: sienne.page }) };
      try {
        sienne.numero = await versions.retoucher(sienne.record.conversationId, sienne.record.maquette.numero, corps);
      } catch (erreur) {
        // (La séance close pendant qu'Axolithe répond : ce qui est écrit l'est déjà.)
        if (!fin) notice(erreur.message);
        refusee(sienne, liste.at(-1), erreur.code);
      }
    });
    return sienne.file;
  }
  /** La dernière n'a pas pu se faire : elle se défait à l'écran ; autre chose a changé, la séance s'arrête. */
  function refusee(sienne, une, code) {
    if (!['apercu-texte-de-script', 'apercu-retouche-impossible'].includes(code)) {
      if (seance === sienne) void finir({ sansEnvoi: true });
      return;
    }
    sienne.liste = sienne.liste.filter(autre => autre !== une);
    if (seance !== sienne || !une) return;
    poster({ quoi: 'annuler', id: une.id });
    barre.annulable(sienne.liste.length > 0);
  }
  function annuler() {
    const une = seance?.liste.pop();
    if (!une) return;
    poster({ quoi: 'annuler', id: une.id });
    barre.annulable(seance.liste.length > 0);
    void envoyer(seance);
  }

  function recevoir(sienne, message) {
    if (seance !== sienne || !message || typeof message !== 'object') return;
    const { quoi } = message;
    if (quoi === 'prete') cadre.montree();
    else if (quoi === 'choix') {
      const rect = rectLu(message.rect),
        couleurs = couleursLues(message.couleurs);
      if (rect && couleurs) barre.montrer(couleurs, rect, part(), ecran());
      else barre.cacher();
    } else if (quoi === 'rect') {
      const rect = rectLu(message.rect);
      if (rect) barre.placer(rect, part(), ecran());
    } else if (quoi === 'retouche') {
      const retouche = retoucheLue(message.retouche);
      if (!retouche || !entier(message.id)) return;
      sienne.liste.push({ id: message.id, retouche });
      barre.annulable(true);
      void envoyer(sienne);
    } else if (quoi === 'finie') sienne.finie?.();
    else if (quoi === 'echap') void finir();
    else if (quoi === 'annuler') annuler();
  }
  /** La maquette est ouverte : elle reçoit son port. Rouverte pendant la séance, elle montrerait la version d'avant : on ferme. */
  function relier(element) {
    if (!seance) return;
    if (seance.port) return void finir();
    const { port1, port2 } = new MessageChannel(),
      sienne = seance;
    port1.onmessage = ({ data }) => recevoir(sienne, data);
    seance.port = port1;
    element.envoyer({ quoi: 'retoucher' }, [port2]);
  }

  /** `sansEnvoi` : rien n'est plus à envoyer (le fichier a changé, Axolithe répond). */
  async function finir({ sansEnvoi = false } = {}) {
    const sienne = seance;
    if (!sienne || sienne.ferme) return;
    sienne.ferme = true;
    // Un texte encore en cours d'écriture est gardé, comme d'un clic ailleurs.
    if (sienne.port && !sansEnvoi) {
      sienne.port.postMessage({ quoi: 'finir' });
      await new Promise(ok => {
        sienne.finie = ok;
        setTimeout(ok, DERNIER_MOT);
      });
    }
    seance = null;
    barre.retirer();
    sienne.port?.close();
    quandChange();
    if (!sansEnvoi && (sienne.liste.length || sienne.numero !== null)) await envoyer(sienne, true);
    else await sienne.file;
    quandFinie(sienne.record);
  }

  return {
    ouverte: () => Boolean(seance),
    /** La conversation dont une maquette se retouche. */
    record: () => seance?.record ?? null,
    commencer(record) {
      if (seance) return;
      const [page] = (cadre.ou().page || '').split('#');
      seance = { record, page: page && page !== record.maquette.nom ? page : '', liste: [], numero: null, file: Promise.resolve(), port: null };
      barre.annulable(false);
      cadre.retoucher(relier);
      try {
        if (!localStorage.getItem(DEJA_DITE)) notice(RETOUCHE.dite);
        localStorage.setItem(DEJA_DITE, '1');
      } catch {
        notice(RETOUCHE.dite);
      }
      quandChange();
    },
    finir,
    annuler,
    /** La maquette a changé de taille à l'écran. */
    placer: () => seance && barre.placer(null, part(), ecran()),
  };
}
