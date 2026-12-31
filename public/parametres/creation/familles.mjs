/**
 * Ce que la page « Création » montre, lu dans ce que le serveur dit : les modèles en grandes familles, et dans chacune une version
 * par chose à faire. Rien ici ne dessine, rien n'y nomme un modèle : une fiche de runner/families dit sa famille, ses mots et ses gestes
 * (`model.sheet`, `usages`) ; sans ces mots, ceux de ses gestes servent, et un modèle inconnu a sa carte comme les autres.
 */
import { partsOf } from '../../model-sections.mjs';
import { sceneDe } from '../../vivant/scenes/registre.mjs';
import { genreDuMedia, motDeLaLicence, motsDuGeste, rangDuGeste } from './mots.mjs';

/** La ligne du serveur qui tient un modèle (`models` de /api/generation) ; rien pour un workflow de l'utilisateur. */
export const ligneDe = (id, lignes) =>
  (lignes ?? []).find(ligne => (ligne.workflows ?? []).some(un => un.id === id)) ?? null;

const licenceDe = licence => (licence ? { ...licence, mot: motDeLaLicence(licence) } : null);
const premierePhrase = texte =>
  String(texte ?? '')
    .split(/(?<=[.!?])\s/)[0]
    .trim();

/**
 * Où en est une version, d'après ses morceaux (`partsOf`) :
 *   'la', elle sert ; 'autre', elle est là, son modèle en utilise une autre ; 'telecharge' ; 'absente', à télécharger ; 'impossible', pas sur
 *   cet ordinateur ; 'probleme', un fichier ne va pas. `raison` : ce qu'une bulle en dit.
 */
function etatDe(parts, record) {
  if (record?.ready === false && record.unavailableKind === 'hardware')
    return { etat: 'impossible', raison: record.unavailableReason || 'Indisponible sur cet ordinateur.' };
  const sert = parts.find(part => part.serves),
    enRoute = parts.find(part => part.state === 'downloading'),
    offre = parts.find(part => part.download);
  if (enRoute) return { etat: 'telecharge', raison: '' };
  if (sert && ['ready', 'off', 'waiting'].includes(sert.state))
    return { etat: 'la', raison: sert.state === 'waiting' ? sert.note : '', part: sert };
  const autre = parts.find(part => part.kind === 'other');
  if (autre) return { etat: 'autre', raison: autre.held, part: autre };
  if (offre) return { etat: 'absente', raison: '', offre: offre.download };
  if (sert?.state === 'unavailable') return { etat: 'impossible', raison: sert.note };
  const reste = sert ?? parts[0];
  return { etat: 'probleme', raison: reste?.held || reste?.note || record?.unavailableReason || 'Indisponible.' };
}

/** Sa clé pour le serveur (`/api/generation/storage`, le téléchargement) : le workflow qui s'en sert, ce qui la télécharge, ou son fichier. */
function cleDe({ part, offre }, parts, id) {
  if (offre) return offre.id;
  const une = part ?? parts.find(autre => autre.state === 'downloading') ?? parts[0];
  if (!une || une.serves) return id;
  return une.version ? `${id}/${une.version.file}` : (une.item?.download ?? id);
}

/** Les versions d'un modèle de cet ordinateur : une par chose à faire que sa fiche distingue (`names[].usages`), sinon une. */
function versionsDe(entree, { lignes, workflows, downloads, fiches, poids }) {
  const record = workflows?.find(un => un.id === entree.id) ?? null,
    fiche = fiches?.find(une => une.family === entree.family) ?? null,
    modele = fiche?.model ?? {},
    ligne = ligneDe(entree.id, lignes) ?? { name: entree.name, workflows: [{ id: entree.id, family: entree.family }] },
    parts = partsOf(
      { name: ligne.name, lines: [{ ...ligne, workflows: ligne.workflows.filter(un => un.id === entree.id) }] },
      workflows,
      downloads,
    ),
    distincts = (modele.names ?? []).filter(nom => nom.usages?.length),
    // (Ce que l'utilisateur a fait lui-même porte son nom à lui.)
    base =
      entree.builtin === false
        ? { title: entree.name, says: premierePhrase(entree.description), by: modele.name }
        : (modele.sheet ?? {}),
    nomDe = part => (part.version ?? part.item)?.name,
    groupes =
      distincts.length > 1
        ? distincts.map(nom => ({
            nom: nom.name,
            sheet: nom.sheet ?? {},
            usages: nom.usages,
            parts: parts.filter(part => nomDe(part) === nom.name),
          }))
        : [],
    ranges = new Set(groupes.flatMap(groupe => groupe.parts)),
    autres = parts.filter(part => !ranges.has(part)),
    pris = groupes.filter(groupe => groupe.parts.length);
  // Un fichier que la fiche ne reconnaît pas, et qui sert : le modèle fait tout ce que sa fiche dit.
  if (!pris.length || autres.some(part => part.serves))
    pris.push({ nom: '', sheet: base, usages: null, parts: autres });
  return pris.map(({ nom, sheet, usages, parts: siens }) => {
    const gestes = (sheet.gestures ?? usages ?? entree.gestures ?? entree.usages ?? []).toSorted(
        (a, b) => (b === sheet.front) - (a === sheet.front) || rangDuGeste(a) - rangDuGeste(b),
      ),
      mots = motsDuGeste(gestes[0], modele.name || entree.name),
      etat = etatDe(siens, record),
      cle = cleDe(etat, siens, entree.id),
      roles = Object.values(entree.uses?.create_object?.roles ?? {});
    return {
      id: [entree.id, nom].filter(Boolean).join(':'),
      cle,
      entree,
      record,
      parts: siens,
      famille: base.family ?? modele.section ?? modele.name ?? entree.name,
      rang: base.order ?? 0,
      devant: modele.sheet?.front ?? '',
      sur: modele.sheet?.about ?? '',
      titre: sheet.title ?? mots.titre,
      dit: sheet.says ?? mots.dit,
      par: sheet.by ?? [modele.name ?? entree.name, modele.version].filter(Boolean).join(' '),
      genre: genreDuMedia(entree.media),
      gestes: gestes.map(usage => ({
        usage,
        mot: motsDuGeste(usage).mot,
        scene: sceneDe(usage, { media: entree.media, vues: base.views ?? Math.max(1, ...roles) }),
      })),
      sonne: Boolean(fiche?.parameters?.audio) && gestes.includes('video'),
      pas: sheet.steps ?? record?.parameters?.steps?.value,
      licence: licenceDe(entree.license ?? modele.license),
      page: etat.offre?.offer.gated ? etat.offre.offer.page : '',
      poids: poids?.versions?.[cle] ?? null,
      ...etat,
    };
  });
}

