//! Enchaîne la normalisation (M3). Extraction IA, recherche et verdict : modules suivants.

use crate::db::{AnalysisPatch, Db};
use crate::ingest::{
    normalize_link_submission, normalize_text_submission, IngestError, NormalizedContent,
};

pub async fn run() {
    let db = match Db::from_env() {
        Ok(db) => db,
        Err(err) => {
            eprintln!("proofnews-engine: {err}");
            eprintln!("Configurez SUPABASE_URL et SUPABASE_SERVICE_ROLE, puis relancez.");
            return;
        }
    };

    println!("proofnews-engine prêt. En attente de jobs analysis_jobs (M3).");

    loop {
        match db.claim_job().await {
            Ok(Some(job)) => {
                if let Err(err) = process_job(&db, &job).await {
                    eprintln!("job {} : {err}", job.analysis_id);
                    let _ = db
                        .patch_analysis(
                            &job.analysis_id,
                            &AnalysisPatch {
                                statut: Some("ECHEC".into()),
                                etape: Some("ECHEC".into()),
                                cause_echec: Some(err),
                                langue: None,
                                domaine_source: None,
                                niveau_domaine: None,
                                signaux_alerte: None,
                            },
                        )
                        .await;
                }
            }
            Ok(None) => {
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            }
            Err(err) => {
                eprintln!("claim_job: {err}");
                tokio::time::sleep(std::time::Duration::from_secs(5)).await;
            }
        }
    }
}

async fn process_job(db: &Db, job: &crate::db::ClaimedJob) -> Result<(), String> {
    let normalized: NormalizedContent = match job.content_type.as_str() {
        "TEXTE" => {
            let texte = job.texte.as_deref().unwrap_or("");
            normalize_text_submission(texte, job.contexte.as_deref())
                .await
                .map_err(ingest_message)?
        }
        "LIEN" => {
            let url = job
                .url_normalisee
                .as_deref()
                .ok_or_else(|| "URL absente".to_string())?;
            let host = url::Url::parse(url)
                .ok()
                .and_then(|parsed| parsed.host_str().map(str::to_string))
                .unwrap_or_default();
            let niveau = db.domain_level(&host).await.unwrap_or_else(|_| "N4".into());
            normalize_link_submission(db.http(), url, niveau)
                .await
                .map_err(ingest_message)?
        }
        _ => {
            return Err(IngestError::Unsupported.to_string());
        }
    };

    db.patch_submission_text(&job.submission_id, &normalized.texte)
        .await?;
    db.patch_analysis(
        &job.analysis_id,
        &AnalysisPatch {
            statut: Some("EN_COURS".into()),
            etape: Some("EXTRACTION".into()),
            langue: normalized.langue.clone(),
            cause_echec: None,
            domaine_source: normalized.domaine.clone(),
            niveau_domaine: normalized.niveau_domaine.clone(),
            signaux_alerte: Some(normalized.signaux_alerte.clone()),
        },
    )
    .await?;

    println!(
        "analyse {} normalisée (langue={:?}). En attente de M4.",
        job.analysis_id, normalized.langue
    );
    Ok(())
}

fn ingest_message(err: IngestError) -> String {
    err.to_string()
}
