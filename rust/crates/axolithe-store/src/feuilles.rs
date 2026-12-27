//! Les versions des feuilles de calcul d'une conversation (l'outil `worksheet` d'`axolithe-outils`) : ce que le modèle a écrit, et
//! ce que l'utilisateur y a changé.
//!
//! `history/<conversation>/feuilles/N.json` : la source de la feuille, et ses résultats tels qu'ils ont été montrés. Une vieille
//! version ne se recalcule donc jamais, même si le moteur change.
//!
//! Une version reste ouverte tant que le même auteur continue : tirer un nombre n'en fait pas trente. Un message envoyé, ou l'autre
//! qui intervient, la ferme pour toujours.

use std::fs;
use std::io;
use std::path::Path;
use std::sync::PoisonError;

use axolithe_core::fichiers::ecrire_entier;
use axolithe_core::{Code, Probleme};
use serde_json::{Value, json};

use crate::conversations::dossier_prive;
use crate::instants;
use crate::versions::{self, GARDE};

/// Le dossier des feuilles, dans celui de la conversation.
pub const DOSSIER: &str = "feuilles";
/// Une version, au plus : un tableau de 1 200 lignes et ses courbes en font dix fois moins.
const FICHE_MAX: usize = 4 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Auteur {
    Axolithe,
    Vous,
}

impl Auteur {
    pub fn nom(self) -> &'static str {
        match self {
            Auteur::Axolithe => "axolithe",
            Auteur::Vous => "vous",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Version {
    /// Son numéro dans la conversation, à partir de 1 : il la nomme partout.
    pub numero: u32,
    /// Son rang parmi celles du même titre : « v3 ».
    pub version: u32,
    pub titre: String,
    pub auteur: Auteur,
    /// L'utilisateur peut encore la changer sans en faire une autre, et le modèle ne la connaît pas.
    pub ouverte: bool,
    /// Le rang de la version à laquelle l'utilisateur est revenu en la faisant.
    pub revenue: Option<u32>,
    pub cree_le: String,
    /// Les lignes de la feuille, telles que le modèle les écrit.
    pub source: String,
    /// Ses résultats, tels que la page les montre.
    pub vue: Value,
}

impl Version {
    pub fn json(&self) -> Value {
        json!({
            "numero": self.numero,
            "version": self.version,
            "titre": self.titre,
            "auteur": self.auteur.nom(),
            "ouverte": self.ouverte,
            "revenue": self.revenue,
            "creeLe": self.cree_le,
            "source": self.source,
            "vue": self.vue,
        })
    }

    fn lire(valeur: &Value) -> Option<Version> {
        let nombre = |cle: &str| valeur.get(cle)?.as_u64().and_then(|n| u32::try_from(n).ok());
        let texte = |cle: &str| valeur.get(cle)?.as_str().map(str::to_string);
        Some(Version {
            numero: nombre("numero")?,
            version: nombre("version")?,
            titre: texte("titre")?,
            auteur: match texte("auteur")?.as_str() {
                "vous" => Auteur::Vous,
                _ => Auteur::Axolithe,
            },
            ouverte: valeur.get("ouverte") == Some(&Value::Bool(true)),
            revenue: nombre("revenue"),
            cree_le: texte("creeLe")?,
            source: texte("source")?,
            vue: valeur.get("vue")?.clone(),
        })
    }
}

/// Une feuille à garder.
#[derive(Debug, Clone)]
pub struct Neuve {
    pub titre: String,
    pub auteur: Auteur,
    pub source: String,
    pub vue: Value,
    /// Le rang de la version que l'utilisateur reprend.
    pub revenue: Option<u32>,
}

fn introuvable() -> Probleme {
    Probleme::new(Code::FeuilleIntrouvable)
}

/// Les versions des feuilles d'une conversation, dans l'ordre ; aucune quand elle n'en a pas.
pub fn liste(historique: &Path, conversation: &str) -> Result<Vec<Version>, Probleme> {
    let fiches = versions::fiches(&versions::dossier(historique, conversation, DOSSIER)?, FICHE_MAX)?;
    let mut toutes: Vec<Version> = fiches.iter().filter_map(Version::lire).collect();
    toutes.sort_by_key(|version| version.numero);
    Ok(toutes)
}

pub fn une(historique: &Path, conversation: &str, numero: u32) -> Result<Version, Probleme> {
    let toutes = liste(historique, conversation)?;
    toutes
        .into_iter()
        .find(|version| version.numero == numero)
        .ok_or_else(introuvable)
}

/// La dernière version de chaque feuille, celle qui a bougé en dernier d'abord.
pub fn dernieres(toutes: &[Version]) -> Vec<&Version> {
    let mut dernieres: Vec<&Version> = Vec::new();
    for version in toutes.iter().rev() {
        if !dernieres.iter().any(|autre| autre.titre == version.titre) {
            dernieres.push(version);
        }
    }
    dernieres
}

/// Celle d'avant, dans la même feuille.
pub fn precedente<'v>(toutes: &'v [Version], elle: &Version) -> Option<&'v Version> {
    avant(toutes, elle).next_back()
}

