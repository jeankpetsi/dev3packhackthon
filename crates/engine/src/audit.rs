//! Rust. Journal d'audit pour M10 (BF-020).
//! Écriture côté moteur Rust pour tracer les opérations critiques.

use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use tokio::sync::mpsc;
use tracing::{error, info, warn};

/// Types d'événements d'audit (alignés avec la table `audit_events`)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AuditAction {
    // Auth & Comptes
    UserRegister,
    UserLogin,
    UserLogout,
    UserLoginFailed,
    UserLocked,
    UserProfileUpdate,
    UserDelete,
    UserExportData,

    // Analyses
    AnalysisSubmitted,
    AnalysisStarted,
    AnalysisCompleted,
    AnalysisFailed,
    AnalysisRetried,
    AnalysisDeleted,
    AnalysisShared,
    ShareRevoked,

    // Pipeline
    ExtractionCompleted,
    SearchCompleted,
    ConfrontationCompleted,
    VerdictComputed,
    ConfidenceScored,
    ExplanationGenerated,

    // Blockchain (M9)
    AnchorSubmitted,
    AnchorConfirmed,
    AnchorFailed,
    IntegrityVerified,
    IntegrityFailed,

    // Admin (M10)
    AdminUpdateUser,
    AdminUpsertDomain,
    AdminDeleteDomain,
    AdminViewAudit,
    PromoteToAdmin,
    SetUserStatus,

    // Contestation (M10)
    ReportVerdict,
    AnnotateReport,
    ResolveReport,
    CreateAnalysisVersion,

    // Coûts & Quotas
    QuotaExceeded,
    CostThresholdReached,

    // Sécurité
    SsrfBlocked,
    InvalidToken,
    RateLimited,
}

impl std::fmt::Display for AuditAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = serde_json::to_string(self).unwrap_or_default();
        write!(f, "{}", s.trim_matches('"'))
    }
}

/// Événement d'audit structuré
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEvent {
    pub action: AuditAction,
    pub acteur_id: Option<String>,  // UUID utilisateur ou "system"
    pub cible: Option<String>,      // ID de la ressource concernée
    pub details: Option<Value>,     // Données contextuelles (JSON)
    pub horodate: DateTime<Utc>,
    pub correlation_id: Option<String>, // Pour tracer une requête complète
}

impl AuditEvent {
    pub fn new(action: AuditAction, acteur_id: Option<String>) -> Self {
        Self {
            action,
            acteur_id,
            cible: None,
            details: None,
            horodate: Utc::now(),
            correlation_id: None,
        }
    }

    pub fn with_cible(mut self, cible: String) -> Self {
        self.cible = Some(cible);
        self
    }

    pub fn with_details(mut self, details: Value) -> Self {
        self.details = Some(details);
        self
    }

    pub fn with_correlation(mut self, correlation_id: String) -> Self {
        self.correlation_id = Some(correlation_id);
        self
    }
}

/// Configuration du logger d'audit
#[derive(Debug, Clone)]
pub struct AuditConfig {
    pub enabled: bool,
    pub supabase_url: String,
    pub service_role_key: String,
    pub batch_size: usize,
    pub flush_interval_ms: u64,
    pub local_fallback_path: Option<String>,
}

impl Default for AuditConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            supabase_url: std::env::var("SUPABASE_URL").unwrap_or_default(),
            service_role_key: std::env::var("SUPABASE_SERVICE_ROLE").unwrap_or_default(),
            batch_size: 50,
            flush_interval_ms: 5000,
            local_fallback_path: Some(
                std::env::temp_dir()
                    .join("proofnews_audit_fallback.jsonl")
                    .to_string_lossy()
                    .into_owned(),
            ),
        }
    }
}

/// Client d'audit asynchrone avec batching et fallback local
pub struct AuditLogger {
    config: AuditConfig,
    sender: mpsc::UnboundedSender<AuditEvent>,
    _handle: tokio::task::JoinHandle<()>,
}

impl AuditLogger {
    /// Crée un nouveau logger d'audit
    pub fn new(config: AuditConfig) -> Self {
        let (sender, mut receiver) = mpsc::unbounded_channel::<AuditEvent>();

        let config_clone = config.clone();
        let handle = tokio::spawn(async move {
            Self::run_writer(config_clone, &mut receiver).await;
        });

        Self {
            config,
            sender,
            _handle: handle,
        }
    }

