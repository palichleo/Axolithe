/**
 * La demande d'une création, au bout du fil : ce qu'Axolithe veut créer, avec quoi, et vos boutons. Une création payante
 * dit son prix, et le compte débité ; elle se demande toujours.
 */
import { noeud } from '../../composants/noeud.mjs';
import { tempsDeLaDemande } from '../../durees.mjs';
import { layoutCaption } from '../../layout-boxes.mjs';
import { blocDeDemande } from '../demandes/bloc.mjs';
import { angleDeLaDemande, bouleDeLaDemande } from './angle.mjs';
import { quoiDit } from './mots.mjs';
import { ligneDesReglages } from './reglages.mjs';
import { argumentsDe } from './serie.mjs';

/** Le mot de chaque création ; `plusieurs(n)` : quand il y en a plus d'une. */
const VERBES = {
  create_image: { une: 'Créer une image', plusieurs: n => `Créer ${n} images` },
  create_video: { une: 'Créer une vidéo', plusieurs: n => `Créer ${n} vidéos` },
  replace_character: { une: 'Créer une vidéo', plusieurs: n => `Créer ${n} vidéos` },
  create_audio: { une: 'Créer un son', plusieurs: n => `Créer ${n} sons` },
  create_object: { une: 'Créer un objet 3D', plusieurs: n => `Créer ${n} objets 3D` },
  extend_video: { une: 'Prolonger', plusieurs: n => `Prolonger ${n} fois` },
  refilm_video: { une: 'Changer d’angle', plusieurs: n => `Changer d’angle ${n} fois` },
  upscale: { une: 'Upscale', plusieurs: n => `${n} upscales` },
  interpolate: { une: 'Interpoler', plusieurs: n => `Interpoler ${n} fois` },
};
export const verbeDe = request => request.tool || request.call?.function?.name || 'create_image';
/** Combien il s'en fait d'un coup. */
export const nombreDe = request => request.series?.total ?? 1;
const MEDIAS = { create_video: 'video', replace_character: 'video', extend_video: 'video', refilm_video: 'video', interpolate: 'video', create_audio: 'audio', create_object: 'object' };
/** Ce qu'elle donne : `image`, `video`, `audio` ou `object`. */
export const mediaDe = request => request.cadre?.media ?? request.mediaType ?? MEDIAS[verbeDe(request)] ?? 'image';
/** « l’image », « les vidéos » : ce qui se crée, sur la ligne d'Axolithe. */
export const ceQuiSeCree = request => quoiDit(mediaDe(request), nombreDe(request));

/** « Créer 3 images » ; payante : « Créer une vidéo pour 0,42 $ ». */
export function titreDe(request) {
  // (Une image vue d'ailleurs se dit comme une vidéo.)
  const verbe = VERBES[bouleDeLaDemande(request) ? 'refilm_video' : verbeDe(request)] ?? VERBES.create_image,
    nombre = nombreDe(request),
    titre = nombre > 1 ? verbe.plusieurs(nombre) : verbe.une;
  return request.cloud ? `${titre} pour ${request.cloud.priceLabel}` : titre;
}
/** Ce qu'il faut savoir avant de répondre : pourquoi elle n'a pas pu partir, la question d'Axolithe, ce qu'il a adapté, ce que le compte paie. */
export const A_VERIFIER = 'Un réglage a changé depuis : vérifiez avant de créer.';
/** « 2 de vos images partent chez Runware. » : une création payante est faite ailleurs ; '' : rien ne part que vos mots. */
function envoiDit({ cloud, referenceCount: nombre = 0 }) {
  if (!cloud || !nombre) return '';
  return nombre > 1 ? `${nombre} de vos images partent chez ${cloud.accountName}.` : `Une de vos images part chez ${cloud.accountName}.`;
}
/**
 * La place d'une image qui part ; `adresse` promet la sienne (`URL.createObjectURL`), rendue dès l'image chargée. Une qui ne se lit
 * pas garde sa place, sa raison en bulle : elle est comptée, et « Créer » ne partirait pas sans elle.
 */
