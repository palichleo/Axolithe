/**
 * Les couleurs et les humeurs de la mascotte. Éveillée, les couleurs du logo : la tête ivoire, les carrés gris, et dans ses branchies les
 * couleurs du fond d'Axolithe. Endormie, elle s'éteint en métal noir, et une petite lumière respire au bout d'une rangée, comme le logo
 * en veille.
 */
export const EVEIL = {
  tete: ['#f8f3ea', '#e3dbce'],
  carres: ['#cfc9be', '#b0aa9f', '#8b867d'],
  branchies: [['#2fcbb0', '#38b4ea'], ['#3a9bf0', '#5a63f6'], ['#7a5cf6', '#c44fdd']],
  trait: '#141217',
  eclat: '#f8f3ea',
};
export const SOMMEIL = {
  tete: ['#3c3b3f', '#242328'],
  carres: ['#4d4b48', '#3c3b3c', '#302f32'],
  branchies: [['#4a4845', '#5d5a55'], ['#444240', '#56534f'], ['#3e3c3b', '#4e4b48']],
  trait: '#cfc9be',
  eclat: '#3c3b3f',
};

/**
 * `ferme` : les yeux deviennent des traits ; `arc` : vers le haut, elle sourit, vers le bas, elle dort. `oeil` : leur taille ; `rond` : sa
 * bouche s'arrondit. `bouche` : sa courbe. `leve` : de combien chaque branchie se lève. `penche` : la tête. `jour` : 0, elle s'éteint.
 * `saut` : l'élan qu'elle prend en y venant.
 */
export const HUMEURS = {
  calme: { ferme: 0, arc: 0, oeil: 1, rond: 0, bouche: [39.4, 12.6, 43.2, 16.6, 48.8, 16.6, 52.6, 12.6], leve: [0, 0, 0], penche: 0, jour: 1, saut: 0 },
  content: { ferme: 1, arc: -1, oeil: 1, rond: 0, bouche: [36.6, 11.2, 41.4, 20.4, 50.6, 20.4, 55.4, 11.2], leve: [-9, -8, -6], penche: 0, jour: 1, saut: -70 },
  curieux: { ferme: 0, arc: 0, oeil: 1.14, rond: 0, bouche: [41, 14.4, 44.4, 16.6, 49.4, 15.2, 52.4, 12], leve: [-14, 2, 9], penche: -9, jour: 1, saut: 0 },
  surpris: { ferme: 0, arc: 0, oeil: 1.34, rond: 1, bouche: [43.6, 15, 45, 15.6, 47, 15.6, 48.4, 15], leve: [-20, -13, -9], penche: 0, jour: 1, saut: -150 },
  endormi: { ferme: 1, arc: 1, oeil: 1, rond: 0, bouche: [42.4, 13.4, 44.8, 15, 47.2, 15, 49.6, 13.4], leve: [30, 20, 9], penche: 5, jour: 0, saut: 0 },
};
