//! Rust. Client LLM : extraire, confronter, rédiger.
//! Aucun identifiant utilisateur ne part dans la requête. La clé API ne quitte pas ce module.

use anyhow::{Context, Result};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::Duration;
use tracing::{debug, warn};
use uuid::Uuid;

/// Configuration LLM
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmConfig {
    pub provider: String,           // "openai", "anthropic", "mock"
    pub api_key: String,
    pub model: String,
    pub prompt_version: String,
    pub max_tokens: u32,
    pub temperature: f32,
    pub timeout_secs: u64,
    pub max_retries: u32,
    pub base_url: Option<String>,
}

impl Default for LlmConfig {
    fn default() -> Self {
        Self {
            provider: std::env::var("LLM_PROVIDER").unwrap_or_else(|_| "mock".to_string()),
            api_key: std::env::var("LLM_API_KEY").unwrap_or_else(|_| "test-key".to_string()),
            model: std::env::var("LLM_MODEL").unwrap_or_else(|_| "gpt-4o-mini".to_string()),
            prompt_version: std::env::var("LLM_PROMPT_VERSION").unwrap_or_else(|_| "v1".to_string()),
            max_tokens: 4000,
            temperature: 0.1,
            timeout_secs: 60,
            max_retries: 2,
            base_url: std::env::var("LLM_BASE_URL").ok().map(|value| {
                let trimmed = value.trim_end_matches('/').to_string();
                if trimmed.ends_with("/chat/completions") {
                    trimmed
                } else {
                    format!("{trimmed}/chat/completions")
                }
            }),
        }
    }
}

/// Affirmation extraite par le LLM
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractedClaim {
    pub id: Uuid,
    pub texte: String,
    pub verifiable: bool,
    pub rang: u32,
    pub centrale: bool,
    pub requetes_recherche: Vec<String>,
}

/// Preuve (relation source-affirmation)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Evidence {
    pub claim_id: Uuid,
    pub source_id: Uuid,
    pub relation: EvidenceRelation,
    pub extrait: String,
}

/// Type de relation (BF-012)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EvidenceRelation {
    Soutient,
    Contredit,
    Nuance,
    SansRapport,
    NonEvaluee,
}

impl std::fmt::Display for EvidenceRelation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let libelle = match self {
            Self::Soutient => "SOUTIENT",
            Self::Contredit => "CONTREDIT",
            Self::Nuance => "NUANCE",
            Self::SansRapport => "SANS_RAPPORT",
            Self::NonEvaluee => "NON_EVALUEE",
        };
        write!(f, "{libelle}")
    }
}

/// Résultat de confrontation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfrontationResult {
    pub claim_id: Uuid,
    pub evidences: Vec<Evidence>,
}

/// Client LLM avec interface pour tests
#[async_trait]
pub trait LlmProvider: Send + Sync {
    async fn complete(&self, prompt: &str, schema: &Value) -> Result<Value>;
    async fn count_tokens(&self, text: &str) -> Result<u32>;
}

/// Client principal
pub struct LlmClient {
    provider: Box<dyn LlmProvider>,
    config: LlmConfig,
    http: reqwest::Client,
}

impl LlmClient {
    pub fn new(config: LlmConfig) -> Result<Self> {
        let provider: Box<dyn LlmProvider> = match config.provider.as_str() {
            "openai" => Box::new(OpenAiProvider::new(config.clone())?),
            "anthropic" => Box::new(AnthropicProvider::new(config.clone())?),
            "groq" => Box::new(OpenAiProvider::new(config.clone())?), // Groq est compatible OpenAI
            _ => Box::new(MockProvider::new(config.clone())?),
        };

        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(config.timeout_secs))
            .build()?;

