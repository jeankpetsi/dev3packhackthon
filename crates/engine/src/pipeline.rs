//! Rust. Enchaîne normalisation, extraction, recherche, règles et ancrage.
//! Les fonctions sont vides tant que le pipeline n'est pas branché à PostgreSQL.
//! Le verdict du module 6 s'obtient par `proofnews_verdict::evaluate`.
//! Rust. Pipeline complet d'analyse ProofNews.
//! Enchaîne : ingestion → extraction → recherche → confrontation → verdict → ancrage (M9)
//! Avec journal d'audit (M10) et intégration RTK.

use crate::audit::{events, AuditEvent, AuditLogger};
use proofnews_canonical::analysis_hash;
use crate::chain::{AnchorResult, ChainService, SubstrateConfig, VerificationResult};
use crate::ingest::NormalizedContent;
use crate::llm::{extract_claims, confront_sources, redact_explanation, LlmClient, LlmConfig, Evidence};
use crate::search::{search_claims, SearchClient, SearchConfig, SearchResult, SourceLevel};
use proofnews_verdict::{ConfidenceScore, VerdictCode, VerdictResult};
use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Semaphore;
use tracing::{error, info, warn};
use uuid::Uuid;

/// Configuration du pipeline
#[derive(Debug, Clone)]
pub struct PipelineConfig {
    pub llm: LlmConfig,
    pub search: SearchConfig,
    pub substrate: SubstrateConfig,
    pub max_concurrent_analyses: usize,
    pub max_claims_per_analysis: usize,
    pub max_sources_per_claim: usize,
    pub anchor_timeout_secs: u64,
    pub max_anchor_retries: u32,
}

impl Default for PipelineConfig {
    fn default() -> Self {
        Self {
            llm: LlmConfig::default(),
            search: SearchConfig::default(),
            substrate: SubstrateConfig::default(),
            max_concurrent_analyses: std::env::var("MAX_CONCURRENT_ANALYSES")
                .unwrap_or_else(|_| "2".to_string())
                .parse()
                .unwrap_or(2),
            max_claims_per_analysis: 5,
            max_sources_per_claim: 5,
            anchor_timeout_secs: 60,
            max_anchor_retries: 5,
        }
    }
}

/// État d'une analyse dans le pipeline
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnalysisStage {
    Reception,
    Extraction,
    Recherche,
    Confrontation,
    Verdict,
    Ancrage,
    Termine,
    Echec,
}

impl std::fmt::Display for AnalysisStage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = serde_json::to_string(self).unwrap_or_default();
        write!(f, "{}", s.trim_matches('"'))
    }
}

/// Job d'analyse à traiter
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalysisJob {
    pub analysis_id: Uuid,
    pub submission_id: Uuid,
    pub user_id: Option<Uuid>,
    pub content_type: String, // LIEN, TEXTE, IMAGE
    pub url: Option<String>,
    pub texte: Option<String>,
    pub contexte: Option<String>,
    pub content_hash: String, // 0x + hex
    pub sel: String,          // 0x + hex (16 octets)
    pub langue: Option<String>,
    pub priorite: i32,
    pub creee_le: DateTime<Utc>,
}

/// Résultat complet d'une analyse
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalysisResult {
    pub analysis_id: Uuid,
    pub statut: AnalysisStage,
    pub langue: String,
    pub modele: String,
    pub version_invite: String,
    pub claims: Vec<ClaimResult>,
    pub sources: Vec<SourceResult>,
    pub verdicts: Vec<VerdictResult>,
    pub verdict_global: VerdictCode,
    pub score_confiance: ConfidenceScore,
    pub explication: String,
    pub limites: Vec<String>,
    pub analysis_hash: String,     // 0x + hex (keccak256 du JSON canonique)
    pub content_hash: String,      // 0x + hex (hash du contenu)
    pub anchor_result: Option<AnchorResult>,
    pub verification_result: Option<VerificationResult>,
    pub jetons_consommes: u64,
    pub appels_externes: u32,
    pub terminee_le: Option<DateTime<Utc>>,
    pub cause_echec: Option<String>,
}

