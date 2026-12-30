/**
 * Ce que l'utilisateur écrirait sans doute ensuite, en gris dans la saisie vide, avec la touche « Tab » qui le prend. Il vient
 * du modèle (POST /api/chat/proposition), après sa réponse, ou de ce qui est déjà prêt (« Et l’image 26 ? », motsPrets), qui
 * passe devant et fait oublier l'autre. Un calque sur la saisie (elle seule est lue : la proposition y est dite à part).
 */
import { HINT } from '../../prompt-examples.mjs';

/**
 * `prompt` : la saisie ; `calque`, `texte` : le calque sur elle et ses mots ; `dit` : ce qu'entend qui écoute la page ;
 * `motsPrets()` : les mots déjà prêts à l'écran, sinon null ; `permise()` : faux pendant une réponse, une création, la
 * dictée, la page cachée ; `marque()` : la conversation et le point où elle en est, pour qu'une proposition ne soit jamais
 * prise pour celle d'une autre .
 */
export function setupProposition({ prompt, calque, texte, dit, api, motsPrets, permise, marque, view = globalThis }) {
  const page = prompt.ownerDocument;
  // La proposition reçue ({ mots, marque }) et la demande en route.
  let recue = null,
    enRoute = null,
    montree = '';

  function lacher() {
    enRoute?.abort();
    enRoute = null;
  }
  /** Plus rien à proposer : ni la demande en route, ni ce qui est arrivé. */
  function oublier() {
    lacher();
    recue = null;
    rafraichir();
  }
  /** Ce qui est proposé à cet instant ; '' : rien. */
  function proposee() {
    if (prompt.value !== '' || !permise()) return '';
    const pret = motsPrets();
    if (pret) return pret;
    // Les mots de la saisie elle-même : ceux d'une question, de la dictée ou d'un exemple sont les leurs.
    return recue && recue.marque === marque() && prompt.placeholder === HINT ? recue.mots : '';
  }
  function rafraichir() {
    if (motsPrets()) {
      lacher();
      recue = null;
    } else if (!permise() || (enRoute && enRoute.au !== marque())) lacher();
    const mots = proposee();
    if (mots === montree) return;
    montree = mots;
    calque.hidden = !mots;
    texte.textContent = mots;
    prompt.classList.toggle('a-une-suite', Boolean(mots));
    dit.textContent = mots ? `Proposition : ${mots} Tab pour la prendre.` : '';
  }
  /** La réponse finie : demander ce que l'utilisateur écrirait après elle. */
  async function demander(message, reponse) {
    oublier();
    if (!message || !reponse || prompt.value !== '' || !permise() || motsPrets()) return;
    const demande = (enRoute = Object.assign(new AbortController(), { au: marque() }));
    try {
      const { proposition } = await (await api('chat/proposition', { message, reponse }, { signal: demande.signal })).json();
      if (demande !== enRoute) return;
      enRoute = null;
      if (proposition) recue = { mots: proposition, marque: demande.au };
      rafraichir();
    } catch {
      // Lâchée, ou le serveur parti : rien à proposer.
    }
  }
  /** Tab : les mots dans la saisie, le curseur à la fin. Les envoyer d'un coup se déciderait ici et nulle part ailleurs. */
  function prendre(mots) {
    prompt.value = mots;
    prompt.setSelectionRange?.(mots.length, mots.length);
    prompt.dispatchEvent(new view.Event('input', { bubbles: true }));
  }
  prompt.addEventListener('keydown', event => {
    if (event.defaultPrevented || event.isComposing || event.ctrlKey || event.altKey || event.metaKey) return;
    const mots = proposee();
    if (!mots) return;
    if (event.key === 'Tab' && !event.shiftKey) {
      event.preventDefault();
      prendre(mots);
    } else if (event.key === 'Escape' && !motsPrets()) {
      // Retirée pour de bon ; le petit chat ne se replie pas du même coup.
      event.preventDefault();
      event.stopPropagation();
      oublier();
    }
  });
  // La première lettre lâche la demande en route ; ce qui est arrivé revient quand tout est effacé.
  prompt.addEventListener('input', () => {
    if (prompt.value !== '') lacher();
    rafraichir();
  });
  if (view.MutationObserver)
    new view.MutationObserver(rafraichir).observe(prompt, { attributes: true, attributeFilter: ['placeholder'] });
  page.addEventListener('visibilitychange', rafraichir);
  return { demander, oublier, rafraichir };
}