function vignette(adresse, nom) {
  const place = noeud('span', { classe: 'creation-part' });
  const perdue = raison => {
    place.classList.add('perdue');
    place.textContent = '?';
    place.dataset.tip = raison;
    for (const [trait, valeur] of [['role', 'img'], ['tabindex', '0'], ['aria-label', `${nom} : ${raison}`]]) place.setAttribute(trait, valeur);
  };
  void adresse.then(
    donnee => {
      const image = noeud('img', { alt: nom });
      image.onload = () => URL.revokeObjectURL(donnee);
      image.onerror = () => {
        URL.revokeObjectURL(donnee);
        perdue('Cette image ne s’affiche pas.');
      };
      image.src = donnee;
      place.append(image);
    },
    erreur => perdue(erreur?.message || 'Cette image ne se lit pas.'),
  );
  return place;
}
/** Ces images, telles qu'elles partiront ; `voir(rang)` promet l'adresse d'une. */
function imagesQuiPartent({ cloud, referenceCount: nombre = 0 }, voir) {
  if (!cloud || !nombre || !voir) return null;
  const vignettes = Array.from({ length: nombre }, (_, rang) => vignette(voir(rang), `Image ${rang + 1} sur ${nombre} qui part chez ${cloud.accountName}`));
  return noeud('div', { classe: 'creation-parts' }, ...vignettes);
}
function phraseDe(request) {
  const { question, notes = [], cloud, askedAgain, refus } = request;
  return [
    askedAgain && A_VERIFIER,
    refus,
    question,
    ...notes,
    envoiDit(request),
    cloud && `Débité sur votre compte ${cloud.accountName}.`,
    ...(cloud?.limits ?? []),
  ]
    .filter(Boolean)
    .join(' ');
}
/** L'image d'un personnage qu'Axolithe vient de faire, avant de le mettre dans la vidéo. `repondre('ok' | 'again' | 'cancel')`. */
export const demandeDuPersonnage = repondre =>
  blocDeDemande({
    nom: 'Ce personnage vous convient ?',
    titre: 'Ce personnage vous convient ?',
    boutons: [
      { mot: 'OK', sorte: 'oui', action: () => repondre('ok') },
      { mot: 'Autre image', action: () => repondre('again') },
      { mot: 'Annuler', sorte: 'doux', action: () => repondre('cancel') },
    ],
  });
const DIRECT = 'Crée celle-ci, et les prochaines sans demander. Se change dans Paramètres, à « Autorisations ».';

/**
 * Le texte qui sera créé, sous le titre : on n'accepte pas sans l'avoir lu. Deux lignes au plus, entier dans sa bulle ;
 * d'une série, le premier une seule fois (ce qui distingue les autres est dans leurs cadres), tous dans la bulle. Rien à
 * écrire (un Upscale) : rien.
 */
function texteDemande(request) {
  const { prompt, series } = argumentsDe(request.call),
    // (Avec des boîtes, sa légende : jamais le JSON que le modèle lit.)
    premier = String(layoutCaption(String(prompt ?? request.plan?.prompt ?? ''))).trim();
  if (!premier) return null;
  const tous = Array.isArray(series) && series.length ? [premier, ...series.map(layoutCaption)].map((texte, rang) => `${rang + 1}. ${texte}`).join('\n') : premier;
  return noeud('p', { classe: 'creation-texte', tabindex: '0', texte: premier, data: { tip: tous } });
}
/**
 * `gestes` : `{ creer, refuser, changer(change, cle), versStudio, direct, voir(rang) }` ; les trois derniers peuvent manquer. Rend le
 * bloc (demandes/bloc.mjs).
 */
export function demandeDeCreation(request, { creer, refuser, changer, versStudio = null, direct = null, voir = null }) {
  const nombre = nombreDe(request),
    { cloud } = request,
    creerMot = cloud ? `Créer · ${cloud.priceLabel}` : nombre > 1 ? `Créer les ${nombre}` : 'Créer',
    titre = titreDe(request),
    // Vue d'ailleurs, elle se montre : ni texte à lire, ni réglage à changer (le Studio tient sa taille).
    angle = angleDeLaDemande(request),
    texte = angle ?? texteDemande(request),
    parts = imagesQuiPartent(request, voir),
    reglages = !angle && request.choix?.length ? ligneDesReglages(request.choix, changer) : null;
  return blocDeDemande({
    nom: titre,
    titre,
    aCote: tempsDeLaDemande(request),
    phrase: phraseDe(request),
    corps: texte || parts ? noeud('div', {}, texte, parts, reglages) : reglages,
    boutons: [
      { mot: creerMot, sorte: 'oui', action: creer },
      { mot: 'Refuser', action: refuser },
      versStudio && { mot: 'Ouvrir dans le Studio', sorte: 'doux', action: versStudio },
      direct && {
        mot: 'Lancer directement',
        sorte: 'doux',
        classe: 'demande-discret',
        action: direct,
        bulle: DIRECT,
        eteint: cloud ? 'Une création payante se demande toujours.' : '',
      },
    ].filter(Boolean),
  });
}