/// Affirmation extraite
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClaimResult {
    pub id: Uuid,
    pub texte: String,
    pub verifiable: bool,
    pub rang: u32,
    pub centrale: bool,
    pub requetes_recherche: Vec<String>,
}

/// Source trouvée
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceResult {
    pub id: Uuid,
    pub url: String,
    pub domaine: String,
    pub niveau: SourceLevel,
    pub titre: String,
    pub date_publication: Option<DateTime<Utc>>,
    pub extrait_conserve: String,
    pub empreinte_texte: String,
    pub consultee_le: DateTime<Utc>,
}

/// Exécute le pipeline principal avec pool de workers
pub async fn run(workers: usize, audit_logger: AuditLogger) -> Result<()> {
    let config = PipelineConfig::default();

    // Clients externes
    let llm_client = Arc::new(LlmClient::new(config.llm.clone())?);
    let search_client = Arc::new(SearchClient::new(config.search.clone())?);
    let chain_service = Arc::new(ChainService::new(config.substrate.clone()).await?);

    // Sémaphore pour limiter la concurrence
    let semaphore = Arc::new(Semaphore::new(config.max_concurrent_analyses.min(workers)));

    info!(
        "Pipeline prêt: {} workers, max_concurrent={}",
        workers, config.max_concurrent_analyses
    );

    // Boucle principale - à connecter à PostgreSQL via sqlx
    // Pour l'instant, simulation d'un job
    loop {
        // TODO: Récupérer job depuis analysis_jobs (FOR UPDATE SKIP LOCKED)
        // let job = fetch_next_job().await?;

        // Simulation: attendre et traiter un job factice
        tokio::time::sleep(tokio::time::Duration::from_secs(10)).await;

        // Exemple de traitement (à remplacer par vraie logique DB)
        if let Err(e) = process_single_job(
            &config,
            &llm_client,
            &search_client,
            &chain_service,
            &audit_logger,
        ).await {
            error!("Erreur pipeline: {}", e);
            audit_logger.log_simple(crate::audit::AuditAction::AnalysisFailed, Some("system"));
        }
    }
}