        Ok(Self { provider, config, http })
    }

    /// Extrait les affirmations vérifiables (BF-010)
    pub async fn extract_claims(&self, text: &str, language: &str) -> Result<Vec<ExtractedClaim>> {
        let prompt = build_extraction_prompt(text, language);
        let schema = extraction_schema();

        let mut last_error = None;
        let essais = self.config.max_retries.max(3);
        for attempt in 1..=essais {
            match self.provider.complete(&prompt, &schema).await {
                Ok(response) => match parse_claims_response(valeur_json(response)) {
                    Ok(claims) => return Ok(claims),
                    Err(e) => {
                        last_error = Some(e);
                        warn!("Schéma d'extraction invalide, tentative {}/{}", attempt, essais);
                    }
                },
                Err(e) => {
                    last_error = Some(e);
                    warn!("Tentative extraction {}/{} échouée", attempt, essais);
                }
            }
            if attempt < essais {
                tokio::time::sleep(Duration::from_secs(2_u64.pow(attempt - 1))).await;
            }
        }

        Err(last_error.unwrap_or_else(|| anyhow::anyhow!("extraction abandonnée après les reprises")))
    }

    /// Confronte une affirmation aux sources (BF-012)
    pub async fn confront(
        &self,
        claim: &str,
        sources: &[SearchResultSummary],
    ) -> Result<Vec<Evidence>> {
        let prompt = build_confrontation_prompt(claim, sources);
        let schema = confrontation_schema();

        let response = self.provider.complete(&prompt, &schema).await?;
        parse_confrontation_response(valeur_json(response))
    }

    /// OCR et description prudente. Un échec ne doit pas être présenté comme une preuve.
    pub async fn describe_image(&self, bytes: &[u8], mime: &str, caption: &str) -> Result<String> {
        if self.config.provider == "mock" || self.config.api_key.is_empty() || bytes.len() > 4_000_000 {
            return Ok(
                "Description multimodale indisponible. Seuls la légende, le contexte et les métadonnées sont utilisés."
                    .to_string(),
            );
        }
        let root = api_root(&self.config);
        let model = std::env::var("LLM_VISION_MODEL")
            .unwrap_or_else(|_| "meta-llama/llama-4-scout-17b-16e-instruct".to_string());
        let data = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, bytes);
        let consigne = format!(
            "Décris l'image et recopie tout texte lisible. N'affirme jamais qu'elle est authentique, truquée ou générée. Légende fournie : {caption}. Français, 150 mots maximum."
        );
        let body = json!({
            "model": model,
            "temperature": 0.1,
            "max_tokens": 400,
            "messages": [{
                "role": "user",
                "content": [
                    { "type": "text", "text": consigne },
                    { "type": "image_url", "image_url": { "url": format!("data:{mime};base64,{data}") } }
                ]
            }]
        });
        let response = self
            .http
            .post(format!("{root}/chat/completions"))
            .header("Authorization", format!("Bearer {}", self.config.api_key))
            .json(&body)
            .send()
            .await
            .context("description image")?
            .json::<Value>()
            .await
            .context("réponse image")?;
        response["choices"][0]["message"]["content"]
            .as_str()
            .map(str::trim)
            .filter(|texte| !texte.is_empty())
            .map(str::to_string)
            .context("description vide")
    }

    pub async fn transcribe_audio(&self, wav: &[u8]) -> Result<String> {
        if self.config.provider == "mock" || self.config.api_key.is_empty() {
            anyhow::bail!("transcription indisponible");
        }
        let root = api_root(&self.config);
        let model = std::env::var("LLM_WHISPER_MODEL").unwrap_or_else(|_| "whisper-large-v3-turbo".to_string());
        let part = reqwest::multipart::Part::bytes(wav.to_vec())
            .file_name("audio.wav")
            .mime_str("audio/wav")?;
        let form = reqwest::multipart::Form::new()
            .text("model", model)
            .part("file", part);
        let response = self
            .http
            .post(format!("{root}/audio/transcriptions"))
            .header("Authorization", format!("Bearer {}", self.config.api_key))
            .multipart(form)
            .send()
            .await
            .context("transcription")?
            .json::<Value>()
            .await
            .context("réponse transcription")?;
        response["text"]
            .as_str()
            .map(str::trim)
            .filter(|texte| !texte.is_empty())
            .map(str::to_string)
            .context("transcription vide")
    }

    /// OCR et description prudente. Un échec ne doit pas être présenté comme une preuve.
    pub async fn describe_image(&self, bytes: &[u8], mime: &str, caption: &str) -> Result<String> {
        if self.config.provider == "mock" || self.config.api_key.is_empty() || bytes.len() > 4_000_000 {
            return Ok(
                "Description multimodale indisponible. Seuls la légende, le contexte et les métadonnées sont utilisés."
                    .to_string(),
            );
        }
        let root = api_root(&self.config);
        let model = std::env::var("LLM_VISION_MODEL")
            .unwrap_or_else(|_| "meta-llama/llama-4-scout-17b-16e-instruct".to_string());
        let data = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, bytes);
        let consigne = format!(
            "Décris l'image et recopie tout texte lisible. N'affirme jamais qu'elle est authentique, truquée ou générée. Légende fournie : {caption}. Français, 150 mots maximum."
        );
        let body = json!({
            "model": model,
            "temperature": 0.1,
            "max_tokens": 400,
            "messages": [{
                "role": "user",
                "content": [
                    { "type": "text", "text": consigne },
                    { "type": "image_url", "image_url": { "url": format!("data:{mime};base64,{data}") } }
                ]
            }]
        });
        let response = self
            .http
            .post(format!("{root}/chat/completions"))
            .header("Authorization", format!("Bearer {}", self.config.api_key))
            .json(&body)
            .send()
            .await
            .context("description image")?
            .json::<Value>()
            .await
            .context("réponse image")?;
        response["choices"][0]["message"]["content"]
            .as_str()
            .map(str::trim)
            .filter(|texte| !texte.is_empty())
            .map(str::to_string)
            .context("description vide")
    }

    pub async fn transcribe_audio(&self, wav: &[u8]) -> Result<String> {
        if self.config.provider == "mock" || self.config.api_key.is_empty() {
            anyhow::bail!("transcription indisponible");
        }
        let root = api_root(&self.config);
        let model = std::env::var("LLM_WHISPER_MODEL").unwrap_or_else(|_| "whisper-large-v3-turbo".to_string());
        let part = reqwest::multipart::Part::bytes(wav.to_vec())
            .file_name("audio.wav")
            .mime_str("audio/wav")?;
        let form = reqwest::multipart::Form::new()
            .text("model", model)
            .part("file", part);
        let response = self
            .http
            .post(format!("{root}/audio/transcriptions"))
            .header("Authorization", format!("Bearer {}", self.config.api_key))
            .multipart(form)
            .send()
            .await
            .context("transcription")?
            .json::<Value>()
            .await
            .context("réponse transcription")?;
        response["text"]
            .as_str()
            .map(str::trim)
            .filter(|texte| !texte.is_empty())
            .map(str::to_string)
            .context("transcription vide")
    }

    /// Rédige l'explication finale (BF-013, BF-014)
    pub async fn redact_explanation(
        &self,
        verdicts: &[VerdictSummary],
        evidences: &[EvidenceSummary],
        sources: &[SourceSummary],
    ) -> Result<String> {
        let prompt = build_redaction_prompt(verdicts, evidences, sources);
        let response = self.provider.complete(&prompt, &json!({"type": "string"})).await?;
        Ok(response.as_str().unwrap_or("").to_string())
    }
}

