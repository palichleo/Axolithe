/** Sans modèle, la zone où l'on en dépose un ; et le dépôt d'un fichier n'importe où sur la page. */
import { bouton } from '../composants/bouton.mjs';
import { noeud } from '../composants/noeud.mjs';

/** `choisir(ancre)` ouvre la liste des modèles. `python` : ce qu'il faut au Lab pour la première fois (preparation.mjs). */
export function leDepot(etat, choisir, python) {
  const titre = noeud('h3'),
    dit = noeud('p', { role: 'status' }),
    prendre = bouton({ mot: 'Choisir un modèle', action: () => choisir(prendre) }),
    // Un bloc de quinze carrés, ceux du logo : il en manque un, juste sous celui qui arrive. Refusé, le bloc est déjà plein.
    boite = noeud(
      'span',
      { classe: 'lab-boite', 'aria-hidden': 'true' },
      noeud('i', { classe: 'lab-tombe' }),
      ...Array.from({ length: 15 }, (_, i) => noeud('i', { classe: i === 2 ? 'lab-trou' : '' })),
    ),
    element = noeud('div', { classe: 'lab-depot' }, boite, titre, dit, prendre, python.gestes);
  let ouverte = null;
  return {
    element,
    montrer() {
      const { lecture, choix, refus, modele, aPreparer } = etat;
      element.hidden = Boolean(modele);
      prendre.hidden = Boolean(aPreparer);
      const dits = python.dire(Boolean(aPreparer));
      if (aPreparer) {
        [titre.textContent, dit.textContent] = dits;
        return;
      }
      element.classList.toggle('refus', Boolean(refus));
      titre.textContent = lecture ? `Axolithe étudie ${lecture}` : choix ? `Ce dossier contient ${choix.length} modèles` : (refus?.title ?? 'Déposez un modèle');
      dit.textContent = lecture ? 'La première fois prend quelques secondes.' : choix ? 'Choisissez celui à convertir.' : (refus?.said ?? 'Axolithe en fera la meilleure version pour votre carte.');
      // Plusieurs modèles dans ce dossier : la liste s'ouvre d'elle-même, une fois.
      const neuve = choix && choix !== ouverte;
      ouverte = choix;
      if (neuve) choisir(prendre);
    },
  };
}

/**
 * Un fichier ou un dossier lâché sur `page` : elle ne connaît que son nom et son poids. Un modèle que le serveur connaît se reconnaît ;
 * un autre se choisit par la fenêtre du système, par n'importe lequel de ses morceaux. Rien pendant une réduction.
 */
export function recevoir(page, etat, { prendre, unAutreFichier }) {
  let dedans = 0;
  const allumer = () => page.classList.toggle('dessus', dedans > 0 && !etat.reduit);
  page.addEventListener('dragenter', evenement => {
    evenement.preventDefault();
    dedans++;
    allumer();
  });
  page.addEventListener('dragover', evenement => evenement.preventDefault());
  page.addEventListener('dragleave', () => {
    dedans = Math.max(0, dedans - 1);
    allumer();
  });
  page.addEventListener('drop', evenement => {
    evenement.preventDefault();
    evenement.stopPropagation();
    dedans = 0;
    allumer();
    const [fichier] = evenement.dataTransfer?.files ?? [],
      entier = evenement.dataTransfer?.items?.[0]?.webkitGetAsEntry?.()?.isDirectory;
    if (!fichier || etat.reduit) return;
    if (!entier && !/\.(safetensors|gguf)$/i.test(fichier.name)) {
      const refus = { title: `${fichier.name} n’est pas un modèle`, said: 'Axolithe lit les fichiers .safetensors et .gguf.' };
      return void etat.changer(etat.modele ? { echec: `${refus.title}. ${refus.said}` } : { refus, choix: null });
    }
    const connu = etat.fichiers.find(un => (entier ? un.pieces && un.name === fichier.name : un.file === fichier.name && un.size === fichier.size));
    void (connu ? prendre(connu.path) : unAutreFichier());
  });
}
