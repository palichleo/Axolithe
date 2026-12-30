//! Lancer une version et la voir répondre. Un antivirus tient souvent un programme neuf quelques secondes, ou l'arrête une fois :
//! elle se relance, de plus en plus tard, avant d'être tenue pour cassée. Vivante, elle a le temps qu'il lui faut : des années de
//! conversations se préparent en plusieurs minutes, et elle dit où elle en est (`en_attendant`). Seul son silence la condamne.

use std::fs;
use std::process::{Child, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::{Plan, detacher, dossier, noter_le_lance, port_libre};
use crate::disposition::{self, Disposition};
use crate::en_attendant::{Attendu, Dit, EnAttendant, annulee};
use crate::local::bootstrap;

/// L'attente avant chaque lancement, en secondes, pour un délai d'une minute ; un délai plus court les raccourcit d'autant.
const LANCEMENTS: [f64; 5] = [0.0, 1.0, 3.0, 8.0, 20.0];
/// Le code d'un serveur dont un autre programme a pris le port (`axolithe-app`, `lanceur::port`).
const PORT_PRIS: i32 = 3;

/// Pourquoi une version ne tourne pas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Echec {
    /// Le système refuse de lancer son programme, ou ne le trouve plus.
    Retenue(String),
    Arretee(String),
    Muette,
    Annulee,
}

impl Echec {
    /// Le mot que la page traduit (`why` de `update-status.json`).
    pub(super) fn mot(&self) -> &'static str {
        match self {
            Echec::Retenue(_) => "retenue",
            Echec::Arretee(_) => "arretee",
            Echec::Muette => "muette",
            Echec::Annulee => "annulee",
        }
    }

    pub(super) fn raison(&self, version: &str) -> String {
        match self {
            Echec::Retenue(raison) => raison.clone(),
            Echec::Arretee(code) => format!("la version {version} s’est arrêtée ({code})"),
            Echec::Muette => format!("la version {version} n’a pas répondu dans le temps donné"),
            Echec::Annulee => "annulée".into(),
        }
    }
}

/// Ce que la page lit tant que le lanceur a la main : il tient le port, et le rend à qui il lance.
pub(super) struct Ecran<'a> {
    plan: &'a Plan,
    dit: Dit,
    tenu: Option<EnAttendant>,
    /// Celle de la version à l'essai, quand ce lanceur l'a ouverte.
    pub(super) fenetre: Option<Child>,
}

impl<'a> Ecran<'a> {
    pub(super) fn new(plan: &'a Plan) -> Self {
        Ecran {
            plan,
            dit: Dit::default(),
            tenu: None,
            fenetre: None,
        }
    }

    pub(super) fn dire(&mut self, attendu: Attendu) {
        self.dit.dire(attendu);
        if self.tenu.is_none() {
            self.tenu = EnAttendant::ouvrir(self.plan.port, &self.plan.donnees, &self.dit);
        }
    }

    pub(super) fn rendre_le_port(&mut self) {
        self.tenu = None;
    }

    /// Elle tient le programme de la version qui s'en va, et relancerait son serveur.
    pub(super) fn fermer_la_fenetre(&mut self) {
        if let Some(mut fenetre) = self.fenetre.take() {
            let _ = fenetre.kill();
            let _ = fenetre.wait();
        }
    }

    /// Attend en le disant ; faux : annulé.
    fn patienter(&mut self, temps: Duration, quoi: &'static str) -> bool {
        let fin = Instant::now() + temps;
        while let Some(reste) = fin
            .checked_duration_since(Instant::now())
            .filter(|reste| !reste.is_zero())
        {
            self.dire(Attendu {
                dans: reste.as_secs() + 1,
                ..Attendu::de(quoi)
            });
            if annulee(&self.plan.donnees) {
                return false;
            }
            thread::sleep(reste.min(Duration::from_millis(200)));
        }
        !annulee(&self.plan.donnees)
    }
}

/// Lance `version` sur le port du plan ; elle doit répondre avec sa version et le jeton donné.
pub(super) fn lancer_et_confirmer(
    disposition: &Disposition,
    version: &str,
    ecran: &mut Ecran<'_>,
) -> Result<Child, Echec> {
    let mut plan = ecran.plan.clone();
    let mut dernier = Echec::Muette;
    for attente in LANCEMENTS {
        let attente = Duration::from_secs_f64(attente * plan.delai as f64 / 60.0);
        if !ecran.patienter(attente, dernier.mot()) {
            return Err(Echec::Annulee);
        }
        ecran.rendre_le_port();
        let jeton = uuid::Uuid::new_v4().to_string();
        let mut enfant = match lancer(&plan, disposition, version, &jeton) {
            Ok(enfant) => enfant,
            Err(raison) => {
                dernier = Echec::Retenue(raison);
                continue;
            }
        };
        noter_le_lance(&plan.donnees, enfant.id());
        match suivre(&mut enfant, &plan, version, &jeton) {
            Ok(()) => return Ok(enfant),
            Err(Echec::Arretee(code)) => {
                if enfant.wait().is_ok_and(|fin| fin.code() == Some(PORT_PRIS)) {
                    plan.port = port_libre(plan.port);
                }
                dernier = Echec::Arretee(code);
            }
            Err(echec) => {
                let _ = enfant.kill();
                let _ = enfant.wait();
                return Err(echec);
            }
        }
    }
    Err(dernier)
}

fn lancer(plan: &Plan, disposition: &Disposition, version: &str, jeton: &str) -> Result<Child, String> {
    let programme = disposition.programme_de(version);
    let journal = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dossier(&plan.donnees).join("relance.log"))
        .map_err(|e| e.to_string())?;
    let mut commande = std::process::Command::new(&programme);
    commande
        .arg("serve")
        .arg("--port")
        .arg(plan.port.to_string())
        .arg("--data-dir")
        .arg(&plan.donnees)
        .stdin(Stdio::null())
        .stdout(journal.try_clone().map_err(|e| e.to_string())?)
        .stderr(journal);
    disposition::donner(&mut commande, &programme, "AXOLITHE_MAJ_JETON", jeton);
    if plan.controle {
        commande.arg("--controle");
    }
    if let Some(configuration) = &plan.configuration {
        disposition::donner(&mut commande, &programme, "AXOLITHE_CONFIGURATION", configuration);
    }
    detacher(&mut commande);
    commande.spawn().map_err(|e| format!("{} : {e}", programme.display()))
}

/// Jusqu'à ce qu'elle réponde pour de bon. Le temps du plan se compte depuis son dernier signe de vie.
fn suivre(enfant: &mut Child, plan: &Plan, version: &str, jeton: &str) -> Result<(), Echec> {
    let (mut vu, mut signe) = (Instant::now(), Value::Null);
    while vu.elapsed() < Duration::from_secs(plan.delai) {
        if let Ok(Some(code)) = enfant.try_wait() {
            return Err(Echec::Arretee(code.to_string()));
        }
        if let Some(mut dit) = bootstrap(plan.port)
            && dit["version"].as_str() == Some(version)
            && ["updateNonce", "startingNonce"]
                .map(|nom| dit[nom].as_str())
                .contains(&Some(jeton))
        {
            if dit["updating"].as_bool() != Some(true) {
                return Ok(());
            }
            let nouveau = dit["update"].take();
            if nouveau != signe {
                (vu, signe) = (Instant::now(), nouveau);
            }
        }
        if annulee(&plan.donnees) {
            return Err(Echec::Annulee);
        }
        thread::sleep(Duration::from_millis(150));
    }
    Err(Echec::Muette)
}
