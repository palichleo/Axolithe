//! Windows : la fenêtre de devant, ce que chaque programme demande à la carte (les compteurs du Gestionnaire des tâches),
//! et ce qu'il y tient (le noyau graphique). Le compteur de mémoire par programme, lui, ne se lit pas : il garde ce qui a
//! été rendu (5 324 Mio pour un programme qui en tenait 19, le 30/12).

use std::collections::HashMap;
use std::time::Duration;
use std::{mem, ptr};

use windows_sys::Wdk::Graphics::Direct3D::{
    D3DKMT_CLOSEADAPTER, D3DKMT_MEMORY_SEGMENT_GROUP_LOCAL, D3DKMT_OPENADAPTERFROMLUID, D3DKMT_QUERYADAPTERINFO,
    D3DKMT_QUERYVIDEOMEMORYINFO, D3DKMT_SEGMENTSIZEINFO, D3DKMTCloseAdapter, D3DKMTOpenAdapterFromLuid,
    D3DKMTQueryAdapterInfo, D3DKMTQueryVideoMemoryInfo, KMTQAITYPE_GETSEGMENTSIZE,
};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND, LUID, RECT};
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
use windows_sys::Win32::System::Performance::{
    PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER,
    PDH_HQUERY, PDH_MORE_DATA, PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhOpenQueryW,
};
use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_INFORMATION};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_STYLE, GetForegroundWindow, GetShellWindow, GetWindowLongW, GetWindowRect, GetWindowThreadProcessId, WS_CAPTION,
};

use super::Siens;
use super::regle::{Programme, Vue};

/// Un compteur d'usage se lit sur un temps : une seconde, comme le Gestionnaire des tâches.
const RELEVE: Duration = Duration::from_secs(1);

pub(super) fn regarder(siens: impl FnOnce() -> Siens) -> Vue {
    let Some(pid) = devant_en_plein_ecran() else {
        return Vue::Personne;
    };
    let siens = siens();
    if siens.tous.contains(&pid) {
        return Vue::Personne;
    }
    mesurer(pid, &siens).unwrap_or(Vue::Illisible)
}

fn processus(fenetre: HWND) -> u32 {
    let mut pid = 0;
    // SAFETY : `pid` reçoit un nombre ; une fenêtre nulle ou partie le laisse à zéro.
    unsafe { GetWindowThreadProcessId(fenetre, &mut pid) };
    pid
}

/// Le programme dont la fenêtre de devant couvre tout son écran, sans barre de titre ; jamais le bureau.
fn devant_en_plein_ecran() -> Option<u32> {
    // SAFETY : deux questions sans argument ; nul quand il n'y en a pas.
    let (fenetre, bureau) = unsafe { (GetForegroundWindow(), GetShellWindow()) };
    let pid = processus(fenetre);
    if pid == 0 || pid == processus(bureau) {
        return None;
    }
    let mut place = RECT::default();
    let mut ecran = MONITORINFO {
        cbSize: u32::try_from(mem::size_of::<MONITORINFO>()).ok()?,
        ..MONITORINFO::default()
    };
    // SAFETY : `place` et `ecran` (qui dit sa taille) vivent le temps des appels ; une fenêtre partie rend 0.
    let (lus, style) = unsafe {
        (
            GetWindowRect(fenetre, &mut place) != 0
                && GetMonitorInfoW(MonitorFromWindow(fenetre, MONITOR_DEFAULTTONEAREST), &mut ecran) != 0,
            GetWindowLongW(fenetre, GWL_STYLE).cast_unsigned(),
        )
    };
    let tout = ecran.rcMonitor;
    let couvre =
        place.left <= tout.left && place.top <= tout.top && place.right >= tout.right && place.bottom >= tout.bottom;
    (lus && couvre && style & WS_CAPTION != WS_CAPTION).then_some(pid)
}

/// Le nom d'un relevé : `pid_4242_luid_0x00000000_0x00014012_phys_0_eng_0_engtype_3D`.
#[derive(Debug, PartialEq, Eq)]
struct Nom<'a> {
    pid: Option<u32>,
    carte: (u32, u32),
    moteur: &'a str,
}

fn nom(dit: &str) -> Option<Nom<'_>> {
    let apres = |cle: &str| dit.split_once(cle).map(|(_, reste)| reste);
    let hexa = |mot: &str| u32::from_str_radix(mot.trim_start_matches("0x").trim_start_matches("0X"), 16).ok();
    let mut luid = apres("luid_")?.split('_');
    Some(Nom {
        pid: apres("pid_").and_then(|reste| reste.split('_').next()?.parse().ok()),
        carte: (hexa(luid.next()?)?, hexa(luid.next()?)?),
        moteur: apres("engtype_").unwrap_or_default(),
    })
}

