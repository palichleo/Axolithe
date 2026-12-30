/**
 * « S'arrêter à », pendant que la version apprend : ce qu'elle a gagné, ce qu'elle gagnerait ensuite, et le carré que l'on déplace. Laissée à
 * elle-même, elle s'arrête quand elle n'a presque plus rien à gagner.
 */
import { glissiere } from '../composants/glissiere.mjs';
import { noeud } from '../composants/noeud.mjs';
import { duree, gagnee } from './mots.mjs';
import { trait } from './trait.mjs';

const [LARGE, HAUT, AIR] = [100, 44, 4],
  /** Si près de là où elle s'arrête seule, une part du rail, c'est là. */
  AIMANT = 0.01,
  AIDE = 'Elle s’arrête seule à cet endroit. Déplacez-le quand vous voulez.';

/** `jusqua(pas)`, une promesse : elle s'arrêtera là ; null : quand elle n'aura presque plus rien à gagner. */
export function lArret(jusqua) {
  const aire = trait('path', { class: 'lab-aire' }),
    prevue = trait('path', { class: 'lab-trace prevue' }),
    vue = trait('path', { class: 'lab-trace vue' }),
    courbe = trait('svg', { class: 'lab-courbe', viewBox: `0 0 ${LARGE} ${HAUT}`, preserveAspectRatio: 'none', 'aria-hidden': 'true' }, aire, prevue, vue),
    ici = noeud('i', { classe: 'lab-ici', 'aria-hidden': 'true' }),
    seule = noeud('button', { classe: 'lab-cran', type: 'button', tabindex: -1, texte: 'presque plus rien à gagner', onclick: () => jusqua(null) }),
    tirer = glissiere({ nom: 'S’arrêter à', dit: null, grande: true, bouge: viser, garde: lacher }),
    valeur = noeud('b');
  let lecon,
    /** Le pas que l'on montre du doigt, tant que le carré n'est pas lâché. */
    vise = null;
  /** (Ce qui est déjà appris ne se défait pas.) */
  function viser(pas) {
    vise = pas === lecon.arret ? null : Math.max(lecon.pas, pas);
    dire();
  }
  /** Ramené là où elle s'arrête seule, le carré lui rend la main. */
  async function lacher(pas) {
    await jusqua(Math.abs(pas - lecon.seule) <= lecon.bout * AIMANT ? null : Math.max(lecon.pas, pas));
    vise = null;
    dire();
  }
  /** Où est ce pas sur le rail, de 0 à 1 ; et ce gain sur la courbe, du haut vers le bas. */
  const place = pas => pas / lecon.bout,
    hauteur = gagne => HAUT - ((HAUT - AIR) * gagne) / Math.max(...[...lecon.vus, ...lecon.prevus].map(([, un]) => un), Number.EPSILON),
    trace = points => points.map(([pas, gagne]) => `${(LARGE * place(pas)).toFixed(2)} ${hauteur(gagne).toFixed(1)}`).join('L'),
    poser = (element, pas) => (element.style.left = `calc(var(--lab-poignee) / 2 + (100% - var(--lab-poignee)) * ${place(pas).toFixed(4)})`);
  function dire() {
    const pas = vise ?? lecon.arret,
      gagne = lecon.a(pas),
      dit = [duree(pas * lecon.allure), lecon.prevus.length && gagne !== null && gagnee(gagne)].filter(Boolean).join(' · ');
    tirer.mettre(pas);
    tirer.saisie.setAttribute('aria-valuetext', dit);
    // (Avant le premier pas, personne ne sait ce que dure un autre.)
    valeur.textContent = lecon.allure ? dit : '';
    seule.classList.toggle('dessus', pas === lecon.seule);
  }
  return {
    element: noeud('div', { classe: 'lab-reglage arret' }, noeud('span', { texte: 'S’arrêter à', data: { tip: AIDE } }), noeud('div', { classe: 'lab-rail' }, courbe, ici, tirer, seule), valeur),
    montrer(neuve) {
      lecon = neuve;
      tirer.saisie.max = lecon.bout;
      dire();
      // La courbe vient quand assez est mesuré pour dire la suite.
      const { vus, prevus } = lecon,
        connue = prevus.length > 0,
        [dernier, gagne] = vus.at(-1);
      courbe.classList.toggle('connue', connue);
      ici.hidden = !connue;
      poser(seule, lecon.seule);
      if (!connue) return;
      const mesuree = trace(vus);
      vue.setAttribute('d', `M${mesuree}`);
      aire.setAttribute('d', `M0 ${HAUT}L${mesuree}L${(LARGE * place(dernier)).toFixed(2)} ${HAUT}Z`);
      prevue.setAttribute('d', `M${trace([vus.at(-1), ...prevus])}`);
      poser(ici, dernier);
      ici.style.bottom = `calc(var(--lab-sol) + var(--lab-courbe) * ${(1 - hauteur(gagne) / HAUT).toFixed(3)})`;
    },
  };
}
