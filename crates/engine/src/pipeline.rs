//! Rust. Enchaîne normalisation, extraction, recherche, règles et ancrage.
//! Les fonctions sont vides tant que le pipeline n'est pas branché à PostgreSQL.
//! Le verdict du module 6 s'obtient par `proofnews_verdict::evaluate`.
//! Rust. Pipeline complet d'analyse ProofNews.
//! Enchaîne : ingestion → extraction → recherche → confrontation → verdict → ancrage (M9)
//! Avec journal d'audit (M10) et intégration RTK.

use crate::audit::{events, AuditEvent, AuditLogger};
use crate::db::{AnalysisPatch, ClaimedJob, Db};
use crate::ingest::{
    ffmpeg_extract, inspect_image, inspect_video, media_document, normalize_submission,
    normalized_from_notes, ContentType,
};
use proofnews_canonical::analysis_hash;
use crate::chain::{AnchorResult, ChainService, SubstrateConfig, VerificationResult};
use crate::ingest::NormalizedContent;
use crate::llm::{extract_claims, confront_sources, redact_explanation, LlmClient, LlmConfig, Evidence};
use crate::search::{search_claims, SearchClient, SearchConfig, SearchResult, SourceLevel};
use proofnews_verdict::{ConfidenceScore, VerdictCode, VerdictResult};
use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use hex;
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

pub type JobPayload = AnalysisJob;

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

/// Exécute le pipeline principal : claim Supabase, puis analyse.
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

    let db = Db::from_env().map_err(|err| anyhow::anyhow!(err))?;
    let _guard = &semaphore;

    loop {
        match db.claim_job().await {
            Ok(None) => tokio::time::sleep(tokio::time::Duration::from_secs(2)).await,
            Ok(Some(job)) => {
                let analysis_id = job.analysis_id.clone();
                if let Err(e) = process_claimed_job(
                    &db,
                    &job,
                    &config,
                    &llm_client,
                    &search_client,
                    &chain_service,
                    &audit_logger,
                )
                .await
                {
                    error!("Erreur pipeline {analysis_id}: {e}");
                    let _ = db.fail_analysis(&analysis_id, &e.to_string()).await;
                    audit_logger.log_simple(crate::audit::AuditAction::AnalysisFailed, Some("system"));
                }
            }
            Err(e) => {
                error!("File d'analyses indisponible: {e}");
                tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
            }
        }
    }
}

pub async fn process_claimed_job(
    db: &Db,
    job: &ClaimedJob,
    config: &PipelineConfig,
    llm_client: &Arc<LlmClient>,
    search_client: &Arc<SearchClient>,
    chain_service: &Arc<ChainService>,
    audit_logger: &AuditLogger,
) -> Result<AnalysisResult> {
    let analysis_id = Uuid::parse_str(&job.analysis_id).context("analysis_id")?;
    let kind = match job.content_type.as_str() {
        "LIEN" => ContentType::Lien,
        "IMAGE" => ContentType::Image,
        "VIDEO" => ContentType::Video,
        _ => ContentType::Texte,
    };
    let (normalized, indirect_media) = prepare_content(
        kind,
        job,
        db,
        llm_client,
    )
    .await?;
    persist_normalization(db, job, &normalized).await?;
    execute_analysis(
        Some(db),
        analysis_id,
        normalized,
        indirect_media,
        config,
        llm_client,
        search_client,
        chain_service,
        audit_logger,
    )
    .await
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
    let normalized = NormalizedContent {
        text: "Contenu d'exemple pour test du pipeline ProofNews.".to_string(),
        language: "fr".to_string(),
        metadata: HashMap::new(),
        content_hash_bytes: vec![0u8; 32],
    };
    execute_analysis(
        None,
        analysis_id,
        normalized,
        false,
        config,
        llm_client,
        search_client,
        chain_service,
        audit_logger,
    )
    .await
}