fn mesurer(pid: u32, siens: &Siens) -> Option<Vue> {
    let compteurs = Compteurs::ouvrir()?;
    let usage = compteurs.ajouter("\\GPU Engine(*)\\Utilization Percentage")?;
    let prise = compteurs.ajouter("\\GPU Adapter Memory(*)\\Dedicated Usage")?;
    compteurs.relever()?;
    std::thread::sleep(RELEVE);
    compteurs.relever()?;

    let mut dessins: HashMap<(u32, u32), [f64; 2]> = HashMap::new();
    let mut decode = 0.0;
    for (dit, valeur) in compteurs.lire(usage)? {
        let Some(lu) = nom(&dit) else { continue };
        let sien = lu.pid == Some(pid);
        if lu.moteur.eq_ignore_ascii_case("3D") && !lu.pid.is_some_and(|p| siens.tous.contains(&p)) {
            dessins.entry(lu.carte).or_default()[usize::from(!sien)] += valeur;
        } else if sien && lu.moteur.eq_ignore_ascii_case("VideoDecode") {
            decode += valeur;
        }
    }
    // La carte où il dessine : à plusieurs, celle qui travaille le plus pour lui.
    let sa_carte = dessins.into_iter().max_by(|a, b| a.1[0].total_cmp(&b.1[0]));
    let Some((carte, [dessine, autres])) = sa_carte.filter(|(_, [dessine, _])| *dessine > 0.0) else {
        return Some(Vue::Programme(Programme {
            decode,
            ..Programme::default()
        }));
    };
    let prise: f64 = compteurs
        .lire(prise)?
        .iter()
        .filter(|(dit, _)| nom(dit).is_some_and(|lu| lu.carte == carte))
        .map(|(_, valeur)| valeur)
        .sum();
    let adaptateur = Adaptateur::ouvrir(carte)?;
    // (Un programme qui vient de finir ne tient plus rien.)
    let moteurs = siens.moteurs.iter();
    let moteurs = moteurs.map(|moteur| moteur.iter().filter_map(|pid| adaptateur.tenu(*pid)).sum());
    let moteurs = moteurs.collect();
    Some(Vue::Programme(Programme {
        dessine,
        autres,
        decode,
        tenu: adaptateur.tenu(pid)?,
        libre: adaptateur.totale()?.saturating_sub(prise as u64),
        moteurs,
    }))
}

/// Les compteurs de Windows, fermés avec elle.
struct Compteurs(PDH_HQUERY);

impl Drop for Compteurs {
    fn drop(&mut self) {
        // SAFETY : ouverte par PdhOpenQueryW, à nous seuls, fermée une fois.
        unsafe { PdhCloseQuery(self.0) };
    }
}

impl Compteurs {
    fn ouvrir() -> Option<Compteurs> {
        let mut question = ptr::null_mut();
        // SAFETY : `question` reçoit une poignée ; sans source, ce sont les compteurs de l'instant.
        (unsafe { PdhOpenQueryW(ptr::null(), 0, &mut question) } == 0).then_some(Compteurs(question))
    }

    /// Le nom anglais vaut dans toutes les langues de Windows.
    fn ajouter(&self, chemin: &str) -> Option<PDH_HCOUNTER> {
        let chemin: Vec<u16> = chemin.encode_utf16().chain([0]).collect();
        let mut compteur = ptr::null_mut();
        // SAFETY : un texte fini par zéro, vivant le temps de l'appel ; `compteur` reçoit une poignée tenue par la question.
        (unsafe { PdhAddEnglishCounterW(self.0, chemin.as_ptr(), 0, &mut compteur) } == 0).then_some(compteur)
    }

    fn relever(&self) -> Option<()> {
        // SAFETY : la question est ouverte.
        (unsafe { PdhCollectQueryData(self.0) } == 0).then_some(())
    }

    fn lire(&self, compteur: PDH_HCOUNTER) -> Option<Vec<(String, f64)>> {
        let (mut octets, mut combien) = (0, 0);
        // SAFETY : sans tampon, l'appel dit seulement la taille qu'il faut.
        let dit = unsafe {
            PdhGetFormattedCounterArrayW(compteur, PDH_FMT_DOUBLE, &mut octets, &mut combien, ptr::null_mut())
        };
        if dit != PDH_MORE_DATA {
            return (dit == 0).then(Vec::new);
        }
        let taille = mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        // (Les noms sont rangés derrière les valeurs, dans le même tampon, aligné pour elles.)
        let mut tampon = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); usize::try_from(octets).ok()?.div_ceil(taille)];
        // SAFETY : le tampon a au moins `octets` octets.
        let dit = unsafe {
            PdhGetFormattedCounterArrayW(compteur, PDH_FMT_DOUBLE, &mut octets, &mut combien, tampon.as_mut_ptr())
        };
        if dit != 0 {
            return None;
        }
        let lus = tampon
            .iter()
            .take(usize::try_from(combien).ok()?)
            .filter(|lu| matches!(lu.FmtValue.CStatus, PDH_CSTATUS_VALID_DATA | PDH_CSTATUS_NEW_DATA))
            .map(|lu| {
                // SAFETY : `szName` est un texte fini par zéro dans `tampon`, encore vivant ; la valeur a été demandée en
                // nombre à virgule.
                unsafe { (texte(lu.szName), lu.FmtValue.Anonymous.doubleValue) }
            })
            .collect();
        Some(lus)
    }
}

