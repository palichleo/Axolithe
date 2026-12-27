/** Une réponse dans une page d'essai, comme `assistantMessage` la pose (chat/fil/ecrire.mjs) : ses morceaux, puis sa ligne. */
import { noeud } from '../../public/composants/noeud.mjs';

/** Pose `trace` dans un article ; `mots` : ce que dit chaque morceau. */
export function poserLaReponse(trace, mots = ['']) {
  const article = noeud('article', { classe: 'message assistant' }, trace.ligne);
  article.trace = trace;
  /** Un morceau de plus, au-dessus de sa ligne. */
  function morceau(texte = '') {
    const vue = { article, trace, body: noeud('div', { classe: 'message-body', texte }), note: noeud('div', { classe: 'message-note' }), placer: bloc => trace.ligne.before(bloc) };
    trace.ligne.before(vue.body, vue.note);
    return vue;
  }
  return { article, morceau, vues: mots.map(morceau) };
}
/** Chaque élément de la trace ouverte, juste sous sa ligne, dans l'ordre où il se lit ; vide : elle est fermée. */
export const lignesDe = ({ ligne: { nextElementSibling: bloc } }) => (bloc?.classList.contains('trace') ? [...bloc.children] : []);
/** Ce que dit la ligne d'Axolithe : rien quand elle se tait ; ce qu'il fait, tant qu'il travaille ; sinon « fini ». */
export function dite(trace) {
  const { ligne } = trace,
    phrase = ligne.querySelector('.reflexion-phrase');
  if (ligne.hidden) return null;
  return phrase.hidden ? 'fini' : [phrase.querySelector('b').textContent, phrase.querySelector('.reflexion-objet').textContent];
}
