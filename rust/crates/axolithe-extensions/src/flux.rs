//! Les événements d'un `text/event-stream`, un par un, aussi mal coupés qu'ils arrivent.

/// Ce qui est arrivé et pas encore rendu.
#[derive(Debug, Default)]
pub(crate) struct Evenements {
    /// Les octets d'une ligne pas finie.
    ligne: Vec<u8>,
    /// Les données de l'événement en cours.
    donnees: Vec<u8>,
    en_a: bool,
    /// La ligne d'avant finissait par `\r` : le `\n` qui suit est à elle.
    retour: bool,
}

impl Evenements {
    /// Ajoute `octets` ; les données des événements qu'ils finissent, dans l'ordre.
    pub fn ajouter(&mut self, octets: &[u8]) -> Vec<Vec<u8>> {
        let mut finis = Vec::new();
        for &octet in octets {
            let suite = std::mem::replace(&mut self.retour, octet == b'\r');
            match octet {
                b'\n' if suite => {}
                b'\n' | b'\r' => finis.extend(self.finir_la_ligne()),
                autre => self.ligne.push(autre),
            }
        }
        finis
    }

    /// La place que prend ce qui attend.
    pub fn poids(&self) -> usize {
        self.ligne.len() + self.donnees.len()
    }

    fn finir_la_ligne(&mut self) -> Option<Vec<u8>> {
        let ligne = std::mem::take(&mut self.ligne);
        if ligne.is_empty() {
            let donnees = std::mem::take(&mut self.donnees);
            return std::mem::take(&mut self.en_a).then_some(donnees);
        }
        // Le reste (`event:`, `id:`, `retry:`, un commentaire) ne dit rien dont on se serve.
        if let Some(valeur) = ligne.strip_prefix(b"data:") {
            if self.en_a {
                self.donnees.push(b'\n');
            }
            self.donnees
                .extend_from_slice(valeur.strip_prefix(b" ").unwrap_or(valeur));
            self.en_a = true;
        }
        None
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn un_flux_se_lit_de_meme_quelle_que_soit_sa_coupe() {
        let flux = ": bonjour\r\nevent: message\r\ndata: {\"é\":\r\ndata:1}\r\n\r\ndata: deux\n\nid: 4\n\ndata: trois\r\rdata: perdu\n";
        let attendus = ["{\"é\":\n1}", "deux", "trois"].map(|texte| texte.as_bytes().to_vec());
        for taille in [1, 2, 3, 7, flux.len()] {
            let mut evenements = Evenements::default();
            let lus: Vec<Vec<u8>> = flux
                .as_bytes()
                .chunks(taille)
                .flat_map(|morceau| evenements.ajouter(morceau))
                .collect();
            assert_eq!(lus, attendus, "par {taille}");
            assert_eq!(evenements.poids(), "perdu".len());
        }
    }
}