/// Traite un job unique (version pour test/intégration)
pub async fn process_single_job(
    config: &PipelineConfig,
    llm_client: &Arc<LlmClient>,
    search_client: &Arc<SearchClient>,
    chain_service: &Arc<ChainService>,
    audit_logger: &AuditLogger,
) -> Result<AnalysisResult> {
    let analysis_id = Uuid::new_v4();
    let correlation_id = analysis_id.to_string();

    info!("Début traitement analyse: {}", analysis_id);
    audit_logger.log(
        AuditEvent::new(crate::audit::AuditAction::AnalysisStarted, Some("system".to_string()))
            .with_cible(analysis_id.to_string())
            .with_correlation(correlation_id.clone())
    );

    // Étape 1: Réception & Normalisation (M2, M3)
    update_stage(analysis_id, AnalysisStage::Reception).await;
    audit_logger.log(events::analysis_submitted(
        &analysis_id.to_string(),
        "user-123",
        "TEXTE"
    ).with_correlation(correlation_id.clone()));

    // Simulation: contenu normalisé
    let normalized = NormalizedContent {
        text: "Contenu d'exemple pour test du pipeline ProofNews.".to_string(),
        language: "fr".to_string(),
        metadata: HashMap::new(),
        content_hash_bytes: vec![0u8; 32],
    };

    // Étape 2: Extraction d'affirmations (M4)
    update_stage(analysis_id, AnalysisStage::Extraction).await;
    let claims = extract_claims(llm_client, &normalized.text, &normalized.language).await?;
    audit_logger.log(
        AuditEvent::new(crate::audit::AuditAction::ExtractionCompleted, Some("system".to_string()))
            .with_cible(analysis_id.to_string())
            .with_details(json!({ "claims_count": claims.len() }))
            .with_correlation(correlation_id.clone())
    );

    if claims.is_empty() {
        return Ok(AnalysisResult {
            analysis_id,
            statut: AnalysisStage::Termine,
            langue: normalized.language,
            modele: config.llm.model.clone(),
            version_invite: config.llm.prompt_version.clone(),
            claims: vec![],
            sources: vec![],
            verdicts: vec![],
            verdict_global: VerdictCode::V6,
            score_confiance: ConfidenceScore { value: 0, label: "Faible".to_string() },
            explication: "Aucune affirmation vérifiable trouvée.".to_string(),
            limites: vec!["Pas d'affirmation vérifiable".to_string()],
            analysis_hash: String::new(),
            content_hash: String::new(),
            anchor_result: None,
            verification_result: None,
            jetons_consommes: 0,
            appels_externes: 0,
            terminee_le: Some(Utc::now()),
            cause_echec: None,
        });
    }

    // Étape 3: Recherche documentaire (M5)
    update_stage(analysis_id, AnalysisStage::Recherche).await;
    let mut all_sources = Vec::new();
    let mut claim_sources: HashMap<Uuid, Vec<SearchResult>> = HashMap::new();

    for claim in &claims {
        if claim.verifiable {
            let sources = search_claims(search_client, &claim.requetes_recherche, config.max_sources_per_claim).await?;
            claim_sources.insert(claim.id, sources.clone());
            all_sources.extend(sources);
        }
    }

    audit_logger.log(
        AuditEvent::new(crate::audit::AuditAction::SearchCompleted, Some("system".to_string()))
            .with_cible(analysis_id.to_string())
            .with_details(json!({ "sources_count": all_sources.len() }))
            .with_correlation(correlation_id.clone())
    );

    // Étape 4: Confrontation (M6)
    update_stage(analysis_id, AnalysisStage::Confrontation).await;
    let mut evidences = Vec::new();

    for claim in &claims {
        if claim.verifiable {
            let sources = claim_sources.get(&claim.id).cloned().unwrap_or_default();
            let claim_evidences = confront_sources(llm_client, &claim.texte, &sources).await?;
            evidences.extend(claim_evidences);
        }
    }

    audit_logger.log(
        AuditEvent::new(crate::audit::AuditAction::ConfrontationCompleted, Some("system".to_string()))
            .with_cible(analysis_id.to_string())
            .with_details(json!({ "evidences_count": evidences.len() }))
            .with_correlation(correlation_id.clone())
    );

    // Étape 5: Verdict & Confiance (M6)
    update_stage(analysis_id, AnalysisStage::Verdict).await;
    let verdict_results = compute_verdict(&claims, &evidences, &all_sources);
    let verdict_global = verdict_results.iter()
        .find(|v| v.claim_id.is_none())
        .map(|v| v.code)
        .unwrap_or(VerdictCode::V6);

    let confidence = compute_confidence(&verdict_results, &all_sources);

    // Explication via LLM (avec garde-fou code)
    let explanation = redact_explanation(llm_client, &verdict_results, &evidences, &all_sources).await?;

    audit_logger.log(
        AuditEvent::new(crate::audit::AuditAction::VerdictComputed, Some("system".to_string()))
            .with_cible(analysis_id.to_string())
            .with_details(json!({
                "verdict_global": verdict_global.to_string(),
                "confidence": confidence.value,
            }))
            .with_correlation(correlation_id.clone())
    );

    // Construire le document canonique pour hash
    let canonical_doc = build_canonical_document(
        analysis_id,
        &normalized,
        &claims,
        &all_sources,
        &verdict_results,
        &evidences,
        &explanation,
        &confidence,
        &config.llm.model,
        &config.llm.prompt_version,
    );

    let analysis_hash = analysis_hash(&canonical_doc);
    let content_hash = format!("0x{}", hex::encode(&normalized.content_hash_bytes));

    // Étape 6: Ancrage blockchain (M9 - BF-017)
    update_stage(analysis_id, AnalysisStage::Ancrage).await;
    audit_logger.log(events::anchor_submitted(&analysis_id.to_string(), &analysis_hash));

    let anchor_result = chain_service
        .anchor_analysis(&canonical_doc, &content_hash, 1)
        .await?;

    if anchor_result.success {
        audit_logger.log(events::anchor_confirmed(
            &analysis_id.to_string(),
            anchor_result.tx_hash.as_deref().unwrap_or(""),
            anchor_result.block_number.unwrap_or(0),
        ));
    } else {
        audit_logger.log(events::anchor_failed(
            &analysis_id.to_string(),
            anchor_result.error.as_deref().unwrap_or("unknown"),
            anchor_result.retries,
        ));
    }

    // Vérification d'intégrité (BF-018)
    let verification_result = chain_service
        .verify_integrity(&canonical_doc, &content_hash, "https://explorer.testnet.proofnews.io")
        .await?;

    audit_logger.log(
        AuditEvent::new(crate::audit::AuditAction::IntegrityVerified, Some("system".to_string()))
            .with_cible(analysis_id.to_string())
            .with_details(json!({ "status": verification_result.status.to_string() }))
            .with_correlation(correlation_id.clone())
    );

    // Résultat final
    let result = AnalysisResult {
        analysis_id,
        statut: if anchor_result.success { AnalysisStage::Termine } else { AnalysisStage::Echec },
        langue: normalized.language,
        modele: config.llm.model.clone(),
        version_invite: config.llm.prompt_version.clone(),
        claims: claims.into_iter().map(|c| ClaimResult {
            id: c.id,
            texte: c.texte,
            verifiable: c.verifiable,
            rang: c.rang,
            centrale: c.centrale,
            requetes_recherche: c.requetes_recherche,
        }).collect(),
        sources: all_sources.into_iter().map(|s| SourceResult {
            id: s.id,
            url: s.url,
            domaine: s.domaine,
            niveau: s.niveau,
            titre: s.titre,
            date_publication: s.date_publication,
            extrait_conserve: s.extrait,
            empreinte_texte: s.content_hash,
            consultee_le: s.consulted_at,
        }).collect(),
        verdicts: verdict_results,
        verdict_global,
        score_confiance: confidence,
        explication: explanation,
        limites: vec!["Heuristique, non probabiliste".to_string(), "Dépend de la qualité des sources".to_string()],
        analysis_hash,
        content_hash,
        cause_echec: if anchor_result.success {
            None
        } else {
            anchor_result.error.clone()
        },
        anchor_result: Some(anchor_result),
        verification_result: Some(verification_result),
        jetons_consommes: 0,
        appels_externes: 0,
        terminee_le: Some(Utc::now()),
    };

    audit_logger.log(events::analysis_completed(
        &analysis_id.to_string(),
        &result.verdict_global.to_string(),
        result.score_confiance.value,
    ).with_correlation(correlation_id));

    info!("Analyse {} terminée: {:?}", analysis_id, result.statut);
    Ok(result)
}

