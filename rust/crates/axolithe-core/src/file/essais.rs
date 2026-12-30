use super::*;
use std::time::Duration;

fn carte(genre: Genre, numero: u32) -> Demande {
    Demande::new(genre, &[(Lieu::Carte(numero), Acces::Seul)], true)
}

async fn libre(file: &Arc<File>, demande: Demande) -> Result<Place, Refus> {
    file.prendre(demande, Politique::SiLibre).await
}

fn attendre(file: &Arc<File>, demande: Demande) -> tokio::task::JoinHandle<Result<Place, Refus>> {
    let file = file.clone();
    tokio::spawn(async move { file.prendre(demande, Politique::Attendre).await })
}

async fn bientot<T>(tache: tokio::task::JoinHandle<T>) -> T {
    tokio::time::timeout(axolithe_essais::AU_PLUS, tache)
        .await
        .expect("la tâche finit")
        .expect("sans panique")
}

async fn laisser_tourner() {
    tokio::time::sleep(Duration::from_millis(30)).await;
}

/// Un travail de fond s'arrête dès qu'un autre veut sa place : l'autre l'attend, même en `SiLibre`, et passe aussitôt.
#[tokio::test]
async fn un_travail_de_fond_laisse_sa_place() {
    for acces in [Acces::Seul, Acces::Parmi(1)] {
        let file = File::new();
        let chat = |genre| Demande::new(genre, &[(Lieu::ModeleChat, acces)], true);
        let fond = || chat(Genre::LectureFichiers).de_rang(Rang::Fond);
        let tenu = libre(&file, fond()).await.unwrap();
        // Un autre travail de fond ne le chasse pas ; ce qui ne le gêne pas non plus.
        let refus = libre(&file, fond()).await.unwrap_err();
        assert_eq!(
            refus,
            Refus::Occupe {
                par: Genre::LectureFichiers
            }
        );
        let ailleurs = libre(&file, carte(Genre::Creation, 0)).await.unwrap();
        assert!(!tenu.annulation().est_annulee());
        let voulue = chat(Genre::ReponseChat);
        let reponse = tokio::spawn({
            let file = file.clone();
            async move { libre(&file, voulue).await }
        });
        bientot(tokio::spawn({
            let arret = tenu.annulation().clone();
            async move { arret.annulee().await }
        }))
        .await;
        assert!(!reponse.is_finished());
        // Rendue, elle est à l'autre : le fond, qui la redemande, la voit prise, et n'arrête personne.
        drop(tenu);
        let reponse = bientot(reponse).await.unwrap();
        let refus = libre(&file, fond()).await.unwrap_err();
        assert_eq!(
            refus,
            Refus::Occupe {
                par: Genre::ReponseChat
            }
        );
        assert!(!reponse.annulation().est_annulee());
        drop((reponse, ailleurs));
        // L'arrêt de l'application aussi le fait céder.
        let tenu = libre(&file, fond()).await.unwrap();
        let arret = attendre(
            &file,
            Demande::new(Genre::Arret, &[(Lieu::Application, Acces::Seul)], false),
        );
        tenu.annulation().annulee().await;
        drop(tenu);
        bientot(arret).await.unwrap();
    }
}

/// Il laisse aussi sa place à qui attend d'abord un autre travail : sinon, celui-là attendrait ensuite toute sa fin.
#[tokio::test]
async fn un_travail_de_fond_laisse_sa_place_a_qui_attend_aussi_un_autre() {
    let file = File::new();
    let reponse = libre(&file, case(2)).await.unwrap();
    let fond = libre(&file, au_rang(2, Rang::Fond)).await.unwrap();
    let changer = || Demande::new(Genre::ChargementModeleChat, &[(Lieu::ModeleChat, Acces::Seul)], false);
    // Refusé, il ne prendra pas la place : le travail de fond continue.
    libre(&file, changer()).await.unwrap_err();
    assert!(!fond.annulation().est_annulee());
    let changer = attendre(&file, changer());
    laisser_tourner().await;
    assert!(fond.annulation().est_annulee());
    drop((reponse, fond));
    bientot(changer).await.unwrap();
}

