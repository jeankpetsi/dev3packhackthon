//! Rust. Processus worker `proofnews-engine`.
//! Node.js crée le job dans `analysis_jobs` puis n'intervient plus dans le traitement.

mod audit;
mod chain;
#[allow(dead_code)]
mod db;
mod ingest;
mod llm;
mod pipeline;
mod rtk_integration;
mod search;
mod ssrf;

use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};
use dotenvy::from_path;
use tracing::info;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};
use std::path::Path;

#[derive(Parser)]
#[command(name = "proofnews-engine")]
#[command(about = "ProofNews Analysis Engine - Pipeline worker", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,

    /// Désactiver RTK
    #[arg(long, env = "RTK_DISABLED")]
    no_rtk: bool,
}

#[derive(Subcommand)]
enum Commands {
    /// Lance le worker principal (défaut)
    Run {
        /// Nombre de workers parallèles
        #[arg(short, long, default_value = "1")]
        workers: usize,
    },
    /// Vérifie l'intégrité d'une analyse ancrée
    Verify {
        analysis_id: String,
        content_hash: String,
    },
    /// Ancre manuellement une analyse
    Anchor {
        analysis_id: String,
    },
    /// Exporte les métriques RTK
    RtkExport,
    /// Test de connectivité Substrate
    HealthCheck,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::from_default_env())
        .with(tracing_subscriber::fmt::layer().with_target(false))
        .init();

    let racine = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    from_path(racine.join(".env")).ok();
    // Charger .env.engine depuis le dossier crates/engine
    let env_path = Path::new(env!("CARGO_MANIFEST_DIR")).join(".env.engine");
    if env_path.exists() {
        dotenvy::from_path(&env_path).ok();
        info!("Configuration chargée depuis: {}", env_path.display());
    } else {
        dotenv().ok(); // Fallback sur .env standard
    }

    let cli = Cli::parse();

    let rtk_config = crate::rtk_integration::RtkConfig {
        enabled: !cli.no_rtk,
        ..Default::default()
    };

    let rtk = crate::rtk_integration::EngineRtkIntegration::new(rtk_config);
    rtk.initialize().await?;

    let audit_config = crate::audit::AuditConfig::default();
    let audit_logger = crate::audit::AuditLogger::new(audit_config);

    match cli.command.unwrap_or(Commands::Run { workers: 1 }) {
        Commands::Run { workers } => {
            info!("Démarrage proofnews-engine avec {} worker(s)", workers);
            audit_logger.log_simple(crate::audit::AuditAction::AnalysisStarted, Some("system"));
            pipeline::run(workers, audit_logger).await?;
        }
        Commands::Verify { analysis_id, content_hash } => {
            info!("Vérification intégrité: {} ({})", analysis_id, content_hash);
        }
        Commands::Anchor { analysis_id } => {
            info!("Ancrage manuel: {}", analysis_id);
        }
        Commands::RtkExport => {
            info!("Export métriques RTK");
            rtk.export_metrics().await?;
        }
        Commands::HealthCheck => {
            info!("Vérification santé Substrate");
        }
    }

    Ok(())
}