/// Résultats de recherche simplifiés pour le LLM
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResultSummary {
    pub id: Uuid,
    pub url: String,
    pub domaine: String,
    pub niveau: String,
    pub titre: String,
    pub extrait: String,
}

/// Verdict simplifié pour le LLM
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerdictSummary {
    pub claim_id: Option<Uuid>,
    pub code: String,
    pub explication: String,
}

/// Preuve simplifiée pour le LLM
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvidenceSummary {
    pub claim_id: Uuid,
    pub source_id: Uuid,
    pub relation: String,
    pub extrait: String,
}

/// Source simplifiée pour le LLM
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceSummary {
    pub id: Uuid,
    pub url: String,
    pub niveau: String,
    pub titre: String,
}

/// Schéma JSON pour l'extraction (BF-010)
fn extraction_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "affirmations": {
                "type": "array",
                "maxItems": 5,
                "items": {
                    "type": "object",
                    "properties": {
                        "texte": { "type": "string" },
                        "verifiable": { "type": "boolean" },
                        "rang": { "type": "integer", "minimum": 1, "maximum": 5 },
                        "centrale": { "type": "boolean" },
                        "requetes_recherche": {
                            "type": "array",
                            "items": { "type": "string" },
                            "maxItems": 4
                        }
                    },
                    "required": ["texte", "verifiable", "rang", "centrale", "requetes_recherche"],
                    "additionalProperties": false
                }
            }
        },
        "required": ["affirmations"],
        "additionalProperties": false
    })
}