#[tokio::test]
async fn une_carte_tenue_seule_refuse_un_second_travail() {
    let file = File::new();
    let creation = libre(&file, carte(Genre::Creation, 0)).await.unwrap();
    assert_eq!(
        libre(&file, carte(Genre::Dictee, 0)).await.unwrap_err(),
        Refus::Occupe { par: Genre::Creation }
    );
    // Une autre carte est libre.
    assert!(libre(&file, carte(Genre::Dictee, 1)).await.is_ok());
    drop(creation);
    assert!(libre(&file, carte(Genre::Dictee, 0)).await.is_ok());
}

/// Une réponse d'un modèle qui accepte `n` réponses à la fois.
fn case(n: u16) -> Demande {
    Demande::new(Genre::ReponseChat, &[(Lieu::ModeleChat, Acces::Parmi(n))], true)
}

#[tokio::test]
async fn deux_reponses_sur_deux_cases_tournent_ensemble_et_la_troisieme_attend() {
    let file = File::new();
    let une = libre(&file, case(2)).await.unwrap();
    let deux = libre(&file, case(2)).await.unwrap();
    assert_eq!(
        libre(&file, case(2)).await.unwrap_err(),
        Refus::Occupe {
            par: Genre::ReponseChat
        }
    );
    let troisieme = attendre(&file, case(2));
    laisser_tourner().await;
    assert!(!troisieme.is_finished());
    drop(une);
    let troisieme = bientot(troisieme).await.unwrap();
    assert_eq!(file.vue().len(), 2);
    drop((deux, troisieme));
    assert!(file.vue().is_empty());
}

#[tokio::test]
async fn une_seule_case_garde_l_ordre_d_aujourd_hui() {
    let file = File::new();
    let une = libre(&file, case(1)).await.unwrap();
    let seconde = attendre(&file, case(1));
    let troisieme = attendre(&file, case(1));
    laisser_tourner().await;
    assert!(!seconde.is_finished() && !troisieme.is_finished());
    drop(une);
    let seconde = bientot(seconde).await.unwrap();
    laisser_tourner().await;
    assert!(!troisieme.is_finished());
    drop(seconde);
    drop(bientot(troisieme).await.unwrap());
}

fn au_rang(n: u16, rang: Rang) -> Demande {
    case(n).de_rang(rang)
}

/// Toutes les places prises : l'utilisateur sur la 0, `rang` sur les autres.
async fn plein(file: &Arc<File>, n: u16, rang: Rang) -> Vec<Place> {
    let mut tenues = vec![libre(file, au_rang(n, Rang::Utilisateur)).await.unwrap()];
    for _ in 1..n {
        tenues.push(libre(file, au_rang(n, rang)).await.unwrap());
    }
    tenues
}

/// La case 0 est à ce que l'utilisateur attend. Un agent ou un travail de fond n'a droit qu'aux autres : prises, il
/// attend même quand elle est libre, et n'y retient personne. D'une seule case, rien n'est gardé.
#[tokio::test]
async fn la_premiere_case_est_gardee_a_l_utilisateur() {
    for (n, rang) in (2..=4).flat_map(|n| [(n, Rang::Agent), (n, Rang::Fond)]) {
        let file = File::new();
        let mut tenues = Vec::new();
        for case in 1..n {
            tenues.push(libre(&file, au_rang(n, rang)).await.unwrap());
            assert_eq!(tenues.last().map(|tenue| tenue.case().numero), Some(case));
        }
        libre(&file, au_rang(n, rang)).await.unwrap_err();
        let un_de_plus = attendre(&file, au_rang(n, rang));
        laisser_tourner().await;
        let conversation = libre(&file, au_rang(n, Rang::Utilisateur)).await.unwrap();
        assert_eq!(conversation.case(), 0);
        assert!(!un_de_plus.is_finished());
        assert!(tenues.iter().all(|tenue| !tenue.annulation().est_annulee()));
        tenues.pop();
        assert_eq!(bientot(un_de_plus).await.unwrap().case(), n - 1);
    }
    for rang in [Rang::Agent, Rang::Fond] {
        assert_eq!(libre(&File::new(), au_rang(1, rang)).await.unwrap().case(), 0);
    }
}