/// Met à jour l'étape (persistance en base)
async fn update_stage(analysis_id: Uuid, stage: AnalysisStage) {
    // TODO: UPDATE analyses SET etape = $1 WHERE id = $2
    info!("Analyse {}: étape -> {}", analysis_id, stage);
}

/// Verdict par affirmation puis verdict global. Le code tranche, pas le modèle.
fn compute_verdict(
    claims: &[crate::llm::ExtractedClaim],
    evidences: &[Evidence],
    sources: &[SearchResult],
) -> Vec<VerdictResult> {
    use crate::llm::EvidenceRelation;

    let mut results = Vec::new();
    for claim in claims {
        if !claim.verifiable {
            results.push(VerdictResult {
                claim_id: Some(claim.id),
                code: VerdictCode::V6,
                explication: "Affirmation non vérifiable (opinion, prédiction, jugement de valeur).".into(),
                limites: vec!["Non applicable".into()],
            });
            continue;
        }
        let claim_evidences: Vec<_> = evidences.iter().filter(|e| e.claim_id == claim.id).collect();
        if claim_evidences.is_empty() {
            results.push(VerdictResult {
                claim_id: Some(claim.id),
                code: VerdictCode::V6,
                explication: "Aucune source trouvée pour vérifier cette affirmation.".into(),
                limites: vec!["Recherche infructueuse".into()],
            });
            continue;
        }
        let mut soutient = 0;
        let mut contredit = 0;
        let mut nuance = 0;
        for ev in claim_evidences {
            let source = sources.iter().find(|s| s.id == ev.source_id);
            if let Some(src) = source {
                if src.extrait.contains(&ev.extrait) || ev.extrait.contains(&src.extrait) {
                    match ev.relation {
                        EvidenceRelation::Soutient => soutient += 1,
                        EvidenceRelation::Contredit => contredit += 1,
                        EvidenceRelation::Nuance => nuance += 1,
                        _ => {}
                    }
                }
            }
        }
        let code = if contredit > 0 && soutient == 0 && nuance == 0 {
            VerdictCode::V5
        } else if contredit > 0 && (soutient > 0 || nuance > 0) {
            VerdictCode::V3
        } else if soutient > 0 && contredit == 0 && nuance == 0 {
            VerdictCode::V1
        } else if soutient > 0 && nuance > 0 {
            VerdictCode::V2
        } else if nuance > 0 {
            VerdictCode::V3
        } else {
            VerdictCode::V6
        };
        let explication = match code {
            VerdictCode::V1 => format!("L'affirmation est soutenue par {soutient} source(s) fiable(s)."),
            VerdictCode::V2 => format!("L'affirmation est globalement soutenue ({soutient}) mais avec des nuances ({nuance})."),
            VerdictCode::V3 => format!("Les sources contrastent : {soutient} soutiennent, {contredit} contredisent, {nuance} nuancent."),
            VerdictCode::V4 => format!("L'affirmation est contredite par {contredit} source(s)."),
            VerdictCode::V5 => format!("L'affirmation est fermement contredite par {contredit} source(s)."),
            VerdictCode::V6 => "Preuves insuffisantes pour trancher.".into(),
        };
        results.push(VerdictResult {
            claim_id: Some(claim.id),
            code,
            explication,
            limites: vec!["Basé sur les sources accessibles au moment de l'analyse".into()],
        });
    }
    let claim_codes: Vec<VerdictCode> = results.iter().map(|r| r.code).collect();
    let global_code = proofnews_verdict::compute_global_verdict(&claim_codes);
    results.push(VerdictResult {
        claim_id: None,
        code: global_code,
        explication: format!("Verdict global {global_code}."),
        limites: vec!["Verdict heuristique, non probabiliste".into()],
    });
    results
}

