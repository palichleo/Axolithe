/**
 * Les versions des maquettes de chaque conversation, telles que le serveur les donne (../versions.mjs), et ce
 * que les étapes de la conversation savent de chacune : l'écran où elle s'est ouverte, son état, l'appel où est son relevé.
 */
import { versionsGardees } from '../versions.mjs';
import { regarder } from './dessin.mjs';
import { releveDit } from './releve.mjs';

/** Son image à cette taille d'écran ; `sinon` : une autre fait l'affaire. */
export const imageDe = (version, { largeur, hauteur } = {}, sinon = false) =>
  version?.images?.[`${largeur}x${hauteur}`] ?? (sinon ? Object.values(version?.images ?? {})[0] : '') ?? '';

/** Deux chemins du même fichier. (Sous Windows, la casse ne compte pas.) */
const memeChemin = (a, b) => a === b || (/^(?:[a-z]:|\\\\)/i.test(a) && a.toLowerCase() === String(b).toLowerCase());
/** Les versions du fichier de `numero`, la plus récente d'abord, comme les prises. */
export function duMemeFichier(versions, numero) {
  const elle = versions.find(version => version.numero === numero);
  return elle ? versions.filter(({ chemin }) => memeChemin(chemin, elle.chemin)).reverse() : [];
}

export function versionsDesMaquettes({ api, voir = regarder }) {
  const { poser, adresse, avec, ...gardees } = versionsGardees({ api, nom: 'apercus' }),
    /** conversation → Map(numéro → `{ ecran, etat, erreur, appel, resultat, defauts }`). */
    notes = new Map(),
    /** Celles dont l'image se fait. */
    seDessinent = new Set(),
    { une } = gardees;
  const notesDe = conversation => {
    if (!notes.has(conversation)) notes.set(conversation, new Map());
    return notes.get(conversation);
  };
  const note = (conversation, numero) => notesDe(conversation).get(numero) ?? null;

  return {
    ...gardees,
    /** Celle-ci, avec son image à cet écran quand elle doit en avoir une. */
    avec: (conversation, numero, ecran = null) => avec(conversation, numero, version => !ecran || imageDe(version, ecran)),
    /** Fait son image à cet écran, quand elle n'en a pas : la page n'avait pas pu la voir, ou l'agent ne l'a pas montrée. */
    async illustrer(conversation, numero, ecran) {
      const cle = `${conversation}/${numero}`,
        version = une(conversation, numero) ?? (await avec(conversation, numero));
      if (!version || imageDe(version, ecran) || document.hidden || seDessinent.has(cle)) return;
      seDessinent.add(cle);
      try {
        const { image } = await voir({ nom: cle, adresse: version.adresse, ...ecran, demande: cle });
        if (image) await api(adresse(conversation, `/${numero}/image`), { largeur: ecran.largeur, hauteur: ecran.hauteur, image });
      } finally {
        seDessinent.delete(cle);
      }
    },
    noter: (conversation, numero, dite) => void notesDe(conversation).set(numero, { ...note(conversation, numero), ...dite }),
    note,
    /** Le fichier redevient cette version. Rend celle qui garde ce qu'il contenait, s'il le fallait. */
    async revenir(conversation, numero) {
      const { gardee, versions } = await (await api(adresse(conversation, `/${numero}/revenir`), {})).json();
      poser(conversation, versions);
      return gardee ? une(conversation, gardee) : null;
    },
    /** Ses retouches à la main (prises/maquette-retouche.mjs). Rend le numéro de la version de la séance, ou rien. */
    async retoucher(conversation, numero, corps) {
      const { seance, versions } = await (await api(adresse(conversation, `/${numero}/retoucher`), corps)).json();
      poser(conversation, versions);
      return seance;
    },
    /** Les notes posées sur une version : `{ nom, version, notes }`. */
    notes: async (conversation, numero) => (await api(adresse(conversation, `/${numero}/notes`))).json(),
    /** Un geste sur elles (routes/apercus/annoter.rs) ; rend la liste, et les versions se relisent. */
    async annoter(conversation, numero, corps) {
      const lues = await (await api(adresse(conversation, `/${numero}/notes`), corps)).json();
      await gardees.lire(conversation).catch(() => {});
      return lues;
    },
    code: async (conversation, numero) => (await (await api(adresse(conversation, `/${numero}/code`))).json()).code,
    ouvrirLeDossier: (conversation, numero) => api(adresse(conversation, `/${numero}/dossier`), {}),
    /** Son relevé en français, en lignes de journal (releve.mjs) ; rien quand la conversation n'en garde pas. */
    async releve(conversation, numero) {
      const sienne = note(conversation, numero);
      if (!sienne) return [];
      if (typeof sienne.resultat !== 'string' && sienne.appel)
        sienne.resultat = (await (await api(`history/${encodeURIComponent(conversation)}/appels/${encodeURIComponent(sienne.appel)}`)).json()).resultat;
      return typeof sienne.resultat === 'string' ? releveDit(sienne.resultat) : [];
    },
  };
}