/// Une demande à l'écart s'arrête dès que l'utilisateur a sa réponse, qui ne l'attend pas, puis attend qu'elle finisse sans
/// retenir personne. Un sous-agent ne l'arrête ni ne la retient.
#[tokio::test]
async fn une_demande_a_l_ecart_cede_a_ce_que_l_utilisateur_attend() {
    for n in 2..=4 {
        let file = File::new();
        let question = || au_rang(n, Rang::Fond).a_l_ecart();
        let posee = libre(&file, question()).await.unwrap();
        // Des sous-agents commencent à côté d'elle, dans les cases qu'aucune réponse ne se garde.
        let mut agents = Vec::new();
        for _ in 2..n {
            agents.push(libre(&file, au_rang(n, Rang::Agent)).await.unwrap());
        }
        assert!(!posee.annulation().est_annulee());
        let reponse = libre(&file, au_rang(n, Rang::Utilisateur)).await.unwrap();
        assert!(posee.annulation().est_annulee(), "{n} places");
        drop(posee);
        // Redemandée, elle attend ; la case qu'elle laisse vide reste à qui vient après elle.
        let redite = attendre(&file, question());
        laisser_tourner().await;
        assert!(!redite.is_finished());
        drop(libre(&file, au_rang(n, Rang::Fond)).await.unwrap());
        drop(reponse);
        assert!(!bientot(redite).await.unwrap().annulation().est_annulee());
    }
}

/// La proposition passe avant les souvenirs, qui lui laissent leur place ; ce que l'utilisateur attend la lui reprend.
#[tokio::test]
async fn la_proposition_passe_avant_les_souvenirs() {
    let file = File::new();
    let de_fond = |genre| {
        Demande::new(genre, &[(Lieu::ModeleChat, Acces::Parmi(1))], true)
            .de_rang(Rang::Fond)
            .a_l_ecart()
    };
    let memoire = libre(&file, de_fond(Genre::Memoire)).await.unwrap();
    let proposition = attendre(&file, de_fond(Genre::Proposition));
    laisser_tourner().await;
    assert!(memoire.annulation().est_annulee());
    drop(memoire);
    let proposition = bientot(proposition).await.unwrap();
    // Des souvenirs ne l'arrêtent pas.
    let memoire = attendre(&file, de_fond(Genre::Memoire));
    laisser_tourner().await;
    assert!(!proposition.annulation().est_annulee() && !memoire.is_finished());
    let reponse = attendre(&file, au_rang(1, Rang::Utilisateur));
    laisser_tourner().await;
    assert!(proposition.annulation().est_annulee(), "l'utilisateur écrit");
    drop(proposition);
    drop(bientot(reponse).await.unwrap());
}

/// Rien ne coupe une réponse commencée ; la place qu'elle rend va d'abord à ce que l'utilisateur attend, arrivé le dernier,
/// puis aux agents, puis au fond, chacun dans l'ordre d'arrivée. À une place comme à plusieurs.
#[tokio::test]
async fn ce_que_l_utilisateur_attend_passe_devant_ce_qui_attend() {
    for n in 1..=4 {
        let file = File::new();
        let mut tenues = plein(&file, n, Rang::Agent).await;
        let mut attendent = Vec::new();
        for rang in [
            Rang::Fond,
            Rang::Agent,
            Rang::Agent,
            Rang::Utilisateur,
            Rang::Utilisateur,
        ] {
            attendent.push(Some(attendre(&file, au_rang(n, rang))));
            laisser_tourner().await;
        }
        assert!(tenues.iter().all(|tenue| !tenue.annulation().est_annulee()));
        for suivant in [3, 4, 1, 2, 0] {
            tenues.pop();
            laisser_tourner().await;
            let servis = (0..5).filter(|rang| {
                let attend: &Option<tokio::task::JoinHandle<_>> = &attendent[*rang];
                attend.as_ref().is_some_and(tokio::task::JoinHandle::is_finished)
            });
            assert_eq!(servis.collect::<Vec<_>>(), [suivant], "{n} places");
            tenues.push(bientot(attendent[suivant].take().unwrap()).await.unwrap());
        }
    }
}

/// La case où passe une réponse de `qui`, seule du début à la fin.
async fn passe(file: &Arc<File>, n: u16, rang: Rang, qui: &str) -> u16 {
    libre(file, au_rang(n, rang).de(qui)).await.unwrap().case().numero
}