    /// Envoie un événement (non-bloquant)
    pub fn log(&self, event: AuditEvent) {
        if self.config.enabled {
            let _ = self.sender.send(event);
        }
    }

    /// Envoie un événement simple
    pub fn log_simple(&self, action: AuditAction, acteur_id: Option<&str>) {
        self.log(AuditEvent::new(action, acteur_id.map(|s| s.to_string())));
    }

    /// Boucle d'écriture vers Supabase avec batching
    async fn run_writer(config: AuditConfig, receiver: &mut mpsc::UnboundedReceiver<AuditEvent>) {
        let mut buffer: Vec<AuditEvent> = Vec::with_capacity(config.batch_size);
        let mut flush_interval = tokio::time::interval(
            tokio::time::Duration::from_millis(config.flush_interval_ms)
        );

        let client = if !config.supabase_url.is_empty() && !config.service_role_key.is_empty() {
            Some(reqwest::Client::new())
        } else {
            warn!("Audit: Configuration Supabase manquante, fallback local seulement");
            None
        };

        loop {
            tokio::select! {
                // Nouvel événement
                event = receiver.recv() => {
                    match event {
                        Some(e) => buffer.push(e),
                        None => break, // Canal fermé
                    }

                    // Flush si buffer plein
                    if buffer.len() >= config.batch_size {
                        Self::flush_buffer(&config, &client, &mut buffer).await;
                    }
                }

                // Flush périodique
                _ = flush_interval.tick() => {
                    if !buffer.is_empty() {
                        Self::flush_buffer(&config, &client, &mut buffer).await;
                    }
                }
            }
        }

        // Flush final à l'arrêt
        if !buffer.is_empty() {
            Self::flush_buffer(&config, &client, &mut buffer).await;
        }
    }

    /// Écrit le buffer vers Supabase ou fallback local
    async fn flush_buffer(
        config: &AuditConfig,
        client: &Option<reqwest::Client>,
        buffer: &mut Vec<AuditEvent>,
    ) {
        if buffer.is_empty() {
            return;
        }

        let events: Vec<_> = buffer.drain(..).collect();

        // Tentative Supabase
        if let Some(http_client) = client {
            let payload: Vec<_> = events.iter().map(|e| {
                serde_json::json!({
                    "acteur_id": e.acteur_id,
                    "action": e.action.to_string(),
                    "cible": e.cible,
                    "details": e.details,
                    "horodate": e.horodate.to_rfc3339(),
                })
            }).collect();

            match http_client
                .post(format!("{}/rest/v1/audit_events", config.supabase_url))
                .header("apikey", &config.service_role_key)
                .header("Authorization", format!("Bearer {}", config.service_role_key))
                .header("Content-Type", "application/json")
                .header("Prefer", "return=minimal")
                .json(&payload)
                .send()
                .await
            {
                Ok(resp) if resp.status().is_success() => {
                    info!("Audit: {} événements écrits", events.len());
                    return;
                }
                Ok(resp) => {
                    warn!("Audit: Échec écriture Supabase ({}), fallback local", resp.status());
                }
                Err(e) => {
                    warn!("Audit: Erreur réseau Supabase: {}, fallback local", e);
                }
            }
        }

        // Fallback local (JSONL)
        if let Some(path) = &config.local_fallback_path {
            if let Err(e) = Self::write_local_fallback(path, &events).await {
                error!("Audit: Échec écriture fallback local: {}", e);
            }
        }
    }

    /// Écrit les événements en local (JSON Lines)
    async fn write_local_fallback(path: &str, events: &[AuditEvent]) -> Result<()> {
        use tokio::fs::OpenOptions;
        use tokio::io::{AsyncWriteExt, BufWriter};

        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .await?;

        let mut writer = BufWriter::new(file);

        for event in events {
            let line = serde_json::to_string(event)?;
            writer.write_all(line.as_bytes()).await?;
            writer.write_all(b"\n").await?;
        }

        writer.flush().await?;
        Ok(())
    }
}

/// Helper pour créer des événements d'audit standards
pub mod events {
    use super::*;
    use serde_json::json;

