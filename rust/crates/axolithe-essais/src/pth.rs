//! Des fichiers `.pth` pour les essais, écrits comme `torch.save` (protocole 2) : aucun nombre, les seuls noms et tailles
//! des poids.

/// Un pickle en train de s'écrire.
pub struct Pickle(Vec<u8>);

impl Default for Pickle {
    fn default() -> Self {
        Pickle(vec![0x80, 2])
    }
}

impl Pickle {
    pub fn mettre(mut self, octets: &[u8]) -> Self {
        self.0.extend_from_slice(octets);
        self
    }

    pub fn texte(self, texte: &str) -> Self {
        let longueur = u32::try_from(texte.len()).unwrap_or(0).to_le_bytes();
        self.mettre(b"X").mettre(&longueur).mettre(texte.as_bytes())
    }

    fn entier(self, nombre: u32) -> Self {
        self.mettre(b"J").mettre(&nombre.to_le_bytes())
    }

    /// `_rebuild_tensor_v2(stockage, 0, forme, pas, False, OrderedDict())`.
    fn poids(self, forme: &[u32]) -> Self {
        let mut ecrit = self
            .mettre(b"ctorch._utils\n_rebuild_tensor_v2\n((")
            .texte("storage")
            .mettre(b"ctorch\nFloatStorage\n")
            .texte("0")
            .texte("cpu")
            .entier(forme.iter().product())
            .mettre(b"tQK\0(");
        for cote in forme {
            ecrit = ecrit.entier(*cote);
        }
        ecrit.mettre(b"t(tq\x01\x89ccollections\nOrderedDict\n)RtR")
    }

    /// Une table de ces poids.
    pub fn table(self, poids: &[(&str, &[u32])]) -> Self {
        let mut ecrit = self.mettre(b"ccollections\nOrderedDict\n)Rq\x02(");
        for (nom, forme) in poids {
            ecrit = ecrit.texte(nom).poids(forme);
        }
        ecrit.mettre(b"u")
    }

    pub fn fini(self) -> Vec<u8> {
        self.mettre(b".").0
    }
}

/// Le rangement d'avant PyTorch 1.6 : trois pickles (sa marque, sa version, l'ordinateur), les poids, puis leurs nombres.
pub fn d_avant(poids: &[u8]) -> Vec<u8> {
    let marque = Pickle::default()
        .mettre(b"\x8a\x0a\x6c\xfc\x9c\x46\xf9\x20\x6a\xa8\x50\x19")
        .fini();
    let version = Pickle::default().mettre(b"M\xe9\x03").fini();
    let ordinateur = Pickle::default()
        .mettre(b"}q\0(")
        .texte("little_endian")
        .mettre(b"\x88u")
        .fini();
    [&marque, &version, &ordinateur, poids, b"\x80\x02]q\0.nombres"].concat()
}

/// Un agrandisseur ESRGAN d'un bloc, sous les noms qu'il porte depuis Real-ESRGAN ou sous ses premiers (`anciens`).
pub fn agrandisseur(anciens: bool) -> Vec<u8> {
    let noms = if anciens {
        [
            "model.0",
            "model.1.sub.0.RDB1.conv1.0",
            "model.1.sub.1",
            "model.3",
            "model.6",
            "model.8",
            "model.10",
        ]
    } else {
        [
            "conv_first",
            "body.0.rdb1.conv1",
            "conv_body",
            "conv_up1",
            "conv_up2",
            "conv_hr",
            "conv_last",
        ]
    };
    let formes: [&[u32]; 7] = [
        &[8, 3, 3, 3],
        &[4, 8, 3, 3],
        &[8, 8, 3, 3],
        &[8, 8, 3, 3],
        &[8, 8, 3, 3],
        &[8, 8, 3, 3],
        &[3, 8, 3, 3],
    ];
    let noms = noms.map(|nom| format!("{nom}.weight"));
    let poids: Vec<(&str, &[u32])> = noms.iter().map(String::as_str).zip(formes).collect();
    d_avant(&Pickle::default().table(&poids).fini())
}