/// Ce qu'un modèle a lu pour quelqu'un est dans sa case. Il la retrouve après d'autres conversations, tant que les neuves ont
/// des cases qui n'ont servi à personne ; ensuite, elles prennent celle qui a servi il y a le plus longtemps. À une place,
/// c'est toujours la même.
#[tokio::test]
async fn chacun_retrouve_sa_case_et_un_nouveau_prend_la_plus_ancienne() {
    let file = File::new();
    let passages = [
        ("une", 0),
        ("deux", 1),
        ("trois", 2),
        ("quatre", 3),
        ("une", 0),
        ("cinq", 1),
        ("quatre", 3),
        ("deux", 2),
        ("une", 0),
        ("six", 1),
    ];
    for (qui, case) in passages {
        assert_eq!(passe(&file, 4, Rang::Utilisateur, qui).await, case, "{qui}");
    }
    for (qui, _) in passages {
        assert_eq!(passe(&File::new(), 1, Rang::Utilisateur, qui).await, 0);
    }
    // Celle qui a servi il y a le plus longtemps est celle qu'on a quittée la première, pas prise la première.
    let longue = libre(&file, au_rang(4, Rang::Utilisateur).de("quatre")).await.unwrap();
    assert_eq!(passe(&file, 4, Rang::Utilisateur, "deux").await, 2);
    assert_eq!(passe(&file, 4, Rang::Utilisateur, "une").await, 0);
    assert_eq!(passe(&file, 4, Rang::Utilisateur, "six").await, 1);
    drop(longue);
    assert_eq!(passe(&file, 4, Rang::Utilisateur, "sept").await, 2);
    // Un agent, un titre : pareil, jamais dans la dernière de l'utilisateur.
    assert_eq!(passe(&file, 4, Rang::Agent, "agent").await, 0);
    assert_eq!(libre(&file, au_rang(4, Rang::Fond)).await.unwrap().case(), 1);
    assert_eq!(passe(&file, 4, Rang::Agent, "agent").await, 0);
}

/// Le modèle se rouvre : ses cases sont vides, sauf celle de la conversation qui lui est rendue, où l'utilisateur a parlé
/// en dernier.
#[tokio::test]
async fn un_modele_rouvert_oublie_ses_cases_sauf_la_derniere_conversation() {
    for (sauf, trois, une) in [(true, 2, 0), (false, 0, 1)] {
        let file = File::new();
        assert_eq!(file.conversation(Lieu::ModeleChat, None), None);
        for (qui, case) in [("une", 0), ("deux", 1), ("trois", 2)] {
            assert_eq!(passe(&file, 4, Rang::Utilisateur, qui).await, case);
        }
        passe(&file, 4, Rang::Agent, "agent").await;
        let derniere = file.conversation(Lieu::ModeleChat, None);
        assert_eq!(derniere, Some(ici(2, "trois", true)));
        assert_eq!(
            file.conversation(Lieu::ModeleChat, Some("deux")),
            Some(ici(1, "deux", true))
        );
        file.vider(Lieu::ModeleChat, derniere.filter(|_| sauf));
        assert_eq!(passe(&file, 4, Rang::Utilisateur, "trois").await, trois);
        assert_eq!(passe(&file, 4, Rang::Utilisateur, "une").await, une);
    }
    // À deux places aussi, un agent lui laisse la sienne, même si ce n'est pas la 0.
    let file = File::new();
    let premiere = libre(&file, au_rang(2, Rang::Utilisateur).de("une")).await.unwrap();
    assert_eq!(passe(&file, 2, Rang::Utilisateur, "deux").await, 1);
    drop(premiere);
    passe(&file, 2, Rang::Utilisateur, "deux").await;
    passe(&file, 2, Rang::Agent, "agent").await;
    assert_eq!(file.conversation(Lieu::ModeleChat, None), Some(ici(1, "deux", true)));
    assert_eq!(passe(&file, 2, Rang::Utilisateur, "deux").await, 1);
}

fn ici(case: u16, qui: &str, la: bool) -> Conversation {
    let qui = empreinte(qui);
    Conversation { case, qui, la }
}

