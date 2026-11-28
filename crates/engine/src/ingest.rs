//! Normalisation des contenus (BF-006, BF-007). Image/vidéo hors périmètre actuel.

use scraper::{Html, Selector};
use unicode_normalization::UnicodeNormalization;
use url::Url;

use crate::ssrf::{assert_public_url, SsrfError};

const MAX_REDIRECTS: usize = 5;
const MAX_BODY_BYTES: usize = 1_500_000;
const FETCH_TIMEOUT_SECS: u64 = 20;

#[derive(Debug)]
pub struct NormalizedContent {
    pub texte: String,
    pub langue: Option<String>,
    pub signaux_alerte: Vec<String>,
    pub domaine: Option<String>,
    pub niveau_domaine: Option<String>,
}

#[derive(Debug)]
pub enum IngestError {
    Empty,
    Unsupported,
    Ssrf(SsrfError),
    Fetch(String),
    TooLarge,
    Redirects,
}

impl std::fmt::Display for IngestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IngestError::Empty => write!(f, "contenu vide après normalisation"),
            IngestError::Unsupported => write!(f, "type de contenu non traité dans le MVP"),
            IngestError::Ssrf(err) => write!(f, "{err}"),
            IngestError::Fetch(err) => write!(f, "récupération impossible: {err}"),
            IngestError::TooLarge => write!(f, "page trop volumineuse"),
            IngestError::Redirects => write!(f, "trop de redirections (max 5)"),
        }
    }
}

pub fn normalize_plain_text(input: &str) -> String {
    input
        .nfc()
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn detect_language(texte: &str) -> Option<String> {
    let info = whatlang::detect(texte)?;
    Some(match info.lang().code() {
        "fra" => "fr".into(),
        "eng" => "en".into(),
        other => other.to_string(),
    })
}

pub fn alert_signals(texte: &str) -> Vec<String> {
    let lower = texte.to_lowercase();
    let mut signals = Vec::new();
    if ["urgent", "immédiat", "immediat", "dernière chance", "derniere chance", "breaking"]
        .iter()
        .any(|word| lower.contains(word))
    {
        signals.push("urgence".into());
    }
    if [
        "partage",
        "partager",
        "envoie à tous",
        "envoie a tous",
        "forward",
        "spread",
    ]
    .iter()
    .any(|word| lower.contains(word))
    {
        signals.push("appel_au_partage".into());
    }
    if !lower.contains("http://")
        && !lower.contains("https://")
        && !lower.contains("source")
        && !lower.contains("selon")
    {
        signals.push("absence_de_source".into());
    }
    signals
}

fn extract_meta(doc: &Html, attr: &str, value: &str) -> Option<String> {
    let selector = Selector::parse(&format!("meta[{attr}='{value}']")).ok()?;
    doc.select(&selector)
        .filter_map(|el| el.value().attr("content").map(str::to_string))
        .find(|content| !content.trim().is_empty())
}

fn extract_page_text(html: &str) -> (String, Option<String>, Option<String>, Option<String>) {
    let document = Html::parse_document(html);
    let title_sel = Selector::parse("title").ok();
    let title = title_sel.and_then(|sel| {
        document
            .select(&sel)
            .next()
            .map(|el| normalize_plain_text(&el.text().collect::<String>()))
    });
    let author = extract_meta(&document, "name", "author")
        .or_else(|| extract_meta(&document, "property", "article:author"));
    let date = extract_meta(&document, "property", "article:published_time")
        .or_else(|| extract_meta(&document, "name", "date"));

    let mut body = String::new();
    for selector_src in ["article", "main", "[role='main']", "body"] {
        if let Ok(sel) = Selector::parse(selector_src) {
            if let Some(node) = document.select(&sel).next() {
                body = normalize_plain_text(&node.text().collect::<String>());
                if body.len() > 80 {
                    break;
                }
            }
        }
    }

    (body, title.filter(|t| !t.is_empty()), author, date)
}

async fn fetch_public_html(
    http: &reqwest::Client,
    start: Url,
) -> Result<(Url, String), IngestError> {
    let mut current = start;
    for hop in 0..=MAX_REDIRECTS {
        assert_public_url(&current)
            .await
            .map_err(IngestError::Ssrf)?;

        let response = tokio::time::timeout(
            std::time::Duration::from_secs(FETCH_TIMEOUT_SECS),
            http.get(current.clone())
                .header("User-Agent", "ProofNews/0.1 (verification; +https://localhost)")
                .send(),
        )
        .await
        .map_err(|_| IngestError::Fetch("délai dépassé".into()))?
        .map_err(|err| IngestError::Fetch(err.to_string()))?;

        if response.status().is_redirection() {
            if hop == MAX_REDIRECTS {
                return Err(IngestError::Redirects);
            }
            let location = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|value| value.to_str().ok())
                .ok_or_else(|| IngestError::Fetch("redirection sans Location".into()))?;
            current = current
                .join(location)
                .map_err(|err| IngestError::Fetch(err.to_string()))?;
            continue;
        }

        if !response.status().is_success() {
            return Err(IngestError::Fetch(format!("HTTP {}", response.status())));
        }

        let bytes = response
            .bytes()
            .await
            .map_err(|err| IngestError::Fetch(err.to_string()))?;
        if bytes.len() > MAX_BODY_BYTES {
            return Err(IngestError::TooLarge);
        }
        let html = String::from_utf8_lossy(&bytes).into_owned();
        return Ok((current, html));
    }
    Err(IngestError::Redirects)
}

pub async fn normalize_text_submission(texte: &str, contexte: Option<&str>) -> Result<NormalizedContent, IngestError> {
    let mut combined = texte.to_string();
    if let Some(ctx) = contexte.filter(|value| !value.trim().is_empty()) {
        combined.push_str("\n\nContexte: ");
        combined.push_str(ctx);
    }
    let texte = normalize_plain_text(&combined);
    if texte.is_empty() {
        return Err(IngestError::Empty);
    }
    Ok(NormalizedContent {
        langue: detect_language(&texte),
        signaux_alerte: alert_signals(&texte),
        texte,
        domaine: None,
        niveau_domaine: None,
    })
}

pub async fn normalize_link_submission(
    http: &reqwest::Client,
    url: &str,
    niveau_domaine: String,
) -> Result<NormalizedContent, IngestError> {
    let start = Url::parse(url).map_err(|err| IngestError::Fetch(err.to_string()))?;
    let (final_url, html) = fetch_public_html(http, start).await?;
    let domaine = final_url
        .host_str()
        .map(|host| host.trim_end_matches('.').to_ascii_lowercase());
    let (body, title, author, date) = extract_page_text(&html);
    if body.is_empty() {
        return Err(IngestError::Empty);
    }

    let mut parts = Vec::new();
    if let Some(title) = title {
        parts.push(format!("Titre: {title}"));
    }
    if let Some(author) = author {
        parts.push(format!("Auteur: {author}"));
    }
    if let Some(date) = date {
        parts.push(format!("Date: {date}"));
    }
    if let Some(domaine) = &domaine {
        parts.push(format!("Domaine: {domaine} ({niveau_domaine})"));
    }
    parts.push(body);
    let texte = parts.join("\n");

    Ok(NormalizedContent {
        langue: detect_language(&texte),
        signaux_alerte: alert_signals(&texte),
        texte: normalize_plain_text(&texte),
        domaine,
        niveau_domaine: Some(niveau_domaine),
    })
}