/// De quelle version l'utilisateur a fait `elle` : celle qu'il a reprise, ou la dernière que le modèle a écrite. Rien : le modèle a
/// écrit `elle`.
pub fn connue_du_modele<'v>(toutes: &'v [Version], elle: &Version) -> Option<&'v Version> {
    if elle.auteur == Auteur::Axolithe {
        return None;
    }
    match elle.revenue {
        Some(reprise) => avant(toutes, elle).find(|version| version.version == reprise),
        None => avant(toutes, elle).rfind(|version| version.auteur == Auteur::Axolithe),
    }
}

fn avant<'v>(toutes: &'v [Version], elle: &Version) -> impl DoubleEndedIterator<Item = &'v Version> {
    let (titre, numero) = (elle.titre.clone(), elle.numero);
    toutes
        .iter()
        .filter(move |version| version.titre == titre && version.numero < numero)
}

fn ecrire(dossier: &Path, version: &Version) -> Result<(), Probleme> {
    let octets = version.json().to_string();
    ecrire_entier(&dossier.join(format!("{}.json", version.numero)), octets.as_bytes()).map_err(Probleme::interne)
}

/// Garde `neuve`. À la place de `remplace` si c'est la dernière de cette feuille (les appels d'une même réponse n'en font qu'une), ou
/// de la version que l'utilisateur est en train de changer ; revenue à celle d'avant, sa version s'en va. Sinon, une de plus.
pub fn garder(historique: &Path, conversation: &str, neuve: Neuve, remplace: Option<u32>) -> Result<Version, Probleme> {
    let _seul = GARDE.lock().unwrap_or_else(PoisonError::into_inner);
    let dossier = versions::dossier(historique, conversation, DOSSIER)?;
    let toutes = liste(historique, conversation)?;
    let mut siennes: Vec<&Version> = toutes.iter().filter(|version| version.titre == neuve.titre).collect();
    let derniere = siennes.pop();
    if let Some(derniere) = derniere {
        if derniere.source == neuve.source && derniere.auteur == neuve.auteur {
            return Ok(derniere.clone());
        }
        let continue_la = neuve.auteur == derniere.auteur
            && (Some(derniere.numero) == remplace || neuve.auteur == Auteur::Vous && derniere.ouverte);
        if continue_la {
            if let Some(avant) = siennes.pop().filter(|avant| avant.source == neuve.source) {
                versions::retenir_le_dernier(&dossier, toutes.last().map_or(0, |version| version.numero))?;
                fs::remove_file(dossier.join(format!("{}.json", derniere.numero))).map_err(Probleme::interne)?;
                return Ok(avant.clone());
            }
            let changee = Version {
                source: neuve.source,
                vue: neuve.vue,
                revenue: neuve.revenue.or(derniere.revenue),
                ..derniere.clone()
            };
            ecrire(&dossier, &changee)?;
            return Ok(changee);
        }
        if derniere.ouverte {
            ecrire(
                &dossier,
                &Version {
                    ouverte: false,
                    ..derniere.clone()
                },
            )?;
        }
    }
    if let Some(parent) = dossier.parent() {
        dossier_prive(parent)?;
    }
    dossier_prive(&dossier)?;
    let version = Version {
        numero: versions::numero_suivant(&dossier, toutes.last().map_or(0, |version| version.numero)),
        version: derniere.map_or(0, |derniere| derniere.version) + 1,
        titre: neuve.titre,
        ouverte: neuve.auteur == Auteur::Vous,
        revenue: neuve.revenue,
        auteur: neuve.auteur,
        cree_le: instants::maintenant(),
        source: neuve.source,
        vue: neuve.vue,
    };
    ecrire(&dossier, &version)?;
    Ok(version)
}

