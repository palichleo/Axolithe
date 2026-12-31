/** La page « Création » : une carte par famille du genre choisi, puis « Qui fait quoi ». */
import { icone, noeud } from '../../composants/noeud.mjs';
import { wholeWhenCut } from '../../help-tips.mjs';
import { resteAPreparer } from '../../missing-file.mjs';
import { sizeText } from '../../models-page.mjs';
import { duGenre, estLa, gestesDe, impossible, manqueDe } from './familles.mjs';
import { GENRES, rangDuGeste } from './mots.mjs';
import { choixDeLUtilisateur } from './usages.mjs';

/** Où en est une famille, en quelques mots. */
function etatDeLaFamille({ versions }) {
  const la = versions.filter(estLa).length,
    n = versions.length;
  if (versions.every(version => version.etat === 'impossible')) return 'Demande une carte NVIDIA';
  if (versions.some(version => version.etat === 'telecharge')) return 'Téléchargement';
  if (la) return n > 1 ? `${la} version${la > 1 ? 's' : ''} sur ${n}` : 'Sur cet ordinateur';
  if (n > 1) return `${n} versions`;
  if (resteAPreparer(versions[0].offre?.offer)) return 'À préparer';
  return versions[0].etat === 'absente' ? sizeText(manqueDe(versions[0])) : 'Indisponible';
}

export function dessinerListe({
  familles,
  genre,
  choisir,
  ouvrir,
  watermark,
  capacites,
  total,
  part,
  cartes,
  caches,
  remontrer,
}) {
  const onglets = noeud('div', {
    classe: 'neuf choix modeles-genres',
    role: 'radiogroup',
    'aria-label': 'Genre de création',
  });
  for (const un of GENRES)
    onglets.append(
      noeud(
        'button',
        {
          type: 'button',
          role: 'radio',
          id: 'modeles-genre-' + un.id,
          'aria-checked': String(un.id === genre),
          tabindex: un.id === genre ? 0 : -1,
          data: { geste: 'genre-' + un.id },
          onclick: () => choisir(un.id),
        },
        icone(un.icone),
        noeud('span', { texte: un.nom }),
      ),
    );
  onglets.onkeydown = evenement => {
    const pas = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[evenement.key];
    if (!pas) return;
    evenement.preventDefault();
    choisir(GENRES[(GENRES.findIndex(un => un.id === genre) + pas + GENRES.length) % GENRES.length].id, {
      focus: true,
    });
  };
  const tete = noeud(
    'div',
    { classe: 'neuf modeles-tete' },
    onglets,
    noeud('span', { classe: 'modeles-place', texte: total > 0 ? `${sizeText(total)} sur cet ordinateur` : '' }),
  );

  const grille = noeud('div', { classe: 'neuf modeles-cartes' });
  for (const famille of duGenre(familles, genre)) {
    const non = impossible(famille),
      gestes = gestesDe(famille, genre),
      siennes = famille.versions.filter(version => version.genre === genre),
      {
        carte,
        corps,
        mots,
        part: colorer,
      } = cartes.carte('famille ' + genre + ' ' + famille.nom, {
        gestes,
        son: famille.son,
        pas: siennes.find(version => version.pas)?.pas,
        muette: non,
        balise: 'button',
      }),
      noms = [
        ...new Set(gestes.toSorted((a, b) => rangDuGeste(a.usage) - rangDuGeste(b.usage)).map(geste => geste.mot)),
      ].map(mot => noeud('span', { texte: mot })),
      ligne = noeud('span', { classe: 'modeles-gestes' }, ...noms),
      etat = etatDeLaFamille(famille),
      la = famille.versions.some(estLa);
    corps.replaceChildren(
      noeud('span', { classe: 'modeles-nom', texte: famille.nom }),
      ligne,
      noeud(
        'span',
        { classe: 'modeles-pied' },
        noeud('span', { texte: famille.licence?.mot ?? '' }),
        noeud('b', { classe: la ? 'la' : null, texte: etat }),
      ),
    );
    wholeWhenCut(ligne, ligne, noms.map(nom => nom.textContent).join(' · '));
    mots(noms);
    colorer(Math.max(0, ...famille.versions.map(part)));
    carte.dataset.famille = famille.nom;
    carte.dataset.geste = 'famille-' + famille.nom;
    carte.setAttribute(
      'aria-label',
      [famille.nom, noms.map(nom => nom.textContent).join(', '), famille.licence?.mot, etat]
        .filter(Boolean)
        .join(' · '),
    );
    if (non) {
      carte.setAttribute('aria-disabled', 'true');
      carte.dataset.tip = famille.versions[0].raison;
    } else {
      carte.removeAttribute('aria-disabled');
      delete carte.dataset.tip;
    }
    carte.onclick = () => non || ouvrir(famille.nom);
    grille.append(carte);
  }
  if (!grille.children.length)
    grille.append(noeud('p', { classe: 'modeles-rien', texte: 'Aucun modèle de ce genre.' }));

  const siens = choixDeLUtilisateur(capacites),
    // (« data-settings-open » : la coquille des Paramètres ouvre la page, et y ramène.)
    porte = (page, mot, valeur) =>
      noeud(
        'button',
        { type: 'button', id: 'modeles-' + page, classe: 'modeles-porte', data: { geste: page, settingsOpen: page } },
        noeud('span', { classe: 'modeles-porte-mot', texte: mot }),
        noeud('span', { classe: 'modeles-porte-valeur', texte: valeur }),
        icone('droite', 'petite'),
      ),
    portes = noeud(
      'div',
      { classe: 'neuf modeles-portes' },
      porte('qui', 'Qui fait quoi', siens ? `${siens} choix à vous` : 'Axolithe choisit'),
    );
  // Le watermark ne concerne que les films : sa porte est sous « Vidéo ».
  if (genre === 'video') portes.append(porte('watermark', 'Watermark des films', watermark));
  const rien =
    caches > 0 &&
    noeud('button', {
      type: 'button',
      classe: 'neuf bouton doux native-unhide',
      data: { geste: 'remontrer' },
      texte: `Réafficher les modèles retirés (${caches})`,
      onclick: remontrer,
    });
  return [tete, grille, portes, rien].filter(Boolean);
}
