/**
 * Paramètres › Application › Conversations : l'ancienne version que l'installation n'a pas reprise se retrouve quand on veut. Un
 * bouton ouvre le choix de son dossier, là où il est quand Axolithe le connaît ; la ligne dit ensuite ce qui est revenu. Rien de
 * l'ancien dossier ne change, et une seconde fois n'ajoute rien.
 */
import { avant } from '../ancien-nom.mjs';
import { eteindre, eteint } from '../composants/noeud.mjs';

const PARTIES = [
  ['conversations', 'conversation', 'conversations'],
  ['creations', 'création', 'créations'],
  ['references', 'référence', 'références'],
  ['bobines', 'bobine', 'bobines'],
];
const compte = (n, un, plusieurs) => `${n.toLocaleString('fr-FR')} ${n > 1 ? plusieurs : un}`;

/** Ce qui a été retrouvé, en une phrase. */
export function phrase(retrouve) {
  const dits = PARTIES.filter(([cle]) => retrouve[cle]).map(([cle, un, plusieurs]) => compte(retrouve[cle], un, plusieurs)),
    dernier = dits.pop(),
    illisibles = retrouve.illisibles ? ` ${compte(retrouve.illisibles, 'conversation illisible y reste', 'conversations illisibles y restent')}.` : '';
  if (!dernier) return 'Rien de plus à retrouver.' + illisibles;
  return `${dits.length ? dits.join(', ') + ' et ' : ''}${dernier} de plus.${illisibles}`;
}

/** `gardees` : les conversations sont conservées. `relire` : la page relit ses projets, ses conversations et ses Archives. */
export function setupAncien({ $, api, gardees, relire }) {
  const ligne = $('ancien'),
    dit = $('ancien-dit'),
    choisir = $('ancien-choisir'),
    nom = avant('Ancien Axolithe');
  let copie = false;
  $('ancien-nom').textContent = nom;
  ligne.dataset.settingsName = nom;
  ligne.dataset.settingsKeywords += ' ' + avant('axolithe');

  const peindre = () =>
    eteindre(choisir, copie ? 'Copie en cours' : gardees() ? '' : 'Activez d’abord « Conserver les conversations ».');

  choisir.onclick = async () => {
    if (eteint(choisir)) return;
    copie = true;
    peindre();
    try {
      const { dossier: connu } = await (await api('ancien')).json(),
        { path } = await (await api('files/choose', { kind: 'project', initialPath: connu ?? '' })).json();
      if (!path) return;
      dit.textContent = 'Copie en cours…';
      dit.textContent = phrase(await (await api('ancien', { dossier: path })).json());
      await relire();
    } catch (erreur) {
      dit.textContent = erreur.message;
    } finally {
      copie = false;
      peindre();
    }
  };
  return { peindre };
}
