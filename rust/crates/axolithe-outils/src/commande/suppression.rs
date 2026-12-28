//! Une ligne de commande qui peut effacer des fichiers : la demande d'accord le dit. L'inverse de `lecture` : au
//! moindre doute, rien n'est dit, et l'accord se demande de toute façon. Un mot n'y compte que là où une commande
//! commence, jamais dans un texte entre guillemets, un commentaire ou un document en ligne (`<<FIN`, `@'…'@`).

use std::path::Path;

mod chemins;

/// Ce qui efface, sous tous les interprètes.
const EFFACENT: &[&str] = &["rm", "rmdir", "unlink", "shred", "rimraf"];
/// Ce qui efface sous PowerShell et `cmd` : la commande et ses alias.
const EFFACENT_WINDOWS: &[&str] = &["remove-item", "del", "erase", "rd", "ri"];
/// Ce qui lance la commande écrite après lui, et celles de ses options qui prennent une valeur.
const LANCENT: &[(&str, &[&str])] = &[
    ("sudo", &["-u", "-g"]),
    ("env", &["-u"]),
    ("xargs", &["-I", "-n", "-P", "-L", "-d", "-s", "-E", "-a"]),
    ("nice", &["-n"]),
    ("npx", &["-p"]),
    ("command", &[]),
    ("builtin", &[]),
    ("exec", &[]),
    ("nohup", &[]),
    ("time", &[]),
];
/// Les mots du shell devant une commande.
const DEVANT: &[&str] = &["do", "then", "else", "elif", "if", "while", "until", "!"];
/// Combien de fois une commande peut en lancer une autre par un texte (`bash -c "…"`).
const PROFONDEUR: u8 = 3;

/// `ligne` peut-elle effacer des fichiers ? `powershell` : l'interprète qui la lancera ; `dossier` : d'où elle partira, rien
/// quand il ne se lit pas avant l'accord.
pub fn peut_effacer(ligne: &str, powershell: bool, dossier: Option<&Path>) -> bool {
    efface(ligne, powershell, PROFONDEUR, dossier)
}

fn efface(ligne: &str, windows: bool, reste: u8, dossier: Option<&Path>) -> bool {
    reste > 0
        && commandes(ligne, windows).is_some_and(|commandes| {
            // Après un `cd`, les noms de la ligne se cherchent là où il mène.
            let mut ici = dossier.map(Path::to_owned);
            commandes.iter().any(|mots| {
                let mots: Vec<&str> = mots.iter().map(String::as_str).collect();
                if let ["cd", vers] = mots[..] {
                    ici = chemins::mene(ici.as_deref(), vers);
                }
                commande_efface(&mots, windows, reste, ici.as_deref())
            })
        })
}

/// Une commande seule : son nom, ses arguments.
fn commande_efface(mots: &[&str], windows: bool, reste: u8, dossier: Option<&Path>) -> bool {
    let Some((premier, args)) = mots.split_first() else {
        return false;
    };
    let nom = nom_du_programme(premier);
    let nom = nom.as_str();
    if DEVANT.contains(&nom) || affectation(premier) {
        return commande_efface(args, windows, reste, dossier);
    }
    if let Some((_, avec_valeur)) = LANCENT.iter().find(|(lance, _)| *lance == nom) {
        return commande_efface(apres_les_options(args, avec_valeur), windows, reste, dossier);
    }
    if EFFACENT.contains(&nom) || (windows && EFFACENT_WINDOWS.contains(&nom)) {
        return !(windows && sans_effet_sur_les_fichiers(args));
    }
    match nom {
        "git" => git_efface(args, dossier),
        "find" => args.iter().enumerate().any(|(rang, arg)| match *arg {
            "-delete" => true,
            "-exec" | "-execdir" | "-ok" | "-okdir" => commande_efface(&args[rang + 1..], windows, reste, dossier),
            _ => false,
        }),
        "robocopy" => args
            .iter()
            .any(|a| ["/mir", "/purge"].contains(&a.to_lowercase().as_str())),
        "rsync" => args.iter().any(|a| a.starts_with("--delete")),
        "bash" | "sh" | "zsh" => apres(args, |a| a.starts_with('-') && !a.starts_with("--") && a.ends_with('c'))
            .and_then(<[_]>::first)
            .is_some_and(|texte| efface(texte, false, reste - 1, dossier)),
        "powershell" | "pwsh" => apres(args, |a| ["-c", "-command"].contains(&a.to_lowercase().as_str()))
            .is_some_and(|texte| efface(&texte.join(" "), true, reste - 1, dossier)),
        "cmd" => apres(args, |a| ["/c", "//c", "/k"].contains(&a.to_lowercase().as_str()))
            .is_some_and(|texte| efface(&texte.join(" "), true, reste - 1, dossier)),
        _ => false,
    }
}