/// # Safety
/// `debut` est un texte UTF-16 fini par zéro.
unsafe fn texte(debut: *const u16) -> String {
    let mut long = 0;
    // SAFETY : lu jusqu'à son zéro, pas plus loin.
    unsafe {
        while *debut.add(long) != 0 {
            long += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(debut, long))
    }
}

/// Une carte vue par le noyau graphique, refermée avec elle. L'ouvrir ne lui demande aucun travail.
struct Adaptateur(u32);

impl Drop for Adaptateur {
    fn drop(&mut self) {
        // SAFETY : ouverte par D3DKMTOpenAdapterFromLuid, fermée une fois.
        unsafe { D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: self.0 }) };
    }
}

struct Poignee(HANDLE);

impl Drop for Poignee {
    fn drop(&mut self) {
        // SAFETY : ouverte par OpenProcess, à nous seuls, fermée une fois.
        unsafe { CloseHandle(self.0) };
    }
}

impl Adaptateur {
    fn ouvrir((haut, bas): (u32, u32)) -> Option<Adaptateur> {
        let mut demande = D3DKMT_OPENADAPTERFROMLUID {
            AdapterLuid: LUID {
                LowPart: bas,
                HighPart: haut.cast_signed(),
            },
            hAdapter: 0,
        };
        // SAFETY : `demande` vit le temps de l'appel, qui y écrit une poignée.
        (unsafe { D3DKMTOpenAdapterFromLuid(&mut demande) } == 0).then_some(Adaptateur(demande.hAdapter))
    }

    fn totale(&self) -> Option<u64> {
        let mut tailles = D3DKMT_SEGMENTSIZEINFO::default();
        let mut demande = D3DKMT_QUERYADAPTERINFO {
            hAdapter: self.0,
            Type: KMTQAITYPE_GETSEGMENTSIZE,
            pPrivateDriverData: ptr::from_mut(&mut tailles).cast(),
            PrivateDriverDataSize: u32::try_from(mem::size_of::<D3DKMT_SEGMENTSIZEINFO>()).ok()?,
        };
        // SAFETY : `tailles` est la structure que cette question attend, sa taille est dite.
        (unsafe { D3DKMTQueryAdapterInfo(&mut demande) } == 0).then_some(tailles.DedicatedVideoMemorySize)
    }

    /// Ce que ce programme tient de cette carte. Rien : Windows ne laisse pas regarder.
    fn tenu(&self, pid: u32) -> Option<u64> {
        // SAFETY : une question par numéro ; refusée, elle rend nul.
        let programme = unsafe { OpenProcess(PROCESS_QUERY_INFORMATION, 0, pid) };
        // (Une poignée nulle interrogerait Axolithe lui-même : zéro, et le programme passerait pour ne rien tenir.)
        if programme.is_null() {
            return None;
        }
        let programme = Poignee(programme);
        let mut demande = D3DKMT_QUERYVIDEOMEMORYINFO {
            hProcess: programme.0,
            hAdapter: self.0,
            MemorySegmentGroup: D3DKMT_MEMORY_SEGMENT_GROUP_LOCAL,
            ..D3DKMT_QUERYVIDEOMEMORYINFO::default()
        };
        // SAFETY : `demande` vit le temps de l'appel, ses deux poignées aussi.
        (unsafe { D3DKMTQueryVideoMemoryInfo(&mut demande) } == 0).then_some(demande.CurrentUsage)
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn le_nom_d_un_releve_se_lit() {
        let lu = nom("pid_4242_luid_0x00000001_0x00014012_phys_0_eng_3_engtype_VideoDecode").unwrap();
        assert_eq!((lu.pid, lu.carte, lu.moteur), (Some(4242), (1, 0x14012), "VideoDecode"));
        let lu = nom("luid_0x00000000_0x00016C62_phys_0").unwrap();
        assert_eq!((lu.pid, lu.carte, lu.moteur), (None, (0, 0x16c62), ""));
        assert_eq!(nom("_Total"), None);
    }

    /// Sur le vrai système : ce programme d'essai n'a pas de fenêtre et ne dessine rien, et les compteurs répondent, ou
    /// se disent illisibles (un Windows sans carte). Un programme qui n'existe pas n'est jamais pris pour nous.
    #[test]
    fn un_programme_qui_ne_dessine_pas_se_lit_ainsi() {
        let moi = mesurer(std::process::id(), &Siens::default());
        assert!(
            moi.as_ref()
                .is_none_or(|vue| *vue == Vue::Programme(Programme::default())),
            "{moi:?}"
        );
        assert_eq!(Adaptateur(0).tenu(u32::MAX), None);
    }
}
