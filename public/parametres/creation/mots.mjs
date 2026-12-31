/**
 * Les mots de la page « Création » : ce que chaque geste s'appelle, sur une carte, dans « Qui fait quoi » et en titre ; les quatre
 * genres ; ce qu'une licence permet. Aucun modèle n'est nommé ici.
 */

/** `mot`, court, sur la carte d'une famille ; `ligne`, dans « Qui fait quoi » ; `titre` et `dit`, pour une version dont la fiche ne dit rien. */
const GESTES = {
  image: { mot: 'Créer', ligne: 'Créer', titre: 'Créer une image', dit: 'D’après vos mots.' },
  with_text: {
    mot: 'Affiches',
    ligne: 'Affiches',
    titre: 'Écrire dans une image',
    dit: 'Une affiche, un titre, des mots lisibles.',
  },
  image_edit: { mot: 'Modifier', ligne: 'Modifier', titre: 'Modifier une image', dit: 'Dites ce qui change.' },
  video: { mot: 'Créer', ligne: 'Créer', titre: 'Créer une vidéo', dit: 'D’après vos mots.' },
  animate: { mot: 'Animer', ligne: 'Animer une image', titre: 'Animer une image', dit: 'Votre image se met à bouger.' },
  between: {
    mot: 'Animer',
    ligne: 'D’une image à l’autre',
    titre: 'D’une image à l’autre',
    dit: 'Commence sur une image, finit sur une autre.',
  },
  camera_move: {
    mot: 'Caméra',
    ligne: 'Choisir la caméra',
    titre: 'Choisir la caméra',
    dit: 'Votre image, et le mouvement que vous voulez.',
  },
  subjects: {
    mot: 'Sujets',
    ligne: 'Garder vos sujets',
    titre: 'Garder vos sujets',
    dit: 'Vos personnages, vos animaux ou vos objets.',
  },
  replace: {
    mot: 'Remplacer',
    ligne: 'Remplacer quelqu’un',
    titre: 'Remplacer quelqu’un',
    dit: 'Les mêmes gestes, un autre personnage.',
  },
  extend: { mot: 'Prolonger', ligne: 'Prolonger', titre: 'Prolonger une vidéo', dit: 'La suite, à partir de sa fin.' },
  camera: { mot: 'Angle', ligne: 'Changer d’angle', titre: 'Changer d’angle', dit: 'La même scène, vue d’ailleurs.' },
  upscale: { mot: 'Agrandir', ligne: 'Agrandir', titre: 'Agrandir', dit: 'Plus grand.' },
  interpolate: {
    mot: 'Rendre fluide',
    ligne: 'Rendre fluide',
    titre: 'Rendre fluide',
    dit: 'Il ajoute des images entre les images.',
  },
  music: { mot: 'Musique', ligne: 'Musique', titre: 'Composer une musique', dit: 'D’après vos mots.' },
  sound: { mot: 'Bruitages', ligne: 'Bruitages', titre: 'Faire un bruitage', dit: 'Ce que vous décrivez.' },
  voice: { mot: 'Voix', ligne: 'Voix', titre: 'Faire parler un personnage', dit: 'Il dit le texte que vous écrivez.' },
  object: { mot: 'Objet en 3D', ligne: 'Objet en 3D', titre: 'Créer un objet en 3D', dit: 'Depuis une photo.' },
};
/** L'ordre des gestes sur une carte. */
const ORDRE = Object.keys(GESTES);
export const rangDuGeste = id => (ORDRE.indexOf(id) + 1 || ORDRE.length + 1) - 1;
/** Les mots d'un geste ; un usage que la page ne connaît pas garde le nom que le serveur lui donne. */
export const motsDuGeste = (id, nom = id) => GESTES[id] ?? { mot: nom, ligne: nom, titre: nom, dit: '' };

/** Les genres de la page : leur nom, leur icône, et le média que rend un modèle. */
export const GENRES = [
  { id: 'image', nom: 'Image', icone: 'cree', media: 'image' },
  { id: 'video', nom: 'Vidéo', icone: 'film', media: 'video' },
  { id: 'sound', nom: 'Son', icone: 'son', media: 'audio' },
  { id: 'object', nom: '3D', icone: 'objet', media: 'object' },
];
export const genreDuMedia = media => GENRES.find(genre => genre.media === media)?.id ?? 'image';
/** Les genres où un usage a sa ligne, par le verbe qui le fait : « Agrandir » en a deux. */
const GENRES_DU_VERBE = {
  create_image: ['image'],
  create_audio: ['sound'],
  create_object: ['object'],
  upscale: ['image', 'video'],
};
export const genresDuVerbe = verbe => GENRES_DU_VERBE[verbe] ?? ['video'];

const LICENCES = { open: 'Libre', open_except_arms: 'Libre, sauf armée et armes', conditions: 'À conditions' };
/** Ce qu'une licence permet, en deux mots ; rien quand la fiche ne le dit pas. */
export const motDeLaLicence = licence => LICENCES[licence?.kind] ?? '';
