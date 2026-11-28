//! RTK (Rust Token Killer) Integration pour ProofNews Engine
//!
//! Ce module fournit l'intégration avec RTK pour :
//! 1. CLI Proxy transparent (rtk wrap des commandes)
//! 2. Runtime library pour logging token-efficient
//! 3. Development tooling (build, test, deploy via RTK)
//!
//! Usage:
//! - En développement : `rtk cargo build`, `rtk cargo test`
//! - En production : Le binaire `proofnews-engine` peut être wrappé via hook RTK
//! - Runtime : `RtkLogger` pour logs structurés sans overhead token

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Instant;
use tracing::{debug, error, info, warn};

/// Configuration RTK
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RtkConfig {
    /// Activer l'intégration RTK
    pub enabled: bool,
    /// Chemin vers le binaire RTK (défaut: "rtk" dans PATH)
    pub binary_path: String,
    /// Mode d'opération
    pub mode: RtkMode,
    /// Filtres de commandes à wrapper automatiquement
    pub auto_wrap_commands: Vec<String>,
    /// Seuils d'alerte token (pour le mode runtime)
    pub token_warning_threshold: u64,
    /// Export des métriques RTK
    pub metrics_export_path: Option<PathBuf>,
}

impl Default for RtkConfig {
    fn default() -> Self {
        Self {
            enabled: std::env::var("RTK_ENABLED").unwrap_or_else(|_| "true".to_string()) == "true",
            binary_path: std::env::var("RTK_BINARY").unwrap_or_else(|_| "rtk".to_string()),
            mode: RtkMode::Auto,
            auto_wrap_commands: vec![
                "cargo".to_string(),
                "npm".to_string(),
                "node".to_string(),
                "docker".to_string(),
                "kubectl".to_string(),
            ],
            token_warning_threshold: 100_000,
            metrics_export_path: None,
        }
    }
}

/// Modes d'intégration RTK
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RtkMode {
    /// Proxy CLI uniquement (hook transparent)
    CliProxy,
    /// Bibliothèque runtime dans le binaire
    Runtime,
    /// Les deux
    Both,
    /// Détection automatique selon l'environnement
    Auto,
}

/// Résultat d'exécution via RTK
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RtkExecutionResult {
    pub command: String,
    pub args: Vec<String>,
    pub exit_code: i32,
    pub duration_ms: u64,
    pub tokens_saved: Option<u64>,
    pub tokens_used: Option<u64>,
    pub stdout_truncated: bool,
    pub stderr_truncated: bool,
}

/// Client RTK pour exécution de commandes via proxy
pub struct RtkClient {
    config: RtkConfig,
}

impl RtkClient {
    /// Crée un nouveau client RTK
    pub fn new(config: RtkConfig) -> Self {
        Self { config }
    }

    /// Vérifie si RTK est disponible
    pub async fn check_available(&self) -> Result<bool> {
        let output = Command::new(&self.config.binary_path)
            .arg("--version")
            .output()?;

        Ok(output.status.success())
    }

