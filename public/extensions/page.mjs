/**
 * Les extensions et les skills dans les Paramètres : leurs deux lignes, et la page « Extensions », où l'utilisateur colle ce
 * qu'il ajoute. Rien ne se lance avant « Autoriser », qui dit au serveur l'empreinte de ce qui est montré. Le serveur rend la liste
 * à jour après chaque geste. Rien n'est lu tant que rien n'est montré. Ce qui rate se dit ici : les Paramètres couvrent l'avis de la
 * page.
 */
import { bouton, boutonIcone } from '../composants/bouton.mjs';
import { interrupteur } from '../composants/interrupteur.mjs';
import { noeud } from '../composants/noeud.mjs';
import { demander } from '../composants/question.mjs';
import { visible } from '../chat/demandes/mots.mjs';
import { clesDites, etatDit, extensionsDites, illisiblesDits, skillsDits } from './mots.mjs';

const PROMESSE = 'Rien ne se lance avant votre accord. Ses clés vont au coffre, sauf une clé écrite dans sa commande ou son adresse.';

export function extensionsDeLaPage(axolithe) {
  const { $, api, notice } = axolithe;
  const champ = $('extensions-texte'),
    ajouter = $('extensions-ajouter');
  let extensions = [],
    occupee = '',
    demande = 0;
  const raconter = (texte = '') => void ($('extensions-dit').textContent = texte || PROMESSE);
  raconter();
  const lire = async (route, corps) => (await api(route, corps)).json();

  function dire(lue) {
    extensions = lue.extensions;
    $('extensions-compte').textContent = extensionsDites(extensions);
    $('extensions-liste').replaceChildren(...extensions.map(carte));
  }
  /** Un geste : la liste qu'il rend prend la place de celle d'avant ; raté, celle-ci reste et l'erreur se dit. */
  async function faire(id, route, corps = {}) {
    const mienne = ++demande;
    occupee = id;
    raconter();
    dire({ extensions });
    try {
      const lue = await lire(route, corps);
      occupee = '';
      if (mienne === demande) dire(lue);
      return lue;
    } catch (erreur) {
      occupee = '';
      if (mienne === demande) dire({ extensions });
      raconter(erreur.message);
      return null;
    }
  }

  function carte(extension) {
    const { id, nom } = extension,
      route = geste => `extensions/${id}/${geste}`,
      eteint = occupee === id ? 'Un instant…' : '';
    const retirer = async () => {
      if (await demander(`Retirer « ${visible(nom)} » ?`, { mots: 'Ses clés et ses fichiers partent avec elle.', oui: 'Retirer' })) await faire(id, route('retirer'));
    };
    const cles = clesDites(extension);
    return noeud(
      'div',
      { classe: 'settings-card', data: { id } },
      noeud(
        'div',
        { classe: 'settings-row' },
        noeud('span', { classe: 'settings-row-name' }, visible(nom), noeud('small', { texte: occupee === id ? 'Elle démarre…' : visible(etatDit(extension)) })),
        extension.acceptee
          ? interrupteur({ nom: visible(nom), mis: extension.allumee, eteint, change: allumee => void faire(id, route('allumer'), { allumee }) })
          : bouton({ mot: 'Autoriser', eteint, action: () => faire(id, route('autoriser'), { empreinte: extension.empreinte }) }),
        extension.acceptee && extension.allumee && extension.erreur && bouton({ mot: 'Réessayer', eteint, action: () => faire(id, route('essayer')) }),
        boutonIcone({ icone: 'corb', nom: 'Retirer', eteint, action: retirer }),
      ),
      noeud('code', { classe: 'extension-lance', texte: visible(extension.lance ?? '') }),
      extension.dossier && noeud('p', { classe: 'extension-cles', texte: `Dans le dossier ${visible(extension.dossier)}` }),
      cles && noeud('p', { classe: 'extension-cles', texte: visible(cles) }),
    );
  }

  async function coller() {
    const texte = champ.value.trim();
    if (!texte) return champ.focus();
    const lue = await faire('', 'extensions/ajouter', { texte });
    if (!lue) return;
    // Il porte peut-être des clés : elles sont au coffre, il ne reste pas à l'écran.
    champ.value = '';
    if (lue.refusees) raconter(lue.refusees.map(({ nom, dit }) => `${visible(nom)} : ${dit}`).join(' '));
  }
  ajouter.onclick = () => void coller();
  $('skills-ouvrir').onclick = () => void lire('skills/ouvrir', {}).catch(erreur => notice(erreur.message));

  const extensionsUI = {
    /** L'onglet « Axolithe » (`''`) ou la page `extensions` est montré. */
    async montree(page) {
      if (page !== '' && page !== 'extensions') return;
      const mienne = ++demande;
      try {
        const [lue, skills] = await Promise.all([lire('extensions'), lire('skills')]);
        const dit = $('skills-compte');
        dit.textContent = skillsDits(skills);
        dit.dataset.tip = illisiblesDits(skills);
        if (mienne === demande) dire(lue);
      } catch (erreur) {
        notice(erreur.message);
      }
    },
  };
  return { extensionsUI };
}
