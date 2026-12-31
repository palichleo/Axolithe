//! Les LoRA de l'utilisateur, tels que la fiche d'une famille les prend (`loras`) : ce bloc suffit à les ouvrir.
//!
//! Une famille dont les étapes se font avec plusieurs modèles (`parts`) reçoit souvent un LoRA en plusieurs fichiers, un par
//! modèle, que leur nom distingue (`match`, une fois retiré ce qui n'en a que l'air : `ignore`). Ce sont les moitiés d'un
//! seul LoRA : une ligne, une force. Le moteur lit la même règle (runner/models/adapters/shared.py), pour donner chaque
//! fichier au sien.

use regex::Regex;
use serde_json::Value;

/// Cette famille prend les LoRA de l'utilisateur.
pub fn pris(manifeste: Option<&Value>) -> bool {
    manifeste
        .and_then(|m| m.get("loras")?.get("max")?.as_f64())
        .is_some_and(|max| max > 0.0)
}

/// Un modèle d'une famille qui en a plusieurs, et comment un fichier dit qu'il est pour lui.
struct Partie {
    nom: String,
    motif: Regex,
}

/// Les modèles d'une famille qui en a plusieurs.
pub struct Moities {
    parties: Vec<Partie>,
    ignore: Option<Regex>,
}

/// Une ligne de la liste : un fichier seul, ou les moitiés d'un même LoRA, dans l'ordre des modèles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ligne {
    pub fichiers: Vec<String>,
    /// Le nom commun à ses moitiés ; rien d'un fichier seul.
    pub nom: Option<String>,
    /// Le modèle du seul fichier trouvé, et ceux qui n'ont pas le leur : la moitié d'un LoRA sans l'autre.
    pub seule: Option<(String, String)>,
}

impl Moities {
    /// Rien d'une famille à un seul modèle, ou d'une fiche dont un motif ne se lit pas.
    pub fn de(manifeste: Option<&Value>) -> Option<Self> {
        let loras = manifeste?.get("loras")?;
        let parties = loras
            .get("parts")?
            .as_object()?
            .values()
            .map(|dite| {
                Some(Partie {
                    nom: dite.get("label")?.as_str()?.to_string(),
                    motif: Regex::new(dite.get("match")?.as_str()?).ok()?,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        let ignore = match loras.get("ignore").and_then(Value::as_str) {
            Some(motif) => Some(Regex::new(motif).ok()?),
            None => None,
        };
        (parties.len() > 1).then_some(Moities { parties, ignore })
    }

    /// Le modèle qu'un fichier nomme (son rang), et son nom sans cette marque, en deux morceaux ; rien quand il n'en nomme
    /// aucun, ou plusieurs.
    fn partie<'a>(&self, fichier: &'a str) -> Option<(usize, &'a str, &'a str)> {
        let debut = fichier.rfind(['/', '\\']).map_or(0, |rang| rang + 1);
        let fin = fichier.rfind('.').filter(|fin| *fin > debut).unwrap_or(fichier.len());
        // (Les minuscules et ce qui s'ignore gardent leur place : la marque se coupe dans le vrai nom.)
        let mut lu = fichier[debut..fin].to_ascii_lowercase();
        if let Some(ignore) = &self.ignore {
            lu = ignore
                .replace_all(&lu, |vu: &regex::Captures<'_>| " ".repeat(vu[0].len()))
                .into_owned();
        }
        let mut trouvees = self
            .parties
            .iter()
            .enumerate()
            .filter_map(|(rang, partie)| partie.motif.find(&lu).map(|vu| (rang, vu.range())));
        let (rang, marque) = trouvees.next()?;
        if trouvees.next().is_some() {
            return None;
        }
        Some((
            rang,
            &fichier[..debut + marque.start],
            &fichier[debut + marque.end..fin],
        ))
    }

    /// Les fichiers d'une liste, les moitiés d'un même LoRA réunies là où vient la première.
    pub fn lignes(&self, fichiers: &[String]) -> Vec<Ligne> {
        let lus: Vec<_> = fichiers.iter().map(|fichier| self.partie(fichier)).collect();
        let mut faites = vec![false; fichiers.len()];
        let mut lignes = Vec::new();
        for (rang, fichier) in fichiers.iter().enumerate() {
            if faites[rang] {
                continue;
            }
            let Some((partie, avant, apres)) = lus[rang] else {
                lignes.push(Ligne {
                    fichiers: vec![fichier.clone()],
                    nom: None,
                    seule: None,
                });
                continue;
            };
            let mut siens = vec![None; self.parties.len()];
            siens[partie] = Some(rang);
            for (autre, lu) in lus.iter().enumerate().skip(rang + 1) {
                if let Some((sa_partie, son_avant, son_apres)) = lu
                    && !faites[autre]
                    && siens[*sa_partie].is_none()
                    && son_avant.eq_ignore_ascii_case(avant)
                    && son_apres.eq_ignore_ascii_case(apres)
                {
                    siens[*sa_partie] = Some(autre);
                }
            }
            for sien in siens.iter().flatten() {
                faites[*sien] = true;
            }
            let noms = |presents: bool| {
                let nommees = self.parties.iter().zip(&siens);
                let noms: Vec<&str> = nommees
                    .filter(|(_, sien)| sien.is_some() == presents)
                    .map(|(partie, _)| partie.nom.as_str())
                    .collect();
                noms.join(", ")
            };
            let complete = siens.iter().all(Option::is_some);
            let base = avant.rfind(['/', '\\']).map_or(avant, |rang| &avant[rang + 1..]);
            lignes.push(Ligne {
                nom: complete.then(|| {
                    let morceaux = [base, apres].map(|m| m.trim_matches([' ', '_', '-', '.']));
                    morceaux
                        .into_iter()
                        .filter(|m| !m.is_empty())
                        .collect::<Vec<_>>()
                        .join("_")
                }),
                seule: (!complete).then(|| (noms(true), noms(false))),
                fichiers: siens.into_iter().flatten().map(|rang| fichiers[rang].clone()).collect(),
            });
        }
        lignes
    }

    /// Tous les fichiers du LoRA dont `nom` est l'un, d'après ceux des dossiers.
    pub fn fichiers_de(&self, nom: &str, fichiers: &[String]) -> Vec<String> {
        self.lignes(fichiers)
            .into_iter()
            .find(|ligne| ligne.fichiers.iter().any(|fichier| fichier == nom))
            .map_or_else(|| vec![nom.to_string()], |ligne| ligne.fichiers)
    }
}

#[cfg(test)]
mod essais;
