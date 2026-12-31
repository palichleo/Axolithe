/**
 * Les notes d'une maquette dans la vue des prises : leurs pastilles numérotées au coin de ce qu'elles visent, le champ, et ce
 * qui part à la saisie du chat. Le serveur les tient avec la version ; le cadre ne dit que les endroits (routes/apercus/notes/),
 * relus avant d'être crus. La retouche n'en sait rien : la page lui donne seulement leur bouton.
 */
import { NOTES } from '../chat/apercu/mots.mjs';
import { bouton } from '../composants/bouton.mjs';
import { noeud } from '../composants/noeud.mjs';
import { champDeNote } from './maquette-note-champ.mjs';
import { rectLu } from './maquette-retouche.mjs';

/** Le côté d'une pastille, et l'écart entre celles d'un même coin (px à l'écran). */
const PASTILLE = 20,
  ECART = 2;

const texte = (dit, max) => (typeof dit === 'string' ? dit.slice(0, max) : '');
const part = valeur => (valeur >= 0 && valeur <= 1 ? valeur : null);

/** Ce que le cadre dit d'un endroit à noter ; rien quand il n'en a pas la forme. */
export function endroitLu(endroit) {
  const { place, balise, texte: dit, x, y } = endroit ?? {};
  if (!Number.isSafeInteger(place) || place < 0 || !/^[a-z0-9-]{1,60}$/.test(balise)) return null;
  const point = part(x) !== null && part(y) !== null ? { x, y } : {};
  return { place, balise, texte: texte(dit, 200), ...point };
}
/** La place d'une pastille : à cheval sur le coin en haut à gauche de ce qu'elle vise, `rang` de côté, dans la maquette. */
export function placeDeLaPastille(rect, echelle, ecran, rang) {
  const borne = (valeur, cote) => Math.round(Math.max(0, Math.min(valeur, cote * echelle - PASTILLE)));
  return {
    x: borne(rect.x * echelle - PASTILLE / 2 + rang * (PASTILLE + ECART), ecran.largeur),
    y: borne(rect.y * echelle - PASTILLE / 2, ecran.hauteur),
  };
}
/** Les pastilles des notes, chacune à sa place ; `rang` : combien sont déjà au même coin. */
export function pastillesDe(notes, rects, echelle, ecran) {
  const prises = new Map();
  return notes.flatMap((note, i) => {
    const rect = rects.get(note.id);
    if (!rect) return [];
    const coin = `${Math.round(rect.x)},${Math.round(rect.y)}`,
      rang = prises.get(coin) ?? 0;
    prises.set(coin, rang + 1);
    return [{ note, numero: i + 1, ...placeDeLaPastille(rect, echelle, ecran, rang) }];
  });
}

/**
 * `zone` : le cadre de la prise ; `port` ; `versions` (chat/apercu/versions.mjs) ; `echelle()`, `ecran()` : la réduction et la
 * taille de la maquette ; `page()` : la page de la maquette à l'écran ; `saisie` : les notes dans la saisie du chat
 * (chat/saisie/notes.mjs) ; `enRetouche()` : elle se retouche ; `notice(texte)`.
 */