/// Un message part : ce que l'utilisateur a changé est dit au modèle avec lui, et ne bouge plus.
pub fn fermer(historique: &Path, conversation: &str) -> Result<(), Probleme> {
    let _seul = GARDE.lock().unwrap_or_else(PoisonError::into_inner);
    let dossier = versions::dossier(historique, conversation, DOSSIER)?;
    for version in liste(historique, conversation)?
        .into_iter()
        .filter(|version| version.ouverte)
    {
        ecrire(
            &dossier,
            &Version {
                ouverte: false,
                ..version
            },
        )?;
    }
    Ok(())
}

/// Retire celles qu'Axolithe a gardées aux instants qui répondent à `entre` : leur réponse n'est plus là. Ce que l'utilisateur a
/// changé lui-même reste. Faux : un fichier est tenu, à reprendre plus tard.
pub(crate) fn oublier(historique: &Path, conversation: &str, entre: &dyn Fn(&str) -> bool) -> Result<bool, Probleme> {
    let _seul = GARDE.lock().unwrap_or_else(PoisonError::into_inner);
    let dossier = versions::dossier(historique, conversation, DOSSIER)?;
    let toutes = liste(historique, conversation)?;
    let partent: Vec<&Version> = toutes
        .iter()
        .filter(|version| version.auteur == Auteur::Axolithe && entre(&version.cree_le))
        .collect();
    if partent.is_empty() {
        return Ok(true);
    }
    versions::retenir_le_dernier(&dossier, toutes.last().map_or(0, |version| version.numero))?;
    let parti = |version: &&Version| match fs::remove_file(dossier.join(format!("{}.json", version.numero))) {
        Ok(()) => true,
        Err(erreur) => erreur.kind() == io::ErrorKind::NotFound,
    };
    // (Toutes essayées, même quand l'une est tenue.)
    Ok(partent.iter().filter(|version| parti(version)).count() == partent.len())
}

#[cfg(test)]
mod essais {
    use super::*;

    const ICI: &str = "11111111-1111-4111-8111-111111111111";

    struct Banc(tempfile::TempDir);

    impl Banc {
        fn new() -> Banc {
            Banc(tempfile::tempdir().unwrap())
        }

        fn garder(&self, titre: &str, auteur: Auteur, source: &str, remplace: Option<u32>) -> (u32, u32) {
            let neuve = Neuve {
                titre: titre.into(),
                auteur,
                source: source.into(),
                vue: json!({"dit": source}),
                revenue: None,
            };
            let version = garder(self.0.path(), ICI, neuve, remplace).unwrap();
            (version.numero, version.version)
        }

        fn toutes(&self) -> Vec<(u32, u32, String, &'static str, bool)> {
            let toutes = liste(self.0.path(), ICI).unwrap();
            toutes
                .into_iter()
                .map(|v| (v.numero, v.version, v.source, v.auteur.nom(), v.ouverte))
                .collect()
        }
    }

    #[test]
    fn vos_changements_d_affilee_font_une_seule_version() {
        let banc = Banc::new();
        assert_eq!(banc.garder("Poutre", Auteur::Axolithe, "q=12", None), (1, 1));
        assert_eq!(banc.garder("Poutre", Auteur::Vous, "q=13", None), (2, 2));
        assert_eq!(banc.garder("Poutre", Auteur::Vous, "q=15", None), (2, 2));
        assert_eq!(une(banc.0.path(), ICI, 2).unwrap().vue, json!({"dit": "q=15"}));
        // Revenue à celle d'Axolithe : plus rien n'est changé, votre version s'en va, et son numéro avec elle.
        assert_eq!(banc.garder("Poutre", Auteur::Vous, "q=12", None), (1, 1));
        assert_eq!(banc.toutes().len(), 1);
        assert_eq!(banc.garder("Poutre", Auteur::Vous, "q=18", None), (3, 2));
        // Un message part : elle ne bouge plus.
        fermer(banc.0.path(), ICI).unwrap();
        assert_eq!(banc.garder("Poutre", Auteur::Vous, "q=20", None), (4, 3));
        assert_eq!(
            banc.toutes(),
            [
                (1, 1, "q=12".into(), "axolithe", false),
                (3, 2, "q=18".into(), "vous", false),
                (4, 3, "q=20".into(), "vous", true)
            ]
        );
    }