/// Schéma JSON pour la confrontation (BF-012)
fn confrontation_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "preuves": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "source_id": { "type": "string", "format": "uuid" },
                        "relation": { "type": "string", "enum": ["SOUTIENT", "CONTREDIT", "NUANCE", "SANS_RAPPORT", "NON_EVALUEE"] },
                        "extrait": { "type": "string", "minLength": 1 }
                    },
                    "required": ["source_id", "relation", "extrait"],
                    "additionalProperties": false
                }
            }
        },
        "required": ["preuves"],
        "additionalProperties": false
    })
}

/// Prompt d'extraction
fn build_extraction_prompt(text: &str, language: &str) -> String {
    format!(r#"Tu es un extracteur d'affirmations factuelles pour un système de fact-checking.

Texte à analyser (langue: {}):
---
{}
---

INSTRUCTIONS:
1. Identifie jusqu'à 5 affirmations VÉRIFIABLES (faits, chiffres, citations, événements datés).
2. Sépare les opinions, prédictions, jugements de valeur (non vérifiables).
3. Pour chaque affirmation vérifiable: reformule clairement, assigne un rang (1=la plus centrale), indique si centrale.
4. Génère 2-4 requêtes de recherche par affirmation pour la vérification.
5. Respecte STRICTEMENT ce JSON, sans texte autour :
{{"affirmations":[{{"texte":"...","verifiable":true,"rang":1,"centrale":true,"requetes_recherche":["requête 1","requête 2"]}}]}}

Réponds UNIQUEMENT avec le JSON valide."#, language, text)
}

/// Prompt de confrontation
fn build_confrontation_prompt(claim: &str, sources: &[SearchResultSummary]) -> String {
    let sources_text = sources.iter().enumerate().map(|(i, s)| {
        format!("[{}] source_id={}\n{} ({})\nExtrait: {}", i + 1, s.id, s.titre, s.domaine, s.extrait)
    }).collect::<Vec<_>>().join("\n\n");

    format!(r#"Tu es un analyste de fact-checking. Compare l'affirmation aux sources.

Affirmation:
---
{}
---

Sources disponibles:
---
{}
---

INSTRUCTIONS:
1. Pour CHAQUE source, détermine la relation: SOUTIENT, CONTREDIT, NUANCE, SANS_RAPPORT, NON_EVALUEE.
2. Si relation ≠ SANS_RAPPORT/NON_EVALUEE, tu DOIS citer l'extrait EXACT de la source qui justifie la relation.
3. L'extrait doit être un sous-ensemble du texte de la source fournie.
4. Respecte STRICTEMENT ce JSON, sans texte autour :
{{"preuves":[{{"source_id":"...","relation":"SOUTIENT","extrait":"extrait exact"}}]}}

Réponds UNIQUEMENT avec le JSON valide."#, claim, sources_text)
}

/// Prompt de rédaction d'explication
fn build_redaction_prompt(
    verdicts: &[VerdictSummary],
    evidences: &[EvidenceSummary],
    sources: &[SourceSummary],
) -> String {
    let verdicts_text = verdicts.iter().map(|v| {
        let claim_part = v.claim_id.map(|id| format!(" (affirmation {})", id)).unwrap_or_default();
        format!("- Verdict{}: {} - {}", claim_part, v.code, v.explication)
    }).collect::<Vec<_>>().join("\n");

    let evidences_text = evidences.iter().map(|e| {
        format!("- Affirmation {}: {} (source {}) - \"{}\"", e.claim_id, e.relation, e.source_id, e.extrait)
    }).collect::<Vec<_>>().join("\n");

    format!(r#"Tu es un rédacteur de fact-checking. Produis une explication claire et sourcée.

Verdicts:
---
{}
---

Preuves retenues:
---
{}
---

INSTRUCTIONS:
1. Rédige une explication synthétique en français.
2. Cite les sources par leur titre/URL entre parenthèses.
3. Mentionne les limites (heuristique, qualité sources).
4. Ton neutre, factuel.
5. Maximum 500 mots.

Réponds UNIQUEMENT avec le texte explicatif (PAS de JSON)."#, verdicts_text, evidences_text)
}

/// Parse la réponse d'extraction
fn parse_claims_response(response: Value) -> Result<Vec<ExtractedClaim>> {
    let affirmations = tableau(&response, &["affirmations", "claims", "assertions"])
        .context("Champ 'affirmations' manquant ou invalide")?;

    let mut verifiables = Vec::new();
    let mut opinions = Vec::new();
    for (i, a) in affirmations.iter().enumerate() {
        let texte = ["texte", "text", "affirmation", "claim"]
            .iter()
            .find_map(|cle| a.get(cle).and_then(|v| v.as_str()))
            .unwrap_or("")
            .trim()
            .to_string();
        if texte.is_empty() {
            anyhow::bail!("affirmation {i} sans texte");
        }
        let mut requetes_recherche = a
            .get("requetes_recherche")
            .or_else(|| a.get("requetes"))
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(|s| s.trim().to_string()))
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let verifiable = a.get("verifiable").and_then(|v| v.as_bool()).unwrap_or(false);
        if verifiable {
            if requetes_recherche.is_empty() {
                requetes_recherche.push(texte.clone());
                requetes_recherche.push(format!("vérification {texte}"));
            } else if requetes_recherche.len() == 1 {
                requetes_recherche.push(format!("source {}", requetes_recherche[0]));
            } else if requetes_recherche.len() > 4 {
                requetes_recherche.truncate(4);
            }
        }
        if !verifiable {
            requetes_recherche.clear();
        }
        let claim = ExtractedClaim {
            id: Uuid::new_v4(),
            texte,
            verifiable,
            rang: a.get("rang").and_then(|v| v.as_u64()).unwrap_or(i as u64 + 1) as u32,
            centrale: a.get("centrale").and_then(|v| v.as_bool()).unwrap_or(false),
            requetes_recherche,
        };
        if verifiable {
            verifiables.push(claim);
        } else {
            opinions.push(claim);
        }
    }

    verifiables.sort_by_key(|c| c.rang);
    opinions.sort_by_key(|c| c.rang);
    if verifiables.len() > 5 {
        warn!("{} affirmation(s) vérifiable(s) non traitées", verifiables.len() - 5);
        verifiables.truncate(5);
    }
    verifiables.extend(opinions);
    Ok(verifiables)
}

fn valeur_json(response: Value) -> Value {
    let Some(brut) = response.as_str() else {
        return response;
    };
    let texte = brut.trim().trim_start_matches("```json").trim_start_matches("```").trim_end_matches("```").trim();
    if let Ok(valeur) = serde_json::from_str::<Value>(texte) {
        return valeur;
    }
    if let (Some(debut), Some(fin)) = (texte.find('{'), texte.rfind('}')) {
        if debut < fin {
            if let Ok(valeur) = serde_json::from_str::<Value>(&texte[debut..=fin]) {
                return valeur;
            }
        }
    }
    Value::String(texte.to_string())
}

fn tableau<'a>(valeur: &'a Value, cles: &[&str]) -> Option<&'a Vec<Value>> {
    cles.iter().find_map(|cle| valeur.get(*cle).and_then(|item| item.as_array())).or_else(|| valeur.as_array())
}