    /// Exécute une commande via RTK (mode CLI Proxy)
    pub async fn execute(&self, command: &str, args: &[&str]) -> Result<RtkExecutionResult> {
        if !self.config.enabled || self.config.mode == RtkMode::Runtime {
            return self.execute_direct(command, args).await;
        }

        let start = Instant::now();
        let mut rtk_args = vec!["proxy".to_string(), command.to_string()];
        rtk_args.extend(args.iter().map(|s| s.to_string()));

        let mut cmd = Command::new(&self.config.binary_path);
        cmd.args(&rtk_args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let output = cmd.output()?;
        let duration_ms = start.elapsed().as_millis() as u64;

        // Parser la sortie RTK pour extraire les métriques de tokens
        let (tokens_saved, tokens_used) = self.parse_rtk_metrics(&output.stdout);

        Ok(RtkExecutionResult {
            command: command.to_string(),
            args: args.iter().map(|s| s.to_string()).collect(),
            exit_code: output.status.code().unwrap_or(-1),
            duration_ms,
            tokens_saved,
            tokens_used,
            stdout_truncated: output.stdout.len() > 10_000,
            stderr_truncated: output.stderr.len() > 10_000,
        })
    }

    /// Exécution directe sans RTK (fallback)
    async fn execute_direct(&self, command: &str, args: &[&str]) -> Result<RtkExecutionResult> {
        let start = Instant::now();
        let mut cmd = Command::new(command);
        cmd.args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let output = cmd.output()?;
        let duration_ms = start.elapsed().as_millis() as u64;

        Ok(RtkExecutionResult {
            command: command.to_string(),
            args: args.iter().map(|s| s.to_string()).collect(),
            exit_code: output.status.code().unwrap_or(-1),
            duration_ms,
            tokens_saved: None,
            tokens_used: None,
            stdout_truncated: false,
            stderr_truncated: false,
        })
    }

    /// Parse les métriques RTK depuis la sortie
    fn parse_rtk_metrics(&self, stdout: &[u8]) -> (Option<u64>, Option<u64>) {
        // RTK ajoute des métriques en fin de sortie (format JSON ou texte)
        // Exemple: "RTK_METRICS: {\"tokens_saved\": 12345, \"tokens_used\": 678}"
        let stdout_str = String::from_utf8_lossy(stdout);

        for line in stdout_str.lines().rev().take(10) {
            if line.contains("RTK_METRICS:") || line.contains("rtk_metrics:") {
                if let Some(json_start) = line.find('{') {
                    if let Ok(value) = serde_json::from_str::<serde_json::Value>(&line[json_start..]) {
                        let saved = value.get("tokens_saved").and_then(|v| v.as_u64());
                        let used = value.get("tokens_used").and_then(|v| v.as_u64());
                        return (saved, used);
                    }
                }
            }
        }

        (None, None)
    }

    /// Wrapper cargo build via RTK
    pub async fn cargo_build(&self, args: &[&str]) -> Result<RtkExecutionResult> {
        self.execute("cargo", &["build", &args.join(" ")]).await
    }

    /// Wrapper cargo test via RTK
    pub async fn cargo_test(&self, args: &[&str]) -> Result<RtkExecutionResult> {
        self.execute("cargo", &["test", &args.join(" ")]).await
    }

    /// Wrapper npm via RTK
    pub async fn npm(&self, args: &[&str]) -> Result<RtkExecutionResult> {
        self.execute("npm", args).await
    }

    /// Wrapper docker via RTK
    pub async fn docker(&self, args: &[&str]) -> Result<RtkExecutionResult> {
        self.execute("docker", args).await
    }
}

/// Logger runtime RTK pour logs token-efficient
///
/// Utilise RTK en tant que bibliothèque pour compresser les logs
/// avant de les envoyer à la sortie (stdout, fichier, syslog, etc.)
pub struct RtkLogger {
    config: RtkConfig,
    token_count: std::sync::atomic::AtomicU64,
    compressed_buffer: tokio::sync::Mutex<Vec<u8>>,
}

impl RtkLogger {
    pub fn new(config: RtkConfig) -> Self {
        Self {
            config,
            token_count: std::sync::atomic::AtomicU64::new(0),
            compressed_buffer: tokio::sync::Mutex::new(Vec::new()),
        }
    }

    /// Log un message structuré (compressé via RTK si activé)
    pub async fn log(&self, level: &str, target: &str, message: &str, fields: &[(&str, &str)]) {
        if !self.config.enabled || self.config.mode == RtkMode::CliProxy {
            // Fallback logging standard
            self.log_standard(level, target, message, fields);
            return;
        }

        let entry = serde_json::json!({
            "timestamp": chrono::Utc::now().to_rfc3339(),
            "level": level,
            "target": target,
            "message": message,
            "fields": fields
                .iter()
                .map(|(k, v)| ((*k).to_string(), serde_json::Value::String((*v).to_string())))
                .collect::<serde_json::Map<String, serde_json::Value>>(),
        });

        let entry_str = serde_json::to_string(&entry).unwrap_or_default();
        let tokens = self.estimate_tokens(&entry_str);

        self.token_count.fetch_add(tokens, std::sync::atomic::Ordering::Relaxed);

        // Compression via RTK (simulation - en réalité utiliserait la lib RTK)
        let compressed = self.compress_via_rtk(&entry_str).await;

        let mut buffer = self.compressed_buffer.lock().await;
        buffer.extend_from_slice(&compressed);
        buffer.extend_from_slice(b"\n");

        // Flush périodique
        if buffer.len() > 8192 {
            self.flush_buffer(&mut buffer).await;
        }

        // Alerte si seuil dépassé
        let total = self.token_count.load(std::sync::atomic::Ordering::Relaxed);
        if total > self.config.token_warning_threshold {
            warn!(
                "RTK Logger: Seuil token dépassé ({} > {})",
                total, self.config.token_warning_threshold
            );
        }
    }

    /// Log standard sans compression
    fn log_standard(&self, level: &str, target: &str, message: &str, fields: &[(&str, &str)]) {
        let field_str = fields
            .iter()
            .map(|(k, v)| format!("{}={}", k, v))
            .collect::<Vec<_>>()
            .join(" ");

        match level {
            "ERROR" => error!(target: "rtk", "{target} {message} {field_str}"),
            "WARN" => warn!(target: "rtk", "{target} {message} {field_str}"),
            "INFO" => info!(target: "rtk", "{target} {message} {field_str}"),
            "DEBUG" => debug!(target: "rtk", "{target} {message} {field_str}"),
            _ => info!(target: "rtk", "{target} {message} {field_str}"),
        }
    }

