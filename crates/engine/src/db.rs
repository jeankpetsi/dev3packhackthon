use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION, CONTENT_TYPE};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Clone)]
pub struct Db {
    http: reqwest::Client,
    rest_url: String,
    key: String,
}

#[derive(Debug, Deserialize)]
pub struct ClaimedJob {
    pub job_id: String,
    pub analysis_id: String,
    pub submission_id: String,
    #[serde(rename = "type")]
    pub content_type: String,
    pub url_normalisee: Option<String>,
    pub texte: Option<String>,
    pub contexte: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct AnalysisPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub statut: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub etape: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub langue: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cause_echec: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub domaine_source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub niveau_domaine: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signaux_alerte: Option<Vec<String>>,
}

impl Db {
    pub fn from_env() -> Result<Self, String> {
        let url = std::env::var("SUPABASE_URL").map_err(|_| "SUPABASE_URL manquant".to_string())?;
        let key = std::env::var("SUPABASE_SERVICE_ROLE")
            .map_err(|_| "SUPABASE_SERVICE_ROLE manquant".to_string())?;
        let rest_url = format!("{}/rest/v1", url.trim_end_matches('/'));
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|err| err.to_string())?;
        Ok(Self {
            http,
            rest_url,
            key,
        })
    }

    fn headers(&self) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(
            AUTHORIZATION,
            HeaderValue::from_str(&format!("Bearer {}", self.key)).expect("header"),
        );
        headers.insert(
            "apikey",
            HeaderValue::from_str(&self.key).expect("apikey"),
        );
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        headers.insert("Prefer", HeaderValue::from_static("return=representation"));
        headers
    }

    pub fn http(&self) -> &reqwest::Client {
        &self.http
    }

    pub async fn claim_job(&self) -> Result<Option<ClaimedJob>, String> {
        let response = self
            .http
            .post(format!("{}/rpc/claim_next_analysis_job", self.rest_url))
            .headers(self.headers())
            .json(&json!({ "p_lease_seconds": 120 }))
            .send()
            .await
            .map_err(|err| err.to_string())?;

        if !response.status().is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(format!("claim_job: {body}"));
        }

        let value: Value = response.json().await.map_err(|err| err.to_string())?;
        if value.is_null() {
            return Ok(None);
        }
        serde_json::from_value(value).map_err(|err| err.to_string())
    }

    pub async fn patch_analysis(
        &self,
        analysis_id: &str,
        patch: &AnalysisPatch,
    ) -> Result<(), String> {
        let response = self
            .http
            .patch(format!("{}/analyses", self.rest_url))
            .query(&[("id", format!("eq.{analysis_id}"))])
            .headers(self.headers())
            .json(patch)
            .send()
            .await
            .map_err(|err| err.to_string())?;
        if !response.status().is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(format!("patch_analysis: {body}"));
        }
        Ok(())
    }

    pub async fn patch_submission_text(
        &self,
        submission_id: &str,
        texte: &str,
    ) -> Result<(), String> {
        let response = self
            .http
            .patch(format!("{}/submissions", self.rest_url))
            .query(&[("id", format!("eq.{submission_id}"))])
            .headers(self.headers())
            .json(&json!({ "texte": texte }))
            .send()
            .await
            .map_err(|err| err.to_string())?;
        if !response.status().is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(format!("patch_submission: {body}"));
        }
        Ok(())
    }

    pub async fn storage_path(&self, submission_id: &str) -> Result<Option<String>, String> {
        let response = self
            .http
            .get(format!("{}/submissions", self.rest_url))
            .query(&[
                ("id", format!("eq.{submission_id}")),
                ("select", "storage_path".into()),
            ])
            .headers(self.headers())
            .send()
            .await
            .map_err(|err| err.to_string())?;
        if !response.status().is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(format!("storage_path: {body}"));
        }
        let rows: Vec<Value> = response.json().await.map_err(|err| err.to_string())?;
        Ok(rows
            .first()
            .and_then(|row| row.get("storage_path"))
            .and_then(Value::as_str)
            .filter(|path| !path.is_empty())
            .map(str::to_string))
    }

    pub async fn download_object(&self, path: &str) -> Result<Vec<u8>, String> {
        let origin = self.rest_url.trim_end_matches("/rest/v1");
        let response = self
            .http
            .get(format!("{origin}/storage/v1/object/soumissions/{path}"))
            .headers(self.headers())
            .send()
            .await
            .map_err(|err| err.to_string())?;
        if !response.status().is_success() {
            let status = response.status();
            return Err(format!("téléchargement du fichier: {status}"));
        }
        response
            .bytes()
            .await
            .map(|bytes| bytes.to_vec())
            .map_err(|err| err.to_string())
    }

    pub async fn domain_level(&self, domaine: &str) -> Result<String, String> {
        let candidates = {
            let mut list = vec![domaine.to_ascii_lowercase()];
            if let Some(stripped) = domaine.strip_prefix("www.") {
                list.push(stripped.to_ascii_lowercase());
            }
            list
        };

        for host in candidates {
            let response = self
                .http
                .get(format!("{}/trusted_domains", self.rest_url))
                .query(&[("domaine", format!("eq.{host}")), ("select", "niveau".into())])
                .headers(self.headers())
                .send()
                .await
                .map_err(|err| err.to_string())?;
            if !response.status().is_success() {
                continue;
            }
            let rows: Vec<Value> = response.json().await.unwrap_or_default();
            if let Some(niveau) = rows
                .first()
                .and_then(|row| row.get("niveau"))
                .and_then(Value::as_str)
            {
                return Ok(niveau.to_string());
            }
        }
        Ok("N4".to_string())
    }

    pub async fn patch_raw(&self, table: &str, id: &str, body: &Value) -> Result<(), String> {
        let response = self
            .http
            .patch(format!("{}/{table}", self.rest_url))
            .query(&[("id", format!("eq.{id}"))])
            .headers(self.headers())
            .json(body)
            .send()
            .await
            .map_err(|err| err.to_string())?;
        if !response.status().is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(format!("patch {table}: {body}"));
        }
        Ok(())
    }

    pub async fn insert(&self, table: &str, rows: &Value) -> Result<(), String> {
        if rows.as_array().is_some_and(|rows| rows.is_empty()) {
            return Ok(());
        }
        let response = self
            .http
            .post(format!("{}/{table}", self.rest_url))
            .headers(self.headers())
            .json(rows)
            .send()
            .await
            .map_err(|err| err.to_string())?;
        if !response.status().is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(format!("insert {table}: {body}"));
        }
        Ok(())
    }

    pub async fn fail_analysis(&self, analysis_id: &str, cause: &str) -> Result<(), String> {
        self.patch_analysis(
            analysis_id,
            &AnalysisPatch {
                statut: Some("ECHEC".into()),
                etape: Some("ECHEC".into()),
                cause_echec: Some(cause.chars().take(500).collect()),
                ..AnalysisPatch::empty()
            },
        )
        .await
    }
}

impl AnalysisPatch {
    pub fn empty() -> Self {
        Self {
            statut: None,
            etape: None,
            langue: None,
            cause_echec: None,
            domaine_source: None,
            niveau_domaine: None,
            signaux_alerte: None,
        }
    }
}