/// Parse la réponse de confrontation
fn parse_confrontation_response(response: Value) -> Result<Vec<Evidence>> {
    let preuves = tableau(&response, &["preuves", "evidences", "relations"])
        .context("Champ 'preuves' manquant")?;

    let mut evidences = Vec::new();
    for p in preuves {
        let evidence = Evidence {
            claim_id: Uuid::nil(), // Sera défini par l'appelant
            source_id: p.get("source_id").and_then(|v| v.as_str())
                .and_then(|s| Uuid::parse_str(s).ok())
                .unwrap_or(Uuid::nil()),
            relation: match p.get("relation").and_then(|v| v.as_str()).unwrap_or("NON_EVALUEE") {
                "SOUTIENT" => EvidenceRelation::Soutient,
                "CONTREDIT" => EvidenceRelation::Contredit,
                "NUANCE" => EvidenceRelation::Nuance,
                "SANS_RAPPORT" => EvidenceRelation::SansRapport,
                _ => EvidenceRelation::NonEvaluee,
            },
            extrait: p.get("extrait").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        };
        evidences.push(evidence);
    }

    Ok(evidences)
}

fn api_root(config: &LlmConfig) -> String {
    let brut = config
        .base_url
        .clone()
        .unwrap_or_else(|| "https://api.openai.com/v1/chat/completions".to_string());
    brut.trim_end_matches('/')
        .trim_end_matches("/chat/completions")
        .to_string()
}