    /// Estime le nombre de tokens (approximatif: ~4 chars/token)
    fn estimate_tokens(&self, text: &str) -> u64 {
        (text.len() as u64 / 4).max(1)
    }

    /// Compression via RTK (placeholder - utilise la vraie lib RTK en prod)
    async fn compress_via_rtk(&self, input: &str) -> Vec<u8> {
        // En production, appelle la lib RTK pour compression
        // Pour l'instant, retourne le JSON brut
        input.as_bytes().to_vec()
    }

    /// Vide le buffer compressé vers la sortie
    async fn flush_buffer(&self, buffer: &mut Vec<u8>) {
        if buffer.is_empty() {
            return;
        }

        // Écrire vers stdout/fichier
        if let Some(path) = &self.config.metrics_export_path {
            if let Err(e) = tokio::fs::write(path, buffer.as_slice()).await {
                warn!("RTK Logger: Échec écriture métriques: {}", e);
            }
        } else {
            // Stdout pour capture par hook RTK
            print!("{}", String::from_utf8_lossy(buffer));
        }

        buffer.clear();
    }

    /// Récupère les statistiques de tokens
    pub fn token_stats(&self) -> u64 {
        self.token_count.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Force le flush
    pub async fn flush(&self) {
        let mut buffer = self.compressed_buffer.lock().await;
        self.flush_buffer(&mut buffer).await;
    }
}

/// Intégration RTK pour le moteur ProofNews
pub struct EngineRtkIntegration {
    client: RtkClient,
    logger: RtkLogger,
}

impl EngineRtkIntegration {
    pub fn new(config: RtkConfig) -> Self {
        Self {
            client: RtkClient::new(config.clone()),
            logger: RtkLogger::new(config),
        }
    }

    /// Initialise RTK (vérification disponibilité)
    pub async fn initialize(&self) -> Result<()> {
        if self.client.config.enabled {
            match self.client.check_available().await {
                Ok(true) => {
                    info!("RTK disponible: {}", self.client.config.binary_path);
                    Ok(())
                }
                Ok(false) => {
                    warn!("RTK binaire non trouvé: {}", self.client.config.binary_path);
                    Ok(())
                }
                Err(e) => {
                    warn!("RTK vérification échouée: {}", e);
                    Ok(()) // Non bloquant
                }
            }
        } else {
            info!("RTK désactivé");
            Ok(())
        }
    }

    /// Log d'événement moteur via RTK
    pub async fn log_engine_event(
        &self,
        event_type: &str,
        analysis_id: Option<&str>,
        details: &[(&str, &str)],
    ) {
        let mut fields = vec![("event_type", event_type)];
        if let Some(id) = analysis_id {
            fields.push(("analysis_id", id));
        }
        fields.extend(details.iter().copied());

        self.logger.log("INFO", "proofnews.engine", "Engine event", &fields).await;
    }

    /// Exécute une commande de build/test via RTK
    pub async fn run_build_command(&self, command: &str, args: &[&str]) -> Result<RtkExecutionResult> {
        self.client.execute(command, args).await
    }

    /// Exporte les métriques RTK
    pub async fn export_metrics(&self) -> Result<()> {
        self.logger.flush().await;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_rtk_client_direct() {
        let config = RtkConfig {
            enabled: false, // Mode direct
            ..Default::default()
        };
        let client = RtkClient::new(config);

        let result = if cfg!(windows) {
            client.execute_direct("cmd", &["/C", "echo", "hello"]).await.unwrap()
        } else {
            client.execute_direct("echo", &["hello"]).await.unwrap()
        };
        assert_eq!(result.exit_code, 0);
        assert!(result.duration_ms > 0);
    }

    #[tokio::test]
    async fn test_rtk_logger_standard() {
        let config = RtkConfig {
            enabled: true,
            mode: RtkMode::CliProxy, // Force standard logging
            ..Default::default()
        };
        let logger = RtkLogger::new(config);

        logger.log("INFO", "test", "Hello RTK", &[("key", "value")]).await;
        // Doit passer sans erreur
    }

    #[test]
    fn test_token_estimation() {
        let config = RtkConfig::default();
        let logger = RtkLogger::new(config);

        // ~4 chars per token
        assert_eq!(logger.estimate_tokens("abcd"), 1);
        assert_eq!(logger.estimate_tokens("abcdefgh"), 2);
        assert_eq!(logger.estimate_tokens(""), 1); // Minimum 1
    }
}