/// « C:\outils\RM.exe » : rm.
fn nom_du_programme(mot: &str) -> String {
    let nom = mot.rsplit(['/', '\\']).next().unwrap_or_default().to_lowercase();
    nom.strip_suffix(".exe").map(str::to_string).unwrap_or(nom)
}

/// `NOM=valeur`, devant une commande.
fn affectation(mot: &str) -> bool {
    mot.split_once('=').is_some_and(|(nom, _)| {
        nom.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            && nom.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

/// Ce qui suit les options, et les valeurs de celles qui en prennent une.
fn apres_les_options<'a, 'b>(mut args: &'a [&'b str], avec_valeur: &[&str]) -> &'a [&'b str] {
    while let Some((option, suite)) = args.split_first().filter(|(premier, _)| premier.starts_with('-')) {
        args = match avec_valeur.contains(option) {
            true => suite.get(1..).unwrap_or_default(),
            false => suite,
        };
    }
    args
}

/// Ce qui suit la première option voulue.
fn apres<'a, 'b>(args: &'a [&'b str], voulue: impl Fn(&str) -> bool) -> Option<&'a [&'b str]> {
    args.iter().position(|a| voulue(a)).map(|rang| &args[rang + 1..])
}

/// PowerShell : `-WhatIf` ne fait que dire, et `Env:`, `Variable:`… ne sont pas des fichiers.
fn sans_effet_sur_les_fichiers(args: &[&str]) -> bool {
    let mut cibles = args.iter().filter(|a| !a.starts_with('-')).peekable();
    let hors_du_disque = |cible: &&str| {
        let cible = cible.to_lowercase();
        ["env:", "variable:", "alias:", "function:"]
            .iter()
            .any(|lecteur| cible.starts_with(lecteur))
    };
    args.iter().any(|a| a.eq_ignore_ascii_case("-whatif")) || (cibles.peek().is_some() && cibles.all(hors_du_disque))
}