// ===== Fournisseurs LLM =====

/// Fournisseur OpenAI
struct OpenAiProvider {
    config: LlmConfig,
    client: reqwest::Client,
}

impl OpenAiProvider {
    fn new(config: LlmConfig) -> Result<Self> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(config.timeout_secs))
            .build()?;
        Ok(Self { config, client })
    }
}

#[async_trait]
impl LlmProvider for OpenAiProvider {
    async fn complete(&self, prompt: &str, schema: &Value) -> Result<Value> {
        let url = self.config.base_url.as_deref().unwrap_or("https://api.openai.com/v1/chat/completions");

        let _schema = schema;
        let body = json!({
            "model": self.config.model,
            "messages": [
                { "role": "system", "content": "Tu es un assistant de fact-checking. Réponds uniquement en JSON valide." },
                { "role": "user", "content": prompt }
            ],
            "temperature": self.config.temperature,
            "max_tokens": self.config.max_tokens,
            "response_format": { "type": "json_object" }
        });

        let resp = self.client
            .post(url)
            .header("Authorization", format!("Bearer {}", self.config.api_key))
            .header("Content-Type", "application/json")
            .json(&body)
            .send()
            .await?;

        let status = resp.status();
        let data: Value = resp.json().await.unwrap_or(Value::Null);
        if !status.is_success() {
            let message = data["error"]["message"].as_str().unwrap_or("appel LLM refusé");
            anyhow::bail!("{message}");
        }
        let content = data["choices"][0]["message"]["content"].clone();
        if content.is_null() {
            anyhow::bail!("réponse LLM vide");
        }
        Ok(content)
    }

    async fn count_tokens(&self, text: &str) -> Result<u32> {
        // Approximation: ~4 chars/token
        Ok((text.len() as u32 / 4).max(1))
    }
}

/// Fournisseur Anthropic
struct AnthropicProvider {
    config: LlmConfig,
    client: reqwest::Client,
}

impl AnthropicProvider {
    fn new(config: LlmConfig) -> Result<Self> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(config.timeout_secs))
            .build()?;
        Ok(Self { config, client })
    }
}

#[async_trait]
impl LlmProvider for AnthropicProvider {
    async fn complete(&self, prompt: &str, schema: &Value) -> Result<Value> {
        let url = self.config.base_url.as_deref().unwrap_or("https://api.anthropic.com/v1/messages");

        let body = json!({
            "model": self.config.model,
            "max_tokens": self.config.max_tokens,
            "temperature": self.config.temperature,
            "system": "Tu es un assistant de fact-checking. Réponds uniquement en JSON valide.",
            "messages": [{ "role": "user", "content": prompt }]
        });

        let resp = self.client
            .post(url)
            .header("x-api-key", &self.config.api_key)
            .header("anthropic-version", "2023-06-01")
            .header("Content-Type", "application/json")
            .json(&body)
            .send()
            .await?;

        let data: Value = resp.json().await?;
        Ok(data["content"][0]["text"].clone())
    }

    async fn count_tokens(&self, text: &str) -> Result<u32> {
        Ok((text.len() as u32 / 4).max(1))
    }
}

fn texte_soumis(prompt: &str) -> String {
    let Some(reste) = prompt.split("Texte à analyser").nth(1) else {
        return "Affirmation à vérifier".to_string();
    };
    let Some(apres) = reste.split("---").nth(1) else {
        return "Affirmation à vérifier".to_string();
    };
    let texte = apres.split("---").next().unwrap_or("").trim();
    if texte.is_empty() {
        "Affirmation à vérifier".to_string()
    } else {
        texte.to_string()
    }
}