/// Une seule place : ce qui passe après la conversation l'y remplace, et la file le sait. Rendue au modèle rouvert, elle y
/// est de nouveau.
#[tokio::test]
async fn une_conversation_poussee_de_sa_case_se_sait() {
    let file = File::new();
    passe(&file, 1, Rang::Utilisateur, "une").await;
    passe(&file, 1, Rang::Fond, "memoire").await;
    let elle = file.conversation(Lieu::ModeleChat, Some("une"));
    assert_eq!(elle, Some(ici(0, "une", false)));
    file.vider(Lieu::ModeleChat, elle);
    assert_eq!(file.conversation(Lieu::ModeleChat, None), Some(ici(0, "une", true)));
    file.vider(Lieu::ModeleChat, None);
    assert_eq!(file.conversation(Lieu::ModeleChat, Some("une")), None);
}

/// Un tour attend une création qui va prendre la carte : un titre, un souvenir ne commencent pas, et gardent leur tour. Le
/// reste passe, une lecture demandée par l'utilisateur comprise.
#[tokio::test]
async fn les_questions_que_personne_n_attend_attendent_la_creation() {
    let file = File::new();
    let demande = |genre| Demande::new(genre, &[(Lieu::ModeleChat, Acces::Parmi(1))], true).de_rang(Rang::Fond);
    let retenue = file.retenir_les_questions(Lieu::ModeleChat);
    for genre in [Genre::Memoire, Genre::Titre] {
        assert!(libre(&file, demande(genre)).await.is_err(), "{genre:?}");
    }
    drop(libre(&file, demande(Genre::LectureFichiers)).await.unwrap());
    let attend = tokio::spawn({
        let (file, demande) = (file.clone(), demande(Genre::Memoire));
        async move { file.prendre(demande, Politique::Attendre).await.is_ok() }
    });
    passe(&file, 1, Rang::Utilisateur, "une").await;
    assert!(!attend.is_finished());
    assert_eq!(file.conversation(Lieu::ModeleChat, None), Some(ici(0, "une", true)));
    drop(retenue);
    assert!(
        tokio::time::timeout(axolithe_essais::AU_PLUS, attend)
            .await
            .unwrap()
            .unwrap()
    );
}

/// Ce qui se prépare pour tous ne prend qu'une case qui n'a servi à personne et n'y laisse pas de trace. Qui y serait allé la
/// prend aussitôt ; qui a déjà la sienne y retourne sans rien arrêter.
#[tokio::test]
async fn une_case_se_prepare_pour_qui_y_viendra() {
    for n in 1..=4 {
        let file = File::new();
        let neuve = || Demande::new(Genre::Debut, &[(Lieu::ModeleChat, Acces::Neuve(n))], true).de_rang(Rang::Fond);
        for rang in 0..n {
            assert_eq!(libre(&file, neuve()).await.unwrap().case(), rang, "rendue");
            let prete = libre(&file, neuve()).await.unwrap();
            assert_eq!(prete.case(), rang);
            for avant in 0..rang {
                assert_eq!(
                    passe(&file, n, Rang::Utilisateur, &avant.to_string()).await,
                    avant,
                    "la sienne"
                );
            }
            assert!(!prete.annulation().est_annulee());
            let demande = au_rang(n, Rang::Utilisateur).de(&rang.to_string());
            let reponse = tokio::spawn({
                let file = file.clone();
                async move { libre(&file, demande).await }
            });
            prete.annulation().annulee().await;
            assert!(!reponse.is_finished());
            drop(prete);
            assert_eq!(bientot(reponse).await.unwrap().case(), rang);
        }
        libre(&file, neuve()).await.unwrap_err();
    }
}

