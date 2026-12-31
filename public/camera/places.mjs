/**
 * Où une caméra se tient autour du sujet, en mots : le côté, la hauteur, le plan. La seule table : la boule, la liste des angles
 * (camera.mjs), l'outil du modèle de chat et le serveur la lisent (axolithe-agent, places.rs : ce qui suit « = » reste du JSON).
 *
 * `id` : ce que l'outil et les fiches écrivent ; `name` : son nom sous la boule ; `said` : dans le nom d'un angle, '' quand
 * l'ordinaire ne se dit pas ; `words` : ce que lit un modèle d'images ; `at` : des degrés à droite du sujet, au-dessus de lui, ou combien
 * de fois la distance. `turn` : jusqu'où une image se remontre, en degrés (essayé le 22/12 : de dos, le modèle s'arrête au profil).
 */
export const PLACES = {
  "sides": [
    { "id": "front", "name": "Face", "said": "Face", "words": "front view", "at": 0 },
    { "id": "front_right", "name": "3/4 droit", "said": "3/4 droit", "words": "front-right quarter view", "at": 45 },
    { "id": "right", "name": "Profil droit", "said": "Profil droit", "words": "right side view", "at": 90 },
    { "id": "back_right", "name": "3/4 dos droit", "said": "3/4 dos droit", "words": "back-right quarter view", "at": 135 },
    { "id": "back", "name": "Dos", "said": "Dos", "words": "back view", "at": 180 },
    { "id": "back_left", "name": "3/4 dos gauche", "said": "3/4 dos gauche", "words": "back-left quarter view", "at": -135 },
    { "id": "left", "name": "Profil gauche", "said": "Profil gauche", "words": "left side view", "at": -90 },
    { "id": "front_left", "name": "3/4 gauche", "said": "3/4 gauche", "words": "front-left quarter view", "at": -45 }
  ],
  "heights": [
    { "id": "low", "name": "Contre-plongée", "said": "contre-plongée", "words": "low-angle shot", "at": -30 },
    { "id": "level", "name": "À hauteur", "said": "", "words": "eye-level shot", "at": 0 },
    { "id": "elevated", "name": "Plongée", "said": "plongée", "words": "elevated shot", "at": 30 },
    { "id": "high", "name": "De haut", "said": "plongée forte", "words": "high-angle shot", "at": 60 }
  ],
  "shots": [
    { "id": "close", "name": "Gros plan", "said": "gros plan", "words": "close-up", "at": 0.6 },
    { "id": "medium", "name": "Plan moyen", "said": "", "words": "medium shot", "at": 1 },
    { "id": "wide", "name": "Plan large", "said": "plan large", "words": "wide shot", "at": 1.6 }
  ],
  "turn": 90
};