fn preuves_simulees(prompt: &str) -> Vec<Value> {
    let mut preuves = Vec::new();
    for bloc in prompt.split("source_id=").skip(1) {
        let identifiant = bloc.lines().next().unwrap_or("").trim();
        if Uuid::parse_str(identifiant).is_err() {
            continue;
        }
        let Some(extrait) = bloc.lines().find_map(|ligne| ligne.strip_prefix("Extrait: ")) else {
            continue;
        };
        if extrait.trim().is_empty() {
            continue;
        }
        preuves.push(json!({
            "source_id": identifiant,
            "relation": "SOUTIENT",
            "extrait": extrait.trim()
        }));
        if preuves.len() == 2 {
            break;
        }
    }
    preuves
}

/// Fournisseur Mock pour tests
struct MockProvider {
    config: LlmConfig,
}

impl MockProvider {
    fn new(config: LlmConfig) -> Result<Self> {
        Ok(Self { config })
    }
}

#[async_trait]
impl LlmProvider for MockProvider {
    async fn complete(&self, prompt: &str, schema: &Value) -> Result<Value> {
        // Simule une réponse selon le type de prompt
        if prompt.contains("affirmations") {
            Ok(json!({
                "affirmations": [
                    {
                        "texte": texte_soumis(prompt),
                        "verifiable": true,
                        "rang": 1,
                        "centrale": true,
                        "requetes_recherche": ["vérification source officielle", "source institutionnelle"]
                    }
                ]
            }))
        } else if prompt.contains("Compare l'affirmation") {
            Ok(json!({ "preuves": preuves_simulees(prompt) }))
        } else {
            Ok(json!("L'analyse montre que l'affirmation est soutenue par les sources officielles de l'INSEE. Le taux de chômage de 7,2% au T3 2024 est confirmé."))
        }
    }

    async fn count_tokens(&self, text: &str) -> Result<u32> {
        Ok((text.len() as u32 / 4).max(1))
    }
}

// ===== Fonctions publiques pour le pipeline =====

pub async fn extract_claims(
    client: &LlmClient,
    text: &str,
    language: &str,
) -> Result<Vec<ExtractedClaim>> {
    client.extract_claims(text, language).await
}

pub async fn confront_sources(
    client: &LlmClient,
    claim: &str,
    sources: &[crate::search::SearchResult],
) -> Result<Vec<Evidence>> {
    let summaries: Vec<SearchResultSummary> = sources.iter().map(|s| SearchResultSummary {
        id: s.id,
        url: s.url.clone(),
        domaine: s.domaine.clone(),
        niveau: s.niveau.to_string(),
        titre: s.titre.clone(),
        extrait: s.extrait.clone(),
    }).collect();

    let mut evidences = client.confront(claim, &summaries).await?;

    // Assigner le claim_id (premier claim du pipeline)
    // En réalité, on passerait le claim_id en paramètre
    for e in &mut evidences {
        e.claim_id = Uuid::nil(); // Placeholder
    }

    Ok(evidences)
}

pub async fn redact_explanation(
    client: &LlmClient,
    verdicts: &[proofnews_verdict::VerdictResult],
    evidences: &[Evidence],
    sources: &[crate::search::SearchResult],
) -> Result<String> {
    let verdict_summaries: Vec<VerdictSummary> = verdicts.iter().map(|v| VerdictSummary {
        claim_id: v.claim_id,
        code: v.code.to_string(),
        explication: v.explication.clone(),
    }).collect();

    let evidence_summaries: Vec<EvidenceSummary> = evidences.iter().map(|e| EvidenceSummary {
        claim_id: e.claim_id,
        source_id: e.source_id,
        relation: e.relation.to_string(),
        extrait: e.extrait.clone(),
    }).collect();

    let source_summaries: Vec<SourceSummary> = sources.iter().map(|s| SourceSummary {
        id: s.id,
        url: s.url.clone(),
        niveau: s.niveau.to_string(),
        titre: s.titre.clone(),
    }).collect();

    client.redact_explanation(&verdict_summaries, &evidence_summaries, &source_summaries).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_mock_extract_claims() {
        let config = LlmConfig::default();
        let client = LlmClient::new(config).unwrap();

        let claims = client.extract_claims("Test affirmation", "fr").await.unwrap();
        assert!(!claims.is_empty());
        assert!(claims[0].verifiable);
    }

    #[test]
    fn test_extraction_schema() {
        let schema = extraction_schema();
        assert!(schema.get("properties").is_some());
        assert_eq!(schema["properties"]["affirmations"]["maxItems"], 5);
    }
}