/// Calcule le score de confiance global (RG-013)
fn compute_confidence(verdicts: &[VerdictResult], sources: &[SearchResult]) -> ConfidenceScore {
    use proofnews_verdict::ConfidenceScore;

    if verdicts.is_empty() {
        return ConfidenceScore { value: 0, label: "Faible".to_string() };
    }

    // Facteurs selon RG-013
    let n1_sources = sources.iter().filter(|s| s.niveau == SourceLevel::N1).count() as f64;
    let n2_sources = sources.iter().filter(|s| s.niveau == SourceLevel::N2).count() as f64;
    let n3_sources = sources.iter().filter(|s| s.niveau == SourceLevel::N3).count() as f64;
    let total_sources = sources.len().max(1) as f64;

    let source_quality = (n1_sources * 1.0 + n2_sources * 0.7 + n3_sources * 0.4) / total_sources;
    let consensus = verdicts.iter().filter(|v| v.code == VerdictCode::V1 || v.code == VerdictCode::V2).count() as f64
        / verdicts.len().max(1) as f64;

    let score = ((source_quality * 0.6 + consensus * 0.4) * 100.0).round() as u8;
    let label = match score {
        0..=39 => "Faible",
        40..=69 => "Moyen",
        _ => "Élevé",
    };

    ConfidenceScore { value: score.min(100), label: label.to_string() }
}

