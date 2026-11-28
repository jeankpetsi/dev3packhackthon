//! Rust. Processus worker `proofnews-engine`.
//! Node.js crée le job dans `analysis_jobs` puis n'intervient plus dans le traitement.
//! Ce binaire prend le verrou, enchaîne les modules ci-dessous et écrit le résultat.

mod audit;
mod chain;
mod ingest;
mod llm;
mod pipeline;
mod rtk_integration;
mod search;

use anyhow::Result;
use clap::{Parser, Subcommand};
use tracing::info;
use dotenvy::dotenv;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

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
        /// ID de l'analyse
        analysis_id: String,
        /// Hash de contenu attendu (0x...)
        content_hash: String,
    },
    /// Ancre manuellement une analyse
    Anchor {
        /// ID de l'analyse
        analysis_id: String,
    },
    /// Exporte les métriques RTK
    RtkExport,
    /// Test de connectivité Substrate
    HealthCheck,
}

#[tokio::main]
async fn main() -> Result<()> {
    // Initialisation tracing
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::from_default_env())
        .with(tracing_subscriber::fmt::layer().with_target(false))
        .init();

    dotenv().ok();

    let cli = Cli::parse();

    // Configuration RTK
    let rtk_config = crate::rtk_integration::RtkConfig {
        enabled: !cli.no_rtk,
        ..Default::default()
    };

    let rtk = crate::rtk_integration::EngineRtkIntegration::new(rtk_config);
    rtk.initialize().await?;

    // Configuration audit
    let audit_config = crate::audit::AuditConfig::default();
    let audit_logger = crate::audit::AuditLogger::new(audit_config);

    match cli.command.unwrap_or(Commands::Run { workers: 1 }) {
        Commands::Run { workers } => {
            info!("Démarrage proofnews-engine avec {} worker(s)", workers);
            audit_logger.log_simple(crate::audit::AuditAction::AnalysisStarted, Some("system"));

            // Lancer le pipeline principal
            pipeline::run(workers, audit_logger).await?;
        }
        Commands::Verify { analysis_id, content_hash } => {
            info!("Vérification intégrité: {}", analysis_id);
            // TODO: Implémenter via ChainService
        }
        Commands::Anchor { analysis_id } => {
            info!("Ancrage manuel: {}", analysis_id);
            // TODO: Implémenter via ChainService
        }
        Commands::RtkExport => {
            info!("Export métriques RTK");
            rtk.export_metrics().await?;
        }
        Commands::HealthCheck => {
            info!("Vérification santé Substrate");
            // TODO: ChainService::health_check()
        }
    }

    Ok(())
}
