//! Rust. Enchaîne extraction (M4) et recherche documentaire (M5).
//! Le verdict, la confiance et l'ancrage restent hors de ce module.

use proofnews_canonical::analysis_hash;
use proofnews_verdict::VerdictCode;
use serde_json::json;

use crate::llm::{self, Extraction, LlmClient};
use crate::search::{self, Catalogue, DossierRecherche, LecteurPage, RechercheWeb};

#[derive(Debug)]
pub struct PaquetPreuves {
    pub extraction: Extraction,
    pub recherche: Option<DossierRecherche>,
}

#[derive(Debug)]
pub enum ErreurMoteur {
    Extraction(String),
    Recherche(String),
}

impl std::fmt::Display for ErreurMoteur {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Extraction(message) | Self::Recherche(message) => write!(f, "{message}"),
        }
    }
}

/// Extrait les affirmations puis, s'il en existe au moins une de vérifiable, cherche les sources.
/// Aucune affirmation vérifiable : pas d'appel de recherche. Le verdict V6 est produit plus tard.
pub async fn extraire_et_rechercher(
    llm: &impl LlmClient,
    recherche: &impl RechercheWeb,
    lecteur: &impl LecteurPage,
    catalogue: &Catalogue,
    texte: &str,
) -> Result<PaquetPreuves, ErreurMoteur> {
    let extraction = llm::extraire(llm, texte)
        .await
        .map_err(|erreur| ErreurMoteur::Extraction(erreur.to_string()))?;
    if extraction.aucune_verifiable() {
        return Ok(PaquetPreuves {
            extraction,
            recherche: None,
        });
    }
    let dossier = search::documenter(recherche, lecteur, catalogue, &extraction.affirmations)
        .await
        .map_err(|erreur| ErreurMoteur::Recherche(erreur.to_string()))?;
    Ok(PaquetPreuves {
        extraction,
        recherche: Some(dossier),
    })
}

/// Point d'entrée du binaire : les clients réels, sans attendre de job PostgreSQL.
pub async fn analyser_texte(texte: &str) -> Result<PaquetPreuves, ErreurMoteur> {
    let llm = llm::depuis_env();
    let recherche = search::depuis_env();
    let lecteur = search::LecteurHttp::nouveau();
    let catalogue = Catalogue::defaut();
    extraire_et_rechercher(&llm, &recherche, &lecteur, &catalogue, texte).await
}

pub async fn run(llm: &str, recherche: &str) {
    let _empreinte = analysis_hash(&json!({ "status": "pret" }));
    let _verdict = VerdictCode::V6;
    println!(
        "proofnews-engine prêt ({llm}, {recherche}). En attente de jobs analysis_jobs."
    );
}

#[cfg(test)]
mod tests {
    use super::extraire_et_rechercher;
    use crate::llm::{reponse_json, MockLlm};
    use crate::search::{MockPages, MockRecherche, ResultatBrut};
    use serde_json::json;
    use std::collections::HashMap;

    #[tokio::test]
    async fn opinion_sans_appel_recherche() {
        let llm = MockLlm::reponses(vec![reponse_json(json!({
            "affirmations": [{
                "texte": "C'est inadmissible",
                "verifiable": false,
                "rang": 1,
                "centrale": false,
                "requetes": []
            }]
        }))]);
        let recherche = MockRecherche::reponses(Vec::new());
        let paquet = extraire_et_rechercher(
            &llm,
            &recherche,
            &MockPages::nouvelles(HashMap::new()),
            &crate::search::Catalogue::defaut(),
            "C'est inadmissible.",
        )
        .await
        .unwrap();
        assert!(paquet.recherche.is_none());
        assert_eq!(
            recherche.appels.load(std::sync::atomic::Ordering::SeqCst),
            0
        );
    }

    #[tokio::test]
    async fn enchaine_extraction_et_sources() {
        let llm = MockLlm::reponses(vec![reponse_json(json!({
            "affirmations": [{
                "texte": "L'OMS situe le seuil à 12.",
                "verifiable": true,
                "rang": 1,
                "centrale": true,
                "requetes": ["OMS seuil", "seuil 12"]
            }]
        }))]);
        let recherche = MockRecherche::reponses(vec![
            Ok(vec![ResultatBrut {
                url: "https://who.int/seuil".into(),
                titre: Some("OMS".into()),
                extrait: Some("snippet".into()),
            }]),
            Ok(vec![ResultatBrut {
                url: "https://reuters.com/seuil".into(),
                titre: Some("Reuters".into()),
                extrait: Some("snippet".into()),
            }]),
        ]);
        let mut pages = HashMap::new();
        pages.insert(
            "https://who.int/seuil".into(),
            Ok("Le seuil publié est 12.".into()),
        );
        pages.insert(
            "https://reuters.com/seuil".into(),
            Ok("Reuters reprend le seuil de 12.".into()),
        );
        let paquet = extraire_et_rechercher(
            &llm,
            &recherche,
            &MockPages::nouvelles(pages),
            &crate::search::Catalogue::defaut(),
            "L'OMS situe le seuil à 12.",
        )
        .await
        .unwrap();
        let dossier = paquet.recherche.expect("recherche");
        assert_eq!(dossier.dossiers.len(), 1);
        assert_eq!(dossier.dossiers[0].sources.len(), 2);
        assert_eq!(paquet.extraction.version_invite, "extraction-v1");
        assert!(paquet.extraction.non_traitees == 0);
    }
}