/// Construit le document canonique pour l'ancrage (§11.4)
fn build_canonical_document(
    analysis_id: Uuid,
    normalized: &NormalizedContent,
    claims: &[crate::llm::ExtractedClaim],
    sources: &[SearchResult],
    verdicts: &[VerdictResult],
    evidences: &[crate::llm::Evidence],
    explanation: &str,
    confidence: &ConfidenceScore,
    model: &str,
    prompt_version: &str,
) -> Value {
    let mut claims_json = Vec::new();
    for (i, claim) in claims.iter().enumerate() {
        let verdict = verdicts.iter().find(|v| v.claim_id == Some(claim.id));
        claims_json.push(json!({
            "rang": i + 1,
            "texte": claim.texte,
            "verifiable": claim.verifiable,
            "centrale": claim.centrale,
            "verdict": verdict.map(|v| v.code.to_string()),
            "explication": verdict.map(|v| v.explication.clone()),
        }));
    }

    let mut sources_json = Vec::new();
    for source in sources {
        sources_json.push(json!({
            "url": source.url,
            "domaine": source.domaine,
            "niveau": source.niveau.to_string(),
            "titre": source.titre,
            "date_publication": source.date_publication.map(|d| d.to_rfc3339()),
            "empreinte_texte": source.content_hash,
        }));
    }

    let mut evidences_json = Vec::new();
    for ev in evidences {
        evidences_json.push(json!({
            "claim_id": ev.claim_id,
            "source_id": ev.source_id,
            "relation": format!("{:?}", ev.relation),
            "extrait": ev.extrait,
        }));
    }

    json!({
        "analysisId": analysis_id.to_string(),
        "version": 1,
        "langue": normalized.language,
        "modele": model,
        "versionInvite": prompt_version,
        "verdictGlobal": verdicts.iter().find(|v| v.claim_id.is_none()).map(|v| v.code.to_string()).unwrap_or_else(|| "V6".to_string()),
        "score": confidence.value,
        "affirmations": claims_json,
        "sources": sources_json,
        "preuves": evidences_json,
        "explication": explanation,
        "limites": ["Heuristique, non probabiliste", "Dépend de la qualité des sources"],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compute_confidence() {
        let verdicts = vec![
            VerdictResult { claim_id: None, code: VerdictCode::V1, explication: "".to_string(), limites: vec![] },
            VerdictResult { claim_id: Some(Uuid::new_v4()), code: VerdictCode::V2, explication: "".to_string(), limites: vec![] },
        ];

        let sources = vec![
            SearchResult { id: Uuid::new_v4(), url: "".to_string(), domaine: "gouvernement.fr".to_string(), niveau: SourceLevel::N1, titre: "".to_string(), date_publication: None, extrait: "".to_string(), content_hash: "".to_string(), consulted_at: Utc::now() },
            SearchResult { id: Uuid::new_v4(), url: "".to_string(), domaine: "lemonde.fr".to_string(), niveau: SourceLevel::N2, titre: "".to_string(), date_publication: None, extrait: "".to_string(), content_hash: "".to_string(), consulted_at: Utc::now() },
        ];

        let confidence = compute_confidence(&verdicts, &sources);
        assert!(confidence.value > 50);
        assert_eq!(confidence.label, "Élevé");
    }
}