async fn prepare_content(
    kind: ContentType,
    job: &ClaimedJob,
    db: &Db,
    llm_client: &LlmClient,
) -> Result<(NormalizedContent, bool)> {
    if !matches!(kind, ContentType::Image | ContentType::Video) {
        let normalized = normalize_submission(
            kind,
            job.url_normalisee.as_deref(),
            job.texte.as_deref(),
            job.contexte.as_deref(),
        )
        .await?
        .normalized;
        return Ok((normalized, false));
    }
    let path = db
        .storage_path(&job.submission_id)
        .await
        .map_err(|err| anyhow::anyhow!("{err}"))?
        .context("fichier introuvable")?;
    let bytes = db
        .download_object(&path)
        .await
        .map_err(|err| anyhow::anyhow!("{err}"))?;
    let caption = job.texte.clone().unwrap_or_default();
    let contexte = job.contexte.clone().unwrap_or_default();
    if kind == ContentType::Image {
        let facts = inspect_image(&bytes)?;
        let observation = llm_client
            .describe_image(&bytes, &facts.mime, &caption)
            .await
            .unwrap_or_else(|err| format!("Description multimodale indisponible ({err})."));
        let text = media_document("Image", &facts.notes, &caption, &contexte, &observation, &[]);
        return Ok((normalized_from_notes(text), true));
    }
    let facts = inspect_video(&bytes)?;
    let mut warnings = Vec::new();
    let (audio, frames) = ffmpeg_extract(&bytes, &facts.extension);
    let mut observation = String::new();
    if let Some(wav) = audio {
        match llm_client.transcribe_audio(&wav).await {
            Ok(texte) => observation = format!("Transcription audio : {texte}"),
            Err(err) => warnings.push(format!("La transcription a échoué ({err}).")),
        }
    } else {
        warnings.push("ffmpeg est absent : audio et images clés non extraits.".into());
    }
    for (index, frame) in frames.iter().enumerate() {
        match llm_client.describe_image(frame, "image/jpeg", "").await {
            Ok(texte) => observation.push_str(&format!("\nImage clé {} : {texte}", index + 1)),
            Err(_) => warnings.push(format!("Image clé {} non décrite.", index + 1)),
        }
    }
    if observation.trim().is_empty() && caption.trim().is_empty() {
        anyhow::bail!(
            "Vidéo inexploitable. Ajoutez la transcription, ou installez ffmpeg pour extraire l'audio."
        );
    }
    let text = media_document("Vidéo", &facts.notes, &caption, &contexte, &observation, &warnings);
    Ok((normalized_from_notes(text), true))
}

