/** « Qui fait quoi » : un bloc par genre, une ligne par chose à faire, le modèle d'aujourd'hui ; plusieurs la savent : une liste pour choisir. */
import { ouvrirMenu } from '../../composants/menu.mjs';
import { icone, noeud } from '../../composants/noeud.mjs';
import { wholeWhenCut } from '../../help-tips.mjs';
import { quiFaitQuoi } from './usages.mjs';

function choixDe({ usage, genre, mot, pris, choisi, ici, modeles }, choisir) {
  if (!pris) return noeud('span', { classe: 'modeles-seul vide', texte: 'Aucun modèle' });
  const nom = noeud('span', { classe: 'coupe', texte: pris.nom });
  wholeWhenCut(nom);
  if (!ici || (modeles.length < 2 && !choisi)) return noeud('span', { classe: 'modeles-seul' }, nom);
  const bouton = noeud(
    'button',
    {
      type: 'button',
      classe: 'modeles-choix',
      'aria-haspopup': 'menu',
      'aria-expanded': 'false',
      'aria-label': `${mot} : ${pris.nom}`,
      data: { geste: `usage-${genre}-${usage}` },
    },
    nom,
    icone('chev', 'petite'),
  );
  bouton.onclick = () =>
    ouvrirMenu(
      bouton,
      [
        { mot: 'Axolithe choisit', choisi: !choisi, action: () => choisi && choisir(usage, null) },
        ...modeles.map(modele => ({
          mot: modele.nom,
          note: modele.prix,
          choisi: modele.id === choisi,
          bulle: modele.dit,
          eteint: modele.refus,
          action: () => choisir(usage, modele.id),
        })),
      ],
      { nom: mot },
    );
  return bouton;
}

export function dessinerQui({ capacites, familles, voix, choisir }) {
  const blocs = new Map(
    quiFaitQuoi(capacites, familles, voix).map(({ genre, nom, lignes }) => [
      genre,
      noeud(
        'section',
        { classe: 'settings-block' },
        noeud('h3', { texte: nom }),
        noeud(
          'div',
          { classe: 'mx-card' },
          ...lignes.map(ligne =>
            noeud(
              'div',
              { classe: 'modeles-ligne', data: { usage: ligne.usage } },
              noeud('span', {
                classe: 'modeles-ligne-mot',
                texte: ligne.mot,
                data: ligne.aLaMain ? { tip: 'Dans le Studio seulement : Axolithe ne le fait pas.' } : {},
              }),
              choixDe(ligne, choisir),
            ),
          ),
        ),
      ),
    ]),
  );
  // La vidéo, la plus longue, tient une colonne ; les trois autres, la seconde.
  return [
    noeud(
      'p',
      { classe: 'neuf modeles-sous' },
      noeud('span', { classe: 'modeles-sur', texte: 'Votre choix passe toujours avant celui d’Axolithe.' }),
    ),
    noeud(
      'div',
      { classe: 'neuf modeles-colonnes' },
      noeud('div', {}, blocs.get('video')),
      noeud('div', {}, blocs.get('image'), blocs.get('sound'), blocs.get('object')),
    ),
  ];
}