export function notesDeLaMaquette({ zone, port, versions, echelle, ecran, page, saisie, enRetouche, notice }) {
  /** `{ record, notes, nom, version }` de la version à l'écran. */
  let vue = null,
    rects = new Map();
  /** Les versions où une note a été posée depuis que la page est ouverte : `conversation/numéro`. */
  const annotees = new Set();
  /** Les gestes sur les notes partent l'un après l'autre ; une retouche close les attend. */
  let file = Promise.resolve();
  const couche = noeud('div', { classe: 'maquette-pastilles' }),
    champ = champDeNote({ zone, garder, effacer }),
    ajouter = bouton({ mot: NOTES.mot, icone: 'bulle', action: () => port.dire({ quoi: 'ou' }) });

  const ici = () => vue && { conversationId: vue.record.conversationId, numero: vue.record.maquette.numero };
  const siennes = () => (vue?.notes ?? []).filter(note => (note.page ?? vue.record.maquette.nom) === (page() || vue.record.maquette.nom));

  function dessiner() {
    if (!vue) return void couche.remove();
    const echelleIci = echelle(),
      pastilles = pastillesDe(siennes(), rects, echelleIci, ecran());
    Object.assign(couche.style, { width: `${ecran().largeur * echelleIci}px`, height: `${ecran().hauteur * echelleIci}px` });
    couche.replaceChildren(
      ...pastilles.map(({ note, numero, x, y }) => {
        const element = noeud('button', { type: 'button', classe: note.envoyee ? 'maquette-pastille partie' : 'maquette-pastille', 'aria-label': `${NOTES.mot} ${numero} : ${note.mots}`, data: { tip: note.mots }, texte: String(numero) });
        Object.assign(element.style, { left: `${x}px`, top: `${y}px` });
        element.onclick = () => champ.ouvrir({ note, rect: rects.get(note.id), part: echelle(), ecran: ecran() });
        return element;
      }),
    );
    if (!couche.isConnected) zone.append(couche);
  }
  /** Le cadre suit les endroits de ces notes. */
  function suivre() {
    rects = new Map();
    port.dire({ quoi: 'suivre', liste: siennes().map(({ id, place, texte: dit }) => ({ id, place, texte: dit })) });
    dessiner();
  }
  function poser(lues) {
    vue = { ...vue, ...lues };
    // (Hors d'une retouche, la saisie suit ce qui attend.)
    if (!enRetouche()) offrir(vue.record.conversationId, vue.record.maquette.numero, vue);
    suivre();
  }
  function demander(corps) {
    const { conversationId, numero } = ici();
    annotees.add(`${conversationId}/${numero}`);
    file = file.then(async () => {
      try {
        const lues = await versions.annoter(conversationId, numero, corps);
        if (vue && ici().conversationId === conversationId && ici().numero === numero) poser(lues);
        // (La vue partie ailleurs entre-temps : la saisie suit quand même.)
        else if (!enRetouche()) offrir(conversationId, numero, lues);
      } catch (erreur) {
        notice(erreur.message);
      }
    });
  }
  function garder(note, mots, endroit) {
    if (note) return demander({ changer: { id: note.id, mots } });
    const laPage = page();
    demander({ ajouter: { ...endroit, mots, ...(laPage && { page: laPage }) } });
  }
  function effacer(note) {
    demander({ effacer: note.id });
  }
  /** Ce qui attend d'être envoyé sur une version, à la saisie du chat. */
  function offrir(conversationId, numero, { version, nom, notes }) {
    saisie.proposer(conversationId, { numero, version, nom, liste: notes.filter(note => !note.envoyee) });
  }

  port.sur('prete', () => vue && suivre());
  port.sur('endroits', ({ liste }) => {
    if (!Array.isArray(liste)) return;
    rects = new Map(liste.map(une => [une?.id, rectLu(une?.rect)]).filter(([id, rect]) => Number.isInteger(id) && rect));
    dessiner();
  });
  port.sur('ici', message => {
    const endroit = endroitLu(message.endroit),
      rect = rectLu(message.rect);
    if (!endroit || !rect) return notice(NOTES.impossible);
    champ.ouvrir({ endroit, rect, part: echelle(), ecran: ecran() });
  });

  return {
    bouton: ajouter,
    /** La version à l'écran ; `record` : ce que la vue montre. */
    async montrer(record) {
      champ.fermer(true);
      vue = { record, notes: [], nom: record.maquette.nom, version: record.maquette.version };
      rects = new Map();
      dessiner();
      if (!record.maquette.notes) return;
      const lues = await versions.notes(record.conversationId, record.maquette.numero).catch(() => null);
      if (lues && vue?.record === record) {
        vue = { ...vue, ...lues };
        suivre();
      }
    },
    /** La maquette a changé de taille. */
    placer: () => dessiner(),
    champOuvert: () => champ.ouvert(),
    /** La même version, relue : ses notes ont pu changer (une envoyée, des notes venues d'une retouche). */
    async redire(record) {
      if (!vue || vue.record.id !== record.id) return;
      vue.record = record;
      if (record.maquette.notes === vue.notes.length && !vue.notes.some(note => !note.envoyee)) return;
      const lues = await versions.notes(record.conversationId, record.maquette.numero).catch(() => null);
      if (!lues || vue?.record !== record) return;
      vue = { ...vue, ...lues };
      suivre();
    },
    /** Une retouche close : ce qui attend suit la version `vers` qu'elle a laissée, puis va à la saisie. */
    async reporter(record, vers) {
      const { conversationId, maquette } = record;
      await file;
      if (!maquette.notes && !annotees.has(`${conversationId}/${maquette.numero}`)) return;
      try {
        const lues = vers === maquette.numero ? await versions.notes(conversationId, vers) : await versions.annoter(conversationId, maquette.numero, { reporter: vers });
        offrir(conversationId, vers, lues);
      } catch (erreur) {
        notice(erreur.message);
      }
    },
    fermer() {
      champ.fermer(true);
      vue = null;
      couche.remove();
    },
  };
}