/** La voix d'un personnage (`/api/voice`) : son modèle n'est pas un workflow, sa carte est la même. */
export const VOIX = 'voix';
function versionDeLaVoix(voix) {
  const { model } = voix,
    mots = motsDuGeste('voice'),
    etat =
      voix.job?.state === 'running'
        ? { etat: 'telecharge', raison: '' }
        : model.left > 0
          ? {
              etat: 'absente',
              raison: '',
              offre: { id: VOIX, offer: { left: model.left, bytes: model.bytes, files: [] } },
            }
          : voix.installed
            ? { etat: 'la', raison: '' }
            : { etat: 'probleme', raison: voix.reason };
  return {
    id: VOIX,
    cle: VOIX,
    voix,
    parts: [],
    famille: model.family || model.name,
    rang: 0,
    devant: '',
    sur: 'La voix d’un personnage.',
    titre: mots.titre,
    dit: mots.dit,
    par: [model.name, model.author].filter(Boolean).join(', de '),
    genre: 'sound',
    gestes: [{ usage: 'voice', mot: mots.mot, scene: sceneDe('voice') }],
    licence: licenceDe(model.license),
    page: '',
    poids: voix.storage ?? null,
    ...etat,
  };
}

export const estLa = version => version.etat === 'la' || version.etat === 'autre';
export const aConditions = famille => famille.versions.every(version => version.licence?.kind === 'conditions');
export const impossible = famille => famille.versions.every(version => version.etat === 'impossible');

/** Toutes les familles, dans l'ordre du serveur. `voix` : `/api/voice`, ou rien. */
export function famillesDe(capacites, contexte, voix = null) {
  const familles = new Map(),
    locales = (capacites?.models ?? []).filter(entree => entree.where === 'local'),
    rangs = new Map((contexte.lignes ?? []).flatMap(ligne => ligne.workflows ?? []).map((un, rang) => [un.id, rang])),
    rang = entree => rangs.get(entree.id) ?? rangs.size,
    versions = locales.toSorted((a, b) => rang(a) - rang(b)).flatMap(entree => versionsDe(entree, contexte));
  if (voix) versions.push(versionDeLaVoix(voix));
  for (const version of versions) {
    const famille = familles.get(version.famille) ?? { nom: version.famille, versions: [] };
    famille.versions.push(version);
    familles.set(version.famille, famille);
  }
  for (const famille of familles.values()) {
    famille.devant = famille.versions.find(version => version.devant)?.devant ?? '';
    famille.versions.sort((a, b) => a.rang - b.rang);
    famille.sur = famille.versions.find(version => version.sur)?.sur || famille.versions[0].dit;
    famille.licence = famille.versions[0].licence;
    // Une famille qui fait des vidéos avec leur son : la bande est sous toutes ses scènes.
    famille.son = famille.versions.some(version => version.sonne);
  }
  return [...familles.values()];
}

/** Celles d'un genre : ce qui est là, puis ce qui est libre, puis ce qui a des conditions ; en dernier, ce que cet ordinateur ne peut pas. */
export function duGenre(familles, genre) {
  const rang = famille => (impossible(famille) ? 9 : famille.versions.some(estLa) ? 0 : aConditions(famille) ? 2 : 1);
  return familles
    .filter(famille => famille.versions.some(version => version.genre === genre))
    .toSorted((a, b) => rang(a) - rang(b));
}

/** Les gestes d'une famille dans un genre, chacun une fois, celui qui la montre d'abord. */
export function gestesDe(famille, genre) {
  const vus = new Map();
  for (const version of famille.versions.filter(une => une.genre === genre))
    for (const geste of version.gestes) if (!vus.has(geste.scene)) vus.set(geste.scene, geste);
  const premier = geste => (geste.usage === famille.devant ? 0 : 1),
    tous = [...vus.values()].toSorted((a, b) => rangDuGeste(a.usage) - rangDuGeste(b.usage));
  // (Deux scènes pour un même geste : la plus précise, celle de la version que la fiche met devant, passe en premier.)
  const devant = famille.versions.find(version => version.devant)?.gestes.find(geste => geste.usage === famille.devant);
  return tous.toSorted((a, b) => (b.scene === devant?.scene) - (a.scene === devant?.scene) || premier(a) - premier(b));
}

/** Ce que coûte de l'ajouter : ce qui manque vraiment, les fichiers communs déjà là retirés. Ses fichiers tous là, le moteur seul. */
export const manqueDe = version => {
  const offre = version.offre?.offer;
  return offre ? (offre.left ?? offre.bytes ?? 0) || Number(offre.engine?.bytes) || 0 : 0;
};