    pub fn analysis_submitted(analysis_id: &str, user_id: &str, content_type: &str) -> AuditEvent {
        AuditEvent::new(AuditAction::AnalysisSubmitted, Some(user_id.to_string()))
            .with_cible(analysis_id.to_string())
            .with_details(json!({ "content_type": content_type }))
    }

    pub fn analysis_completed(analysis_id: &str, verdict: &str, confidence: u8) -> AuditEvent {
        AuditEvent::new(AuditAction::AnalysisCompleted, None)
            .with_cible(analysis_id.to_string())
            .with_details(json!({ "verdict": verdict, "confidence": confidence }))
    }

    pub fn analysis_failed(analysis_id: &str, cause: &str) -> AuditEvent {
        AuditEvent::new(AuditAction::AnalysisFailed, None)
            .with_cible(analysis_id.to_string())
            .with_details(json!({ "cause": cause }))
    }

    pub fn anchor_submitted(analysis_id: &str, analysis_hash: &str) -> AuditEvent {
        AuditEvent::new(AuditAction::AnchorSubmitted, Some("system".to_string()))
            .with_cible(analysis_id.to_string())
            .with_details(json!({ "analysis_hash": analysis_hash }))
    }

    pub fn anchor_confirmed(analysis_id: &str, tx_hash: &str, block_number: u64) -> AuditEvent {
        AuditEvent::new(AuditAction::AnchorConfirmed, Some("system".to_string()))
            .with_cible(analysis_id.to_string())
            .with_details(json!({ "tx_hash": tx_hash, "block_number": block_number }))
    }

    pub fn anchor_failed(analysis_id: &str, error: &str, retry: u32) -> AuditEvent {
        AuditEvent::new(AuditAction::AnchorFailed, Some("system".to_string()))
            .with_cible(analysis_id.to_string())
            .with_details(json!({ "error": error, "retry": retry }))
    }

    pub fn integrity_verified(analysis_id: &str, status: &str) -> AuditEvent {
        AuditEvent::new(AuditAction::IntegrityVerified, None)
            .with_cible(analysis_id.to_string())
            .with_details(json!({ "status": status }))
    }

    pub fn report_submitted(report_id: &str, analysis_id: &str, user_id: &str, category: &str) -> AuditEvent {
        AuditEvent::new(AuditAction::ReportVerdict, Some(user_id.to_string()))
            .with_cible(report_id.to_string())
            .with_details(json!({ "analysis_id": analysis_id, "category": category }))
    }

    pub fn quota_exceeded(user_id: &str, current: u32, limit: u32) -> AuditEvent {
        AuditEvent::new(AuditAction::QuotaExceeded, Some(user_id.to_string()))
            .with_details(json!({ "current": current, "limit": limit }))
    }

    pub fn llm_divergence(analysis_id: &str, claim_id: &str, code_verdict: &str, llm_verdict: &str) -> AuditEvent {
        AuditEvent::new(AuditAction::VerdictComputed, Some("system".to_string()))
            .with_cible(analysis_id.to_string())
            .with_details(json!({
                "claim_id": claim_id,
                "code_verdict": code_verdict,
                "llm_verdict": llm_verdict,
                "resolution": "CODE_WINS"
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_audit_logger_basic() {
        let path = std::env::temp_dir().join("proofnews_test_audit.jsonl");
        let _ = tokio::fs::remove_file(&path).await;
        let config = AuditConfig {
            enabled: true,
            supabase_url: "".to_string(),
            service_role_key: "".to_string(),
            batch_size: 10,
            flush_interval_ms: 100,
            local_fallback_path: Some(path.to_string_lossy().to_string()),
        };

        let logger = AuditLogger::new(config);

        logger.log_simple(AuditAction::AnalysisSubmitted, Some("user-123"));
        logger.log(
            AuditEvent::new(AuditAction::AnchorConfirmed, Some("system".to_string()))
                .with_cible("analysis-456".to_string())
                .with_details(serde_json::json!({ "tx_hash": "0xabc" }))
        );

        // Attendre le flush
        tokio::time::sleep(tokio::time::Duration::from_millis(200)).await;

        // Vérifier le fichier local
        let content = tokio::fs::read_to_string(&path).await.unwrap();
        let lines: Vec<&str> = content.lines().collect();
        assert_eq!(lines.len(), 2);
    }
}