    #[test]
    fn les_appels_d_une_reponse_font_une_version_et_l_autre_auteur_la_ferme() {
        let banc = Banc::new();
        let (premiere, _) = banc.garder("Poutre", Auteur::Axolithe, "a", None);
        assert_eq!(banc.garder("Poutre", Auteur::Axolithe, "b", Some(premiere)), (1, 1));
        assert_eq!(banc.garder("Poutre", Auteur::Vous, "c", None), (2, 2));
        // Pendant que le modèle écrivait, l'utilisateur a changé un nombre : la suite est une autre version.
        assert_eq!(banc.garder("Poutre", Auteur::Axolithe, "d", Some(premiere)), (3, 3));
        assert!(banc.toutes().iter().all(|(.., ouverte)| !ouverte));
        // Une autre feuille a ses propres rangs.
        assert_eq!(banc.garder("Prêt", Auteur::Axolithe, "p", None), (4, 1));
        let toutes = liste(banc.0.path(), ICI).unwrap();
        assert_eq!(dernieres(&toutes).iter().map(|v| v.numero).collect::<Vec<_>>(), [4, 3]);
        assert_eq!(banc.garder("Prêt", Auteur::Axolithe, "p", None), (4, 1), "rien de neuf");
    }

    #[test]
    fn revenir_a_une_version_en_fait_une_autre() {
        let banc = Banc::new();
        let ici = banc.0.path();
        let revenir = |numero: u32| {
            let voulue = une(ici, ICI, numero).unwrap();
            let neuve = Neuve {
                titre: voulue.titre,
                auteur: Auteur::Vous,
                source: voulue.source,
                vue: voulue.vue,
                revenue: Some(voulue.version),
            };
            garder(ici, ICI, neuve, None).unwrap()
        };
        banc.garder("Poutre", Auteur::Axolithe, "a", None);
        banc.garder("Poutre", Auteur::Axolithe, "b", None);
        let reprise = revenir(1);
        assert_eq!(
            (reprise.version, reprise.source.as_str(), reprise.revenue),
            (3, "a", Some(1))
        );
        let toutes = liste(ici, ICI).unwrap();
        assert_eq!(connue_du_modele(&toutes, &reprise).unwrap().numero, 1);
        assert_eq!(precedente(&toutes, &reprise).unwrap().numero, 2);
        // Un nombre changé ensuite la continue ; revenir à la dernière d'Axolithe ne laisse rien.
        assert_eq!(banc.garder("Poutre", Auteur::Vous, "a2", None), (3, 3));
        assert_eq!(une(ici, ICI, 3).unwrap().revenue, Some(1));
        assert_eq!(revenir(2).numero, 2);
        assert_eq!(banc.toutes().len(), 2);
        assert!(connue_du_modele(&toutes, &une(ici, ICI, 2).unwrap()).is_none());
    }

    #[test]
    fn elles_partent_avec_leur_reponse_sauf_les_votres() {
        let banc = Banc::new();
        banc.garder("Poutre", Auteur::Axolithe, "a", None);
        banc.garder("Poutre", Auteur::Vous, "b", None);
        assert!(oublier(banc.0.path(), ICI, &|_| true).unwrap());
        assert_eq!(banc.toutes().len(), 1);
        assert_eq!(
            banc.garder("Poutre", Auteur::Axolithe, "c", None).0,
            3,
            "un numéro ne ressert pas"
        );
        assert!(oublier(banc.0.path(), ICI, &|_| false).unwrap());
        assert_eq!(banc.toutes().len(), 2);
        crate::conversations::effacer_dossier(banc.0.path(), ICI);
        assert!(banc.toutes().is_empty());
    }

    #[test]
    fn un_identifiant_qui_n_en_est_pas_un_n_ouvre_aucun_dossier() {
        assert!(liste(Path::new("."), "../ailleurs").is_err());
        assert!(une(Path::new("."), ICI, 1).is_err());
    }
}