/// git retire ou remplace des fichiers du disque sans avoir gardé ce qu'ils contenaient : ceux qu'il ne suit pas, un travail pas
/// encore enregistré, une remise. Pas un essai à blanc, ni ce qui ne touche qu'à son index ou à ses branches.
fn git_efface(args: &[&str], dossier: Option<&Path>) -> bool {
    let suite = apres_les_options(args, &["-C", "-c"]);
    let Some((sous_commande, options)) = suite.split_first() else {
        return false;
    };
    // `git -C sous-dossier` : git tourne là.
    let ailleurs = args[..args.len() - suite.len()]
        .windows(2)
        .filter(|paire| paire[0] == "-C");
    let ici = ailleurs.fold(dossier.map(Path::to_owned), |ici, paire| {
        chemins::mene(ici.as_deref(), paire[1])
    });
    let chemins = options.iter().position(|a| *a == "--");
    let (options, apres) = options.split_at(chemins.unwrap_or(options.len()));
    // Une option entière, ou sa lettre, seule ou groupée.
    let dite = |entiere: &str, lettre: char| {
        options
            .iter()
            .any(|a| *a == entiere || (a.starts_with('-') && !a.starts_with("--") && a.contains(lettre)))
    };
    let nomme = |quoi: &[&str]| options.first().is_some_and(|premier| quoi.contains(premier));
    if dite("--dry-run", 'n') {
        return false;
    }
    match *sous_commande {
        "clean" => true,
        "rm" => !dite("--cached", '\0'),
        "reset" => dite("--hard", '\0'),
        "restore" => !dite("--staged", 'S') || dite("--worktree", 'W'),
        // Une branche se nomme seule. Des fichiers : après `--`, avec un second nom, ou un seul qui en désigne.
        "checkout" => {
            let mut noms = options.iter().filter(|a| !a.starts_with('-'));
            let une_branche = ["--orphan", "--track"].iter().any(|option| dite(option, 'b')) || dite("", 'B');
            let des_fichiers = noms.clone().count() > 1 || noms.any(|nom| chemins::en_designe(ici.as_deref(), nom));
            dite("--force", 'f') || apres.len() > 1 || (!une_branche && des_fichiers)
        }
        "switch" => dite("--discard-changes", 'f') || dite("--force", 'f'),
        "mv" => dite("--force", 'f'),
        "stash" => nomme(&["drop", "clear"]),
        "worktree" => nomme(&["remove"]),
        _ => false,
    }
}

/// Les commandes de la ligne, chacune en mots sans leurs guillemets ; rien quand un guillemet n'est pas fermé.
fn commandes(ligne: &str, windows: bool) -> Option<Vec<Vec<String>>> {
    Lecteur {
        c: ligne.chars().collect(),
        i: 0,
        windows,
        mot: None,
        commande: Some(Vec::new()),
        lues: Vec::new(),
        documents: Vec::new(),
    }
    .lire()
}

struct Lecteur {
    c: Vec<char>,
    i: usize,
    windows: bool,
    /// Le mot en cours ; rien entre deux mots.
    mot: Option<String>,
    /// La commande en cours ; rien où aucune ne peut commencer (après une parenthèse fermée, dans une liste).
    commande: Option<Vec<String>>,
    lues: Vec<Vec<String>>,
    /// Les documents en ligne annoncés (`<<FIN`), qui commencent à la ligne suivante.
    documents: Vec<String>,
}

impl Lecteur {
    fn lire(mut self) -> Option<Vec<Vec<String>>> {
        while let Some(&c) = self.c.get(self.i) {
            self.i += 1;
            let suivant = self.c.get(self.i).copied();
            match c {
                '@' if self.windows && self.mot.is_none() && matches!(suivant, Some('\'' | '"')) => {
                    self.texte_powershell(suivant?)?;
                }
                '\'' | '"' => self.guillemets(c)?,
                // Le caractère d'après ne compte plus ; en fin de ligne, la commande continue.
                '\\' if !self.windows => self.echappe(),
                '`' if self.windows => self.echappe(),
                '#' if self.mot.is_none() => self.jusqu_a_la_ligne(),
                ' ' | '\t' | '\r' => self.fin_du_mot(),
                '\n' => {
                    self.fin_de_la_commande(true);
                    self.passer_les_documents();
                }
                // `2>&1` : un flux, pas une commande.
                '&' if self.i > 1 && self.c[self.i - 2] == '>' => {}
                ';' | '|' | '&' | '`' => self.fin_de_la_commande(true),
                '<' if suivant == Some('<') && !self.windows => self.document(),
                '<' | '>' => {
                    self.fin_du_mot();
                    self.mot = Some(c.to_string());
                }
                // `$(…)` et un sous-shell lancent une commande ; après un nom, ce sont des arguments.
                '(' => {
                    let commande = self.mot.as_ref().is_none_or(|mot| mot.ends_with('$'));
                    self.fin_de_la_commande(commande);
                }
                ')' => self.fin_de_la_commande(false),
                '{' if self.windows && !self.mot.as_ref().is_some_and(|mot| mot.ends_with(['$', '@'])) => {
                    self.fin_de_la_commande(true);
                }
                '{' if self.mot.is_none() && suivant.is_none_or(char::is_whitespace) => self.fin_de_la_commande(true),
                '}' if self.windows || self.mot.is_none() => self.fin_de_la_commande(false),
                c => self.mot.get_or_insert_default().push(c),
            }
        }
        self.fin_de_la_commande(true);
        Some(self.lues)
    }