/// Autant de travaux de fond laissent leur place que d'autres en attendent une, pas un de plus.
#[tokio::test]
async fn le_fond_ne_rend_que_les_places_attendues() {
    for (n, rang) in (2..=4).flat_map(|n| [(n, Rang::Agent), (n, Rang::Utilisateur)]) {
        let file = File::new();
        let mut tenues = plein(&file, n, Rang::Fond).await;
        let cedent = |tenues: &[Place]| {
            let cedent = tenues.iter().filter(|tenue| tenue.annulation().est_annulee());
            cedent.map(Place::case).collect::<Vec<_>>()
        };
        let mut attendent = Vec::new();
        for attendus in 1..=n {
            attendent.push(attendre(&file, au_rang(n, rang)));
            laisser_tourner().await;
            assert_eq!(
                cedent(&tenues),
                ((n - attendus).max(1)..n).collect::<Vec<_>>(),
                "{n} places"
            );
        }
        // Les places rendues sont à eux ; le dernier attend la fin d'une vraie réponse.
        tenues.truncate(1);
        laisser_tourner().await;
        let servis = attendent.iter().filter(|attend| attend.is_finished()).count();
        assert_eq!(servis, usize::from(n - 1));
    }
}

/// Un titre attend le fichier en cours et passe avant le suivant. Il ne retient rien d'autre : le changement de modèle,
/// demandé après lui, passe devant.
#[tokio::test]
async fn un_travail_de_fond_qui_attend_ne_retient_que_le_fond() {
    let file = File::new();
    let lecture = libre(&file, au_rang(1, Rang::Fond)).await.unwrap();
    let titre = attendre(&file, au_rang(1, Rang::Fond));
    laisser_tourner().await;
    assert!(!lecture.annulation().est_annulee());
    let changer = Demande::new(Genre::ChargementModeleChat, &[(Lieu::ModeleChat, Acces::Seul)], false);
    let changer = tokio::spawn({
        let file = file.clone();
        async move { libre(&file, changer).await }
    });
    lecture.annulation().annulee().await;
    drop(lecture);
    let changer = bientot(changer).await.unwrap();
    assert!(!titre.is_finished());
    drop(changer);
    let titre = bientot(titre).await.unwrap();
    libre(&file, au_rang(1, Rang::Fond)).await.unwrap_err();
    drop(titre);
}

/// Un service qui en accepte soudain moins (429) finit ce qu'il écrit avant d'en commencer une autre ; et qui attendait
/// alors n'est pas doublé quand il en accepte de nouveau plus.
#[tokio::test]
async fn un_service_qui_en_accepte_moins_finit_d_abord_ce_qu_il_ecrit() {
    let file = File::new();
    let mut tenues = Vec::new();
    for _ in 0..4 {
        tenues.push(libre(&file, case(4)).await.unwrap());
    }
    let premier = attendre(&file, case(1));
    laisser_tourner().await;
    let second = attendre(&file, case(2));
    while tenues.len() > 1 {
        tenues.remove(0);
        laisser_tourner().await;
        assert!(
            !premier.is_finished() && !second.is_finished(),
            "{} écrites",
            tenues.len()
        );
    }
    drop(tenues);
    let _premier = bientot(premier).await.unwrap();
    bientot(second).await.unwrap();
}

#[tokio::test]
async fn changer_de_modele_attend_toutes_les_cases_et_passe_avant_les_suivantes() {
    let file = File::new();
    let une = libre(&file, case(4)).await.unwrap();
    let deux = libre(&file, case(4)).await.unwrap();
    let changer = attendre(
        &file,
        Demande::new(Genre::ChargementModeleChat, &[(Lieu::ModeleChat, Acces::Seul)], false),
    );
    laisser_tourner().await;
    // Arrivée après le changement : elle attend derrière lui, même avec des cases libres.
    let apres = attendre(&file, case(4));
    laisser_tourner().await;
    assert!(!changer.is_finished() && !apres.is_finished());
    drop(une);
    laisser_tourner().await;
    assert!(!changer.is_finished());
    drop(deux);
    let changer = bientot(changer).await.unwrap();
    laisser_tourner().await;
    assert!(!apres.is_finished());
    drop(changer);
    drop(bientot(apres).await.unwrap());
}

#[tokio::test]
async fn le_partage_laisse_tourner_ensemble() {
    let file = File::new();
    let partage = |genre| Demande::new(genre, &[(Lieu::Processeur, Acces::Partage)], false);
    let un = libre(&file, partage(Genre::LectureFilm)).await.unwrap();
    let deux = libre(&file, partage(Genre::ExportBobine)).await.unwrap();
    assert_eq!(file.vue().len(), 2);
    drop((un, deux));
    assert!(file.vue().is_empty());
}