async fn execute_analysis(
    db: Option<&Db>,
    analysis_id: Uuid,
    normalized: NormalizedContent,
    indirect_media: bool,
    config: &PipelineConfig,
    llm_client: &Arc<LlmClient>,
    search_client: &Arc<SearchClient>,
    chain_service: &Arc<ChainService>,
    audit_logger: &AuditLogger,
) -> Result<AnalysisResult> {
    let correlation_id = analysis_id.to_string();

    info!("Début traitement analyse: {}", analysis_id);
    audit_logger.log(
        AuditEvent::new(crate::audit::AuditAction::AnalysisStarted, Some("system".to_string()))
            .with_cible(analysis_id.to_string())
            .with_correlation(correlation_id.clone())
    );

    update_stage(db, analysis_id, AnalysisStage::Reception).await;
    audit_logger.log(events::analysis_submitted(
        &analysis_id.to_string(),
        "user-123",
        "TEXTE"
    ).with_correlation(correlation_id.clone()));

    update_stage(db, analysis_id, AnalysisStage::Extraction).await;
    let claims = extract_claims(llm_client, &normalized.text, &normalized.language).await?;
    audit_logger.log(
        AuditEvent::new(crate::audit::AuditAction::ExtractionCompleted, Some("system".to_string()))
            .with_cible(analysis_id.to_string())
            .with_details(json!({ "claims_count": claims.len() }))
            .with_correlation(correlation_id.clone())
    );

    if claims.is_empty() {
        let result = AnalysisResult {
            analysis_id,
            statut: AnalysisStage::Termine,
            langue: normalized.language,
            modele: config.llm.model.clone(),
            version_invite: config.llm.prompt_version.clone(),
            claims: vec![],
            sources: vec![],
            verdicts: vec![],
            verdict_global: VerdictCode::V6,
            score_confiance: ConfidenceScore { value: 0, label: "Sans objet".into() },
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
        };
        if let Some(db) = db {
            db.insert(
                "verdicts",
                &json!([{
                    "analysis_id": analysis_id,
                    "claim_id": null,
                    "code": "V6",
                    "explication": result.explication,
                    "limites": "Pas d'affirmation vérifiable"
                }]),
            )
            .await
            .map_err(|err| anyhow::anyhow!("{err}"))?;
            finish_analysis(db, &result, "VERDICT_PRODUIT", "TERMINE").await?;
        }
        return Ok(result);
    }

    // Étape 3: Recherche documentaire (M5)
    update_stage(db, analysis_id, AnalysisStage::Recherche).await;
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
    update_stage(db, analysis_id, AnalysisStage::Confrontation).await;
    let mut evidences = Vec::new();

    for claim in &claims {
        if claim.verifiable {
            let sources = claim_sources.get(&claim.id).cloned().unwrap_or_default();
            if sources.is_empty() {
                continue;
            }
            let mut claim_evidences = confront_sources(llm_client, &claim.texte, &sources).await?;
            for evidence in &mut claim_evidences {
                evidence.claim_id = claim.id;
            }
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
    update_stage(db, analysis_id, AnalysisStage::Verdict).await;
    let (verdict_results, confidence) = compute_verdict(&claims, &evidences, &all_sources, indirect_media);
    let verdict_global = verdict_results.iter()
        .find(|v| v.claim_id.is_none())
        .map(|v| v.code)
        .unwrap_or(VerdictCode::V6);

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
    update_stage(db, analysis_id, AnalysisStage::Ancrage).await;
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

    let claim_rows = json!(claims.iter().map(|claim| json!({
        "id": claim.id,
        "analysis_id": analysis_id,
        "texte": claim.texte,
        "verifiable": claim.verifiable,
        "rang": claim.rang,
        "centrale": claim.centrale,
    })).collect::<Vec<_>>());
    let source_rows = json!(all_sources.iter().map(|source| json!({
        "id": source.id,
        "analysis_id": analysis_id,
        "url": source.url,
        "domaine": source.domaine,
        "niveau": source.niveau.to_string(),
        "titre": source.titre,
        "date_publication": source.date_publication,
        "extrait_conserve": source.extrait,
        "empreinte_texte": source.content_hash,
        "consultee_le": source.consulted_at,
    })).collect::<Vec<_>>());
    let evidence_rows = json!(evidences.iter().map(|evidence| json!({
        "claim_id": evidence.claim_id,
        "source_id": evidence.source_id,
        "relation": evidence.relation.to_string(),
        "extrait": evidence.extrait,
    })).collect::<Vec<_>>());
    let verdict_rows = json!(verdict_results.iter().map(|verdict| json!({
        "analysis_id": analysis_id,
        "claim_id": verdict.claim_id,
        "code": verdict.code.to_string(),
        "explication": verdict.explication,
        "limites": verdict.limites.join(" "),
    })).collect::<Vec<_>>());

    let ancrage_reel = anchor_result.success
        && anchor_result
            .tx_hash
            .as_deref()
            .is_some_and(|hash| !hash.contains("mock"));
    let result = AnalysisResult {
        analysis_id,
        statut: if ancrage_reel { AnalysisStage::Termine } else { AnalysisStage::Ancrage },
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
        cause_echec: if ancrage_reel { None } else { anchor_result.error.clone() },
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

    if let Some(db) = db {
        persist_result(db, &result, &claim_rows, &source_rows, &evidence_rows, &verdict_rows, &canonical_doc, ancrage_reel).await?;
    }

    info!("Analyse {} terminée: {:?}", analysis_id, result.statut);
    Ok(result)
}

async fn persist_normalization(
    db: &Db,
    job: &ClaimedJob,
    normalized: &NormalizedContent,
) -> Result<()> {
    if matches!(job.content_type.as_str(), "LIEN" | "IMAGE" | "VIDEO") && !normalized.text.is_empty() {
        db.patch_submission_text(&job.submission_id, &normalized.text)
            .await
            .map_err(|err| anyhow::anyhow!("{err}"))?;
    }
    let signaux = normalized
        .metadata
        .get("signaux_alerte")
        .map(|raw| {
            raw.split(',')
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .filter(|items| !items.is_empty());
    let domaine = normalized
        .metadata
        .get("domaine")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    let niveau = if let Some(domaine) = &domaine {
        Some(db.domain_level(domaine).await.map_err(|err| anyhow::anyhow!("{err}"))?)
    } else {
        None
    };
    db.patch_analysis(
        &job.analysis_id,
        &AnalysisPatch {
            langue: Some(normalized.language.clone()),
            signaux_alerte: signaux,
            domaine_source: domaine,
            niveau_domaine: niveau,
            ..AnalysisPatch::empty()
        },
    )
    .await
    .map_err(|err| anyhow::anyhow!("{err}"))
}

async fn update_stage(db: Option<&Db>, analysis_id: Uuid, stage: AnalysisStage) {
    info!("Analyse {analysis_id}: étape -> {stage}");
    let Some(db) = db else { return };
    let etape = match stage {
        AnalysisStage::Reception => "RECEPTION",
        AnalysisStage::Extraction => "EXTRACTION",
        AnalysisStage::Recherche => "RECHERCHE",
        AnalysisStage::Confrontation => "CONFRONTATION",
        AnalysisStage::Verdict => "VERDICT",
        AnalysisStage::Ancrage => "ANCRAGE",
        AnalysisStage::Termine => "TERMINE",
        AnalysisStage::Echec => "ECHEC",
    };
    if let Err(err) = db
        .patch_analysis(
            &analysis_id.to_string(),
            &AnalysisPatch {
                etape: Some(etape.into()),
                statut: Some("EN_COURS".into()),
                ..AnalysisPatch::empty()
            },
        )
        .await
    {
        warn!("étape non enregistrée: {err}");
    }
}

fn compute_verdict(
    claims: &[crate::llm::ExtractedClaim],
    evidences: &[Evidence],
    sources: &[SearchResult],
    indirect_media: bool,
) -> (Vec<VerdictResult>, ConfidenceScore) {
    use crate::llm::EvidenceRelation;
    use proofnews_verdict::{
        evaluate, AnalysisInput, ClaimInput, ConfidenceLabel, Evidence as RuleEvidence, Relation, Reliability,
    };

    let inputs = claims
        .iter()
        .map(|claim| ClaimInput {
            id: claim.id.to_string(),
            verifiable: claim.verifiable,
            centrale: claim.centrale,
            opinion_or_prediction: !claim.verifiable,
            language_unsupported: false,
            critical_service_failed: false,
            llm_proposal: None,
            evidences: evidences
                .iter()
                .filter(|evidence| evidence.claim_id == claim.id)
                .filter_map(|evidence| {
                    let source = sources.iter().find(|source| source.id == evidence.source_id)?;
                    Some(RuleEvidence {
                        source_id: source.id.to_string(),
                        domain: source.domaine.clone(),
                        dispatch_id: None,
                        level: match source.niveau {
                            SourceLevel::N1 => Reliability::N1,
                            SourceLevel::N2 => Reliability::N2,
                            SourceLevel::N3 => Reliability::N3,
                            SourceLevel::N4 => Reliability::N4,
                        },
                        relation: match evidence.relation {
                            EvidenceRelation::Soutient => Relation::Soutient,
                            EvidenceRelation::Contredit => Relation::Contredit,
                            EvidenceRelation::Nuance => Relation::Nuance,
                            EvidenceRelation::SansRapport => Relation::SansRapport,
                            EvidenceRelation::NonEvaluee => Relation::NonEvaluee,
                        },
                        excerpt: evidence.extrait.clone(),
                        source_text: source.extrait.clone(),
                    })
                })
                .collect(),
        })
        .collect();

    let evaluated = evaluate(&AnalysisInput {
        claims: inputs,
        indirect_media,
        coverage: None,
        freshness: None,
    });

    let mut results = Vec::new();
    for claim in &evaluated.claims {
        let claim_id = Uuid::parse_str(&claim.id).ok();
        let explication = if claim.missing.is_empty() {
            format!("Verdict {} produit par les règles de confrontation.", claim.code)
        } else {
            claim
                .missing
                .iter()
                .map(|reason| reason.message())
                .collect::<Vec<_>>()
                .join(" ")
        };
        results.push(VerdictResult {
            claim_id,
            code: claim.code,
            explication,
            limites: vec!["Basé sur les sources accessibles au moment de l'analyse".into()],
        });
    }
    let explication = if evaluated.missing.is_empty() {
        format!("Verdict global {}.", evaluated.global)
    } else {
        evaluated
            .missing
            .iter()
            .map(|reason| reason.message())
            .collect::<Vec<_>>()
            .join(" ")
    };
    results.push(VerdictResult {
        claim_id: None,
        code: evaluated.global,
        explication,
        limites: vec!["Verdict heuristique, non probabiliste".into()],
    });
    let label = match evaluated.confidence.label {
        ConfidenceLabel::Faible => "Faible",
        ConfidenceLabel::Moyen => "Moyen",
        ConfidenceLabel::Eleve => "Élevé",
        ConfidenceLabel::SansObjet => "Sans objet",
    };
    (
        results,
        ConfidenceScore {
            value: evaluated.confidence.raw_score,
            label: label.to_string(),
        },
    )
}

async fn persist_result(
    db: &Db,
    result: &AnalysisResult,
    claim_rows: &Value,
    source_rows: &Value,
    evidence_rows: &Value,
    verdict_rows: &Value,
    document: &Value,
    ancrage_reel: bool,
) -> Result<()> {
    db.insert("claims", claim_rows).await.map_err(|err| anyhow::anyhow!("{err}"))?;
    db.insert("sources", source_rows).await.map_err(|err| anyhow::anyhow!("{err}"))?;
    db.insert("evidences", evidence_rows).await.map_err(|err| anyhow::anyhow!("{err}"))?;
    db.insert("verdicts", verdict_rows).await.map_err(|err| anyhow::anyhow!("{err}"))?;
    let fingerprint_id = Uuid::new_v4();
    db.insert(
        "fingerprints",
        &json!([{
            "id": fingerprint_id,
            "analysis_id": result.analysis_id,
            "analysis_hash": result.analysis_hash,
            "content_hash": result.content_hash,
            "document": document,
        }]),
    )
    .await
    .map_err(|err| anyhow::anyhow!("{err}"))?;
    if ancrage_reel {
        if let Some(anchor) = &result.anchor_result {
            db.insert(
                "chain_txs",
                &json!([{
                    "fingerprint_id": fingerprint_id,
                    "reseau": "sepolia",
                    "chain_id": 11155111,
                    "contrat": std::env::var("CONTRACT_ADDRESS").unwrap_or_else(|_| "non-configure".into()),
                    "tx_hash": anchor.tx_hash,
                    "bloc": anchor.block_number,
                    "statut": "CONFIRMED",
                }]),
            )
            .await
            .map_err(|err| anyhow::anyhow!("{err}"))?;
        }
    }
    let (statut, etape) = if ancrage_reel {
        ("ANCREE", "TERMINE")
    } else {
        ("ANCRAGE_EN_ATTENTE", "ANCRAGE")
    };
    finish_analysis(db, result, statut, etape).await
}

async fn finish_analysis(db: &Db, result: &AnalysisResult, statut: &str, etape: &str) -> Result<()> {
    let libelle = match result.score_confiance.label.as_str() {
        "Faible" => "FAIBLE",
        "Moyen" => "MOYEN",
        "Sans objet" => "SANS_OBJET",
        _ => "ELEVE",
    };
    db.patch_raw(
        "analyses",
        &result.analysis_id.to_string(),
        &json!({
            "statut": statut,
            "etape": etape,
            "langue": result.langue,
            "modele": result.modele,
            "version_invite": result.version_invite,
            "score_confiance": result.score_confiance.value,
            "libelle_confiance": libelle,
            "terminee_le": result.terminee_le,
            "cause_echec": result.cause_echec,
        }),
    )
    .await
    .map_err(|err| anyhow::anyhow!("{err}"))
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
