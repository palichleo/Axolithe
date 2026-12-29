/** La liste des modèles d'origine : ceux de cet ordinateur, ou ceux du dossier choisi, puis un autre fichier. */
import { ouvrirMenu } from '../composants/menu.mjs';
import { enGo } from './mots.mjs';

/** Son nom, avec sa version quand deux portent le même. */
const nomDans = (liste, un) => (un.version && liste.filter(autre => autre.name === un.name).length > 1 ? `${un.name} · ${un.version}` : un.name);

/** `prendre(chemin)`, `unAutreFichier()`. Sans aucun modèle connu, la fenêtre du système s'ouvre tout de suite. */
export function ouvrirLaListe(ancre, etat, { prendre, unAutreFichier }, { aligne = 'start', ecart } = {}) {
  const originaux = etat.choix ?? etat.fichiers.filter(un => un.method);
  if (!originaux.length) return void unAutreFichier();
  ouvrirMenu(
    ancre,
    [
      ...originaux.map(un => ({ mot: nomDans(originaux, un), note: enGo(un.bytes), bulle: un.file, choisi: un.path === etat.chemin, action: () => prendre(un.path) })),
      null,
      { mot: 'Un autre fichier…', action: unAutreFichier },
    ],
    { nom: 'Vos modèles d’origine', aligne, ecart },
  );
}