#[tokio::test]
async fn chacun_son_tour_dans_l_ordre_d_arrivee() {
    let file = File::new();
    let premier = libre(&file, carte(Genre::Creation, 0)).await.unwrap();
    let second = attendre(&file, carte(Genre::Creation, 0));
    laisser_tourner().await;
    let troisieme = attendre(&file, carte(Genre::Voix, 0));
    laisser_tourner().await;
    assert_eq!(
        file.vue().iter().filter(|vue| vue.etat == EtatTravail::Attente).count(),
        2
    );
    drop(premier);
    let second = bientot(second).await.unwrap();
    laisser_tourner().await;
    assert!(!troisieme.is_finished());
    drop(second);
    assert!(bientot(troisieme).await.is_ok());
}

#[tokio::test]
async fn un_travail_qui_attend_n_est_pas_double() {
    let file = File::new();
    let lecture = Demande::new(Genre::LectureFilm, &[(Lieu::Processeur, Acces::Partage)], false);
    let tenu = libre(&file, lecture.clone()).await.unwrap();
    let seul = attendre(
        &file,
        Demande::new(Genre::ExportBobine, &[(Lieu::Processeur, Acces::Seul)], true),
    );
    laisser_tourner().await;
    // Un partage arrivé après l’export qui attend ne passe pas devant lui : c’est l’export qui le gêne.
    assert_eq!(
        libre(&file, lecture.clone()).await.unwrap_err(),
        Refus::Occupe {
            par: Genre::ExportBobine
        }
    );
    let apres = attendre(&file, lecture);
    laisser_tourner().await;
    drop(tenu);
    let export = bientot(seul).await.unwrap();
    laisser_tourner().await;
    assert!(!apres.is_finished());
    drop(export);
    assert!(bientot(apres).await.is_ok());
}

#[tokio::test]
async fn arreter_un_travail_qui_tourne_lui_donne_son_signal() {
    let file = File::new();
    let creation = libre(&file, carte(Genre::Creation, 0)).await.unwrap();
    let telechargement = libre(
        &file,
        Demande::new(Genre::InstallationLlama, &[(Lieu::Processeur, Acces::Seul)], false),
    )
    .await
    .unwrap();
    file.annuler_tout();
    assert!(creation.annulation().est_annulee());
    assert!(!telechargement.annulation().est_annulee());
}

#[tokio::test]
async fn une_demande_abandonnee_rend_sa_place() {
    let file = File::new();
    let premier = libre(&file, carte(Genre::Creation, 0)).await.unwrap();
    let abandon = tokio::time::timeout(
        Duration::from_millis(30),
        file.prendre(carte(Genre::Voix, 0), Politique::Attendre),
    )
    .await;
    assert!(abandon.is_err());
    assert_eq!(file.vue().len(), 1);
    drop(premier);
    assert!(file.vue().is_empty());
}

#[tokio::test]
async fn l_arret_attend_ce_qui_tourne_et_passe_avant_ce_qui_arrive() {
    let file = File::new();
    let creation = libre(&file, carte(Genre::Creation, 0)).await.unwrap();
    let arret = attendre(
        &file,
        Demande::new(Genre::Arret, &[(Lieu::Application, Acces::Seul)], false),
    );
    laisser_tourner().await;
    assert_eq!(
        libre(
            &file,
            Demande::new(Genre::ReponseChat, &[(Lieu::ModeleChat, Acces::Seul)], true)
        )
        .await
        .unwrap_err(),
        Refus::Occupe { par: Genre::Arret }
    );
    file.annuler_tout();
    assert!(creation.annulation().est_annulee());
    drop(creation);
    let _arret = bientot(arret).await.unwrap();
    file.fermer();
    assert_eq!(
        libre(&file, carte(Genre::Creation, 0)).await.unwrap_err(),
        Refus::Fermee
    );
}

#[tokio::test]
async fn fermer_refuse_ce_qui_attend() {
    let file = File::new();
    let premier = libre(&file, carte(Genre::Creation, 0)).await.unwrap();
    let second = attendre(&file, carte(Genre::Creation, 0));
    laisser_tourner().await;
    file.fermer();
    assert_eq!(bientot(second).await.unwrap_err(), Refus::Fermee);
    drop(premier);
    assert!(file.vue().is_empty());
}