    fn fin_du_mot(&mut self) {
        if let (Some(mot), Some(commande)) = (self.mot.take(), &mut self.commande) {
            commande.push(mot);
        }
    }

    /// `suite` : une autre commande peut commencer ici.
    fn fin_de_la_commande(&mut self, suite: bool) {
        self.fin_du_mot();
        self.lues.extend(self.commande.take().filter(|mots| !mots.is_empty()));
        self.commande = suite.then(Vec::new);
    }

    /// Un texte entre guillemets, collé au mot en cours. Sous PowerShell, seul en tête, il n'est pas une commande.
    fn guillemets(&mut self, guillemet: char) -> Option<()> {
        if self.windows && self.mot.is_none() && self.commande.as_ref().is_some_and(Vec::is_empty) {
            self.commande = None;
        }
        let echappement = if self.windows { '`' } else { '\\' };
        let mot = self.mot.get_or_insert_default();
        loop {
            let c = *self.c.get(self.i)?;
            self.i += 1;
            if c == guillemet {
                return Some(());
            }
            if c == echappement && guillemet == '"' {
                mot.push(*self.c.get(self.i)?);
                self.i += 1;
            } else {
                mot.push(c);
            }
        }
    }

    fn echappe(&mut self) {
        if let Some(&c) = self.c.get(self.i) {
            self.i += 1;
            if !matches!(c, '\n' | '\r') {
                self.mot.get_or_insert_default().push(c);
            }
        }
    }

    fn jusqu_a_la_ligne(&mut self) {
        while self.c.get(self.i).is_some_and(|c| *c != '\n') {
            self.i += 1;
        }
    }

    /// `@'` … `'@` : un texte sur plusieurs lignes, fermé en début de ligne.
    fn texte_powershell(&mut self, guillemet: char) -> Option<()> {
        let fin = ['\n', guillemet, '@'];
        let longueur = self.c[self.i..].windows(3).position(|trois| trois == fin)?;
        self.i += longueur + 3;
        self.mot = Some(String::new());
        Some(())
    }

    /// `<<FIN` : ce qui suit la ligne est un texte, jusqu'à la ligne `FIN`. `<<<` n'en est pas un.
    fn document(&mut self) {
        self.fin_du_mot();
        self.i += 1;
        if self.c.get(self.i) == Some(&'<') {
            self.i += 1;
            return;
        }
        let debut = self.i;
        while self
            .c
            .get(self.i)
            .is_some_and(|c| !matches!(c, '\n' | ';' | '|' | '&' | '>' | ')') && !(c.is_whitespace() && self.i > debut))
        {
            self.i += 1;
        }
        let nom: String = self.c[debut..self.i].iter().collect();
        self.documents.push(
            nom.trim_start_matches('-')
                .replace(['\'', '"', '\\'], "")
                .trim()
                .to_string(),
        );
    }

    fn passer_les_documents(&mut self) {
        for fin in std::mem::take(&mut self.documents) {
            while self.i < self.c.len() {
                let debut = self.i;
                self.jusqu_a_la_ligne();
                let ligne: String = self.c[debut..self.i].iter().collect();
                self.i = (self.i + 1).min(self.c.len());
                if ligne.trim() == fin {
                    break;
                }
            }
        }
    }
}

#[cfg(test)]
mod essais;
