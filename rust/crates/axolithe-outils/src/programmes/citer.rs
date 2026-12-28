//! Un appel qui vise la sortie d'un programme encore en marche : la relire inchangée apprend quelque chose (la boucle ne le
//! compte pas parmi les réponses qui n'avancent plus).

use super::{Acces, garde};

impl Acces {
    /// Ces arguments d'un appel citent-ils la sortie d'un programme de cette conversation qui tourne encore ? Quel que soit
    /// l'outil (lire, chercher, une commande) : le fichier et l'état du programme le disent, pas un nom.
    pub(crate) fn cite_une_sortie_en_cours(&self, arguments: &str) -> bool {
        let comme_ecrit = |chemin: &str| {
            let chemin = chemin.replace('\\', "/");
            if cfg!(windows) { chemin.to_lowercase() } else { chemin }
        };
        let tournent = self.programmes.en_cours(Some(&self.conversation));
        let sorties: Vec<String> = tournent
            .iter()
            .filter(|un| garde(&un.lu).fin.is_none())
            .map(|un| comme_ecrit(&un.fichier.display().to_string()))
            .collect();
        let Ok(saisis) = crate::arguments::lire(arguments) else {
            return false;
        };
        saisis
            .values()
            .filter_map(|valeur| valeur.as_str())
            .map(comme_ecrit)
            .any(|dit| sorties.iter().any(|sortie| dit.contains(sortie.as_str())))
    }
}
