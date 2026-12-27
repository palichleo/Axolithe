//! Ce que l'utilisateur a changé d'une version à l'autre : des nombres, et rien d'autre. Le modèle l'apprend, et ne l'écrase pas.

use crate::fautes::{Cle, Faute, Raison};
use crate::feuille::Feuille;
use crate::ligne::{Cellules, Contenu, Ligne};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changement {
    pub cle: Cle,
    /// La ligne, telle qu'elle est maintenant.
    pub ligne: String,
    /// Le nombre d'avant et celui d'après, sans unité ; ceux d'une colonne, séparés par des virgules.
    pub avant: String,
    pub apres: String,
    pub unite: String,
}

/// Les nombres d'une donnée, et leur unité, tels que le modèle les écrit.
fn nombres(ligne: &Ligne) -> Option<(String, String)> {
    if let Contenu::Donnee { chiffres, unite, .. } = &ligne.contenu {
        Some((chiffres.clone(), unite.ecrite.clone()))
    } else if let Contenu::Colonne {
        cellules: Cellules::Valeurs(valeurs),
        unite,
    } = &ligne.contenu
    {
        let tous: Vec<&str> = valeurs.iter().map(|(_, chiffres)| chiffres.as_str()).collect();
        Some((
            tous.join(", "),
            unite.as_ref().map(|unite| unite.ecrite.clone()).unwrap_or_default(),
        ))
    } else {
        None
    }
}

impl Feuille {
    /// Cette donnée a ici le nombre et l'unité qu'elle a dans `autre`.
    pub fn a_le_meme_nombre(&self, autre: &Feuille, cle: &Cle) -> bool {
        let sien = |feuille: &Feuille| feuille.ligne(cle).and_then(nombres);
        sien(self).is_some() && sien(self) == sien(autre)
    }

    /// Les données qui n'ont plus le nombre qu'elles avaient dans `avant`.
    pub fn changements(&self, avant: &Feuille) -> Vec<Changement> {
        let change = |ligne: &Ligne| {
            let (apres, unite) = nombres(ligne)?;
            let (ancien, _) = nombres(avant.ligne(&ligne.cle)?)?;
            (ancien != apres).then(|| Changement {
                cle: ligne.cle.clone(),
                ligne: ligne.source.clone(),
                avant: ancien,
                apres,
                unite,
            })
        };
        self.lignes().iter().filter_map(change).collect()
    }
}

impl Changement {
    /// `q from 12 to 15 kN/m`.
    pub fn au_modele(&self) -> String {
        format!("{} from {} to {} {}", self.cle, self.avant, self.apres, self.unite)
            .trim_end()
            .to_owned()
    }

    /// Les lignes du modèle lui redonnent un autre nombre que celui de l'utilisateur.
    pub fn ecrase_par(&self, lignes: &Feuille) -> Option<Faute> {
        let ligne = lignes.ligne(&self.cle)?;
        let (ecrit, _) = nombres(ligne)?;
        (ecrit != self.apres).then(|| Faute {
            cle: self.cle.clone(),
            ligne: ligne.source.clone(),
            raison: Raison::VientDeChanger(format!("{} {}", self.apres, self.unite).trim_end().to_owned()),
        })
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    fn feuille(texte: &str) -> Feuille {
        Feuille::default().avec(texte).0
    }

    #[test]
    fn dit_les_nombres_changes_et_les_defend() {
        let avant = feuille("q [kN/m] = 12 | Charge\nL [m] = 6\nM [kN.m] = q*L^2/8\ntable B: a, b\nB.x [€] = 800, 350");
        let apres =
            feuille("q [kN/m] = 15 | Charge\nL [m] = 6\nM [kN.m] = q*L^2/8\ntable B: a, b\nB.x [€] = 800, 400\nz = 3");
        let changes = apres.changements(&avant);
        let dits: Vec<String> = changes.iter().map(Changement::au_modele).collect();
        assert_eq!(dits, ["q from 12 to 15 kN/m", "B.x from 800, 350 to 800, 400 €"]);
        let faute = changes[0].ecrase_par(&feuille("q [kN/m] = 12 | Charge")).unwrap();
        assert_eq!(
            faute.au_modele(),
            "- q [kN/m] = 12: the user has just changed it to 15 kN/m. Keep their value, or ask them."
        );
        assert_eq!(changes[0].ecrase_par(&feuille("q [kN/m] = 15 | Charge répartie")), None);
        assert_eq!(changes[0].ecrase_par(&feuille("L [m] = 7")), None);
    }
}
