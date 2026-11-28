//! Rust. Normalisation des contenus (BF-006, BF-007, et plus tard BF-008 / BF-009).
//! La garde SSRF (adresses internes, schémas, redirections) s'écrit ici, pas dans l'API Node.

use anyhow::{Context, Result};
use scraper::{Html, Selector};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use unicode_normalization::UnicodeNormalization;
use url::Url;

use crate::ssrf::assert_public_url;

const MAX_REDIRECTS: usize = 5;
const MAX_BODY_BYTES: usize = 1_500_000;
const FETCH_TIMEOUT_SECS: u64 = 20;

/// Contenu normalisé prêt pour l'extraction
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NormalizedContent {
    pub text: String,
    pub language: String,
    pub metadata: HashMap<String, String>,
    pub content_hash_bytes: Vec<u8>,
}

impl NormalizedContent {
    /// Construit depuis le payload DB (JobPayload)
    pub fn from_payload(payload: &crate::pipeline::JobPayload) -> Result<Self> {
        let (text, language) = match payload.content_type.as_str() {
            "TEXTE" => {
                let cleaned = clean_text(payload.texte.as_deref().unwrap_or(""));
                let lang = detect_language(&cleaned).unwrap_or_else(|| "fr".to_string());
                (cleaned, lang)
            }
            "LIEN" => {
                // Pour les liens, le texte a déjà été récupéré et stocké côté API
                // Ici on simule - en réalité il faudrait récupérer depuis storage
                let fetched = format!("Contenu de la page: {}", payload.url.as_deref().unwrap_or(""));
                let lang = detect_language(&fetched).unwrap_or_else(|| "fr".to_string());
                (fetched, lang)
            }
            _ => {
                let cleaned = clean_text(payload.texte.as_deref().unwrap_or(""));
                let lang = detect_language(&cleaned).unwrap_or_else(|| "fr".to_string());
                (cleaned, lang)
            }
        };

        let content_hash_bytes = compute_content_hash(&text);

        Ok(Self {
            text,
            language,
            metadata: {
                let mut m = HashMap::new();
                if let Some(url) = &payload.url {
                    m.insert("source_url".to_string(), url.clone());
                }
                if let Some(ctx) = &payload.contexte {
                    m.insert("contexte".to_string(), ctx.clone());
                }
                m
            },
            content_hash_bytes,
        })
    }
}

/// Type de contenu soumis
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum ContentType {
    Lien,
    Texte,
    Image,
    Video,
}

/// Résultat de normalisation d'une soumission
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NormalizationResult {
    pub content_type: ContentType,
    pub normalized: NormalizedContent,
    pub original_url: Option<String>,
    pub warnings: Vec<String>,
}

pub async fn normalize_submission(
    content_type: ContentType,
    url: Option<&str>,
    texte: Option<&str>,
    contexte: Option<&str>,
) -> Result<NormalizationResult> {
    match content_type {
        ContentType::Lien => normalize_link(url.unwrap_or(""), contexte).await,
        ContentType::Texte => normalize_text(texte.unwrap_or(""), contexte).await,
        ContentType::Image => normalize_image(texte.unwrap_or(""), contexte).await,
        ContentType::Video => normalize_video(texte.unwrap_or(""), contexte).await,
    }
}

async fn normalize_link(url_str: &str, contexte: Option<&str>) -> Result<NormalizationResult> {
    let start = validate_and_guard_url(url_str)?;
    assert_public_url(&start)
        .await
        .map_err(|err| anyhow::anyhow!("{err}"))?;

    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .context("client HTTP")?;
    let (final_url, html) = fetch_public_html(&client, start).await?;
    let (body, title, author, date) = extract_page_text(&html);
    anyhow::ensure!(!body.is_empty(), "contenu vide après extraction");

    let domaine = final_url
        .host_str()
        .map(|host| host.trim_end_matches('.').to_ascii_lowercase())
        .unwrap_or_default();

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
    parts.push(format!("Domaine: {domaine}"));
    parts.push(body);
    let text = normalize_plain_text(&parts.join("\n"));
    let language = detect_language(&text).unwrap_or_else(|| "und".to_string());
    let content_hash_bytes = compute_content_hash(&text);

    let mut metadata = HashMap::new();
    metadata.insert("source_url".to_string(), url_str.to_string());
    metadata.insert("domaine".to_string(), domaine);
    if let Some(ctx) = contexte {
        metadata.insert("contexte".to_string(), ctx.to_string());
    }
    let signals = alert_signals(&text);
    if !signals.is_empty() {
        metadata.insert("signaux_alerte".to_string(), signals.join(","));
    }

    Ok(NormalizationResult {
        content_type: ContentType::Lien,
        normalized: NormalizedContent {
            text,
            language,
            metadata,
            content_hash_bytes,
        },
        original_url: Some(url_str.to_string()),
        warnings: vec![],
    })
}

async fn normalize_text(text: &str, contexte: Option<&str>) -> Result<NormalizationResult> {
    let mut combined = text.to_string();
    if let Some(ctx) = contexte.filter(|value| !value.trim().is_empty()) {
        combined.push_str("\n\nContexte: ");
        combined.push_str(ctx);
    }
    let cleaned = clean_text(&combined);
    anyhow::ensure!(!cleaned.is_empty(), "texte vide après normalisation");
    let language = detect_language(&cleaned).unwrap_or_else(|| "und".to_string());
    let content_hash_bytes = compute_content_hash(&cleaned);

    let mut metadata = HashMap::new();
    if let Some(ctx) = contexte {
        metadata.insert("contexte".to_string(), ctx.to_string());
    }
    let signals = alert_signals(&cleaned);
    if !signals.is_empty() {
        metadata.insert("signaux_alerte".to_string(), signals.join(","));
    }

    Ok(NormalizationResult {
        content_type: ContentType::Texte,
        normalized: NormalizedContent {
            text: cleaned,
            language,
            metadata,
            content_hash_bytes,
        },
        original_url: None,
        warnings: vec![],
    })
}

async fn normalize_image(texte: &str, contexte: Option<&str>) -> Result<NormalizationResult> {
    let document = media_document("Image", &[], texte, contexte.unwrap_or(""), "", &[]);
    Ok(NormalizationResult {
        content_type: ContentType::Image,
        normalized: normalized_from_notes(document),
        original_url: None,
        warnings: vec!["Le fichier image n'est pas relu par ce chemin.".into()],
    })
}

async fn normalize_video(texte: &str, contexte: Option<&str>) -> Result<NormalizationResult> {
    let document = media_document("Vidéo", &[], texte, contexte.unwrap_or(""), "", &[]);
    Ok(NormalizationResult {
        content_type: ContentType::Video,
        normalized: normalized_from_notes(document),
        original_url: None,
        warnings: vec!["Le fichier vidéo n'est pas relu par ce chemin.".into()],
    })
}

pub struct MediaFacts {
    pub mime: String,
    pub extension: String,
    pub notes: Vec<String>,
}

pub fn inspect_image(bytes: &[u8]) -> Result<MediaFacts> {
    if bytes.len() >= 3 && bytes[0] == 0xff && bytes[1] == 0xd8 && bytes[2] == 0xff {
        let mut notes = vec!["Format JPEG.".into()];
        if let Some((width, height)) = jpeg_size(bytes) {
            notes.push(format!("Dimensions {width}×{height}."));
        }
        notes.extend(jpeg_exif_notes(bytes));
        return Ok(MediaFacts { mime: "image/jpeg".into(), extension: "jpg".into(), notes });
    }
    if bytes.len() >= 24 && bytes.starts_with(&[0x89, 0x50, 0x4e, 0x47]) {
        let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        return Ok(MediaFacts {
            mime: "image/png".into(),
            extension: "png".into(),
            notes: vec![
                format!("Format PNG. Dimensions {width}×{height}."),
                "Aucune métadonnée EXIF lue. C'est fréquent, et ce n'est pas un indice de manipulation.".into(),
            ],
        });
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Ok(MediaFacts {
            mime: "image/webp".into(),
            extension: "webp".into(),
            notes: vec![
                "Format WebP.".into(),
                "Aucune métadonnée EXIF lue. C'est fréquent, et ce n'est pas un indice de manipulation.".into(),
            ],
        });
    }
    anyhow::bail!("image illisible")
}

pub fn inspect_video(bytes: &[u8]) -> Result<MediaFacts> {
    if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
        return Ok(MediaFacts {
            mime: "video/mp4".into(),
            extension: "mp4".into(),
            notes: vec!["Conteneur MP4. Aucune détection de deepfake n'est effectuée.".into()],
        });
    }
    if bytes.len() >= 4 && bytes[0] == 0x1a && bytes[1] == 0x45 && bytes[2] == 0xdf && bytes[3] == 0xa3 {
        return Ok(MediaFacts {
            mime: "video/webm".into(),
            extension: "webm".into(),
            notes: vec!["Conteneur WebM. Aucune détection de deepfake n'est effectuée.".into()],
        });
    }
    anyhow::bail!("vidéo illisible")
}

pub fn ffmpeg_extract(bytes: &[u8], extension: &str) -> (Option<Vec<u8>>, Vec<Vec<u8>>) {
    let dir = std::env::temp_dir().join(format!("proofnews-{}", uuid::Uuid::new_v4()));
    if std::fs::create_dir_all(&dir).is_err() {
        return (None, Vec::new());
    }
    let source = dir.join(format!("source.{extension}"));
    if std::fs::write(&source, bytes).is_err() {
        let _ = std::fs::remove_dir_all(&dir);
        return (None, Vec::new());
    }
    let wav_path = dir.join("audio.wav");
    let audio = std::process::Command::new("ffmpeg")
        .args(["-y", "-i"])
        .arg(&source)
        .args(["-vn", "-ac", "1", "-ar", "16000", "-f", "wav"])
        .arg(&wav_path)
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|_| std::fs::read(&wav_path).ok())
        .filter(|audio| !audio.is_empty());
    let mut frames = Vec::new();
    for index in 1..=3 {
        let frame = dir.join(format!("frame-{index}.jpg"));
        let extracted = std::process::Command::new("ffmpeg")
            .args(["-y", "-ss", &format!("{}", index * 2), "-i"])
            .arg(&source)
            .args(["-frames:v", "1", "-q:v", "5"])
            .arg(&frame)
            .output()
            .ok()
            .filter(|output| output.status.success())
            .and_then(|_| std::fs::read(&frame).ok());
        if let Some(jpeg) = extracted {
            if !jpeg.is_empty() {
                frames.push(jpeg);
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    (audio, frames)
}

fn jpeg_size(bytes: &[u8]) -> Option<(u16, u16)> {
    let mut index = 2;
    while index + 9 < bytes.len() {
        if bytes[index] != 0xff {
            index += 1;
            continue;
        }
        let marker = bytes[index + 1];
        if marker == 0xc0 || marker == 0xc2 {
            let height = u16::from_be_bytes([bytes[index + 5], bytes[index + 6]]);
            let width = u16::from_be_bytes([bytes[index + 7], bytes[index + 8]]);
            return Some((width, height));
        }
        if index + 3 >= bytes.len() {
            break;
        }
        let length = u16::from_be_bytes([bytes[index + 2], bytes[index + 3]]) as usize;
        if length < 2 {
            break;
        }
        index += 2 + length;
    }
    None
}

fn jpeg_exif_notes(bytes: &[u8]) -> Vec<String> {
    let mut index = 2;
    while index + 4 < bytes.len() {
        if bytes[index] != 0xff {
            break;
        }
        let marker = bytes[index + 1];
        let length = u16::from_be_bytes([bytes[index + 2], bytes[index + 3]]) as usize;
        if length < 2 || index + 2 + length > bytes.len() {
            break;
        }
        if marker == 0xe1 {
            let segment = &bytes[index + 4..index + 2 + length];
            if segment.starts_with(b"Exif\0\0") {
                return vec!["Métadonnées EXIF présentes. Elles ne prouvent ni l'authenticité ni une manipulation.".into()];
            }
        }
        if marker == 0xda {
            break;
        }
        index += 2 + length;
    }
    vec!["Aucune métadonnée EXIF. C'est fréquent après un partage, et ce n'est pas un indice de manipulation.".into()]
}

pub fn normalized_from_notes(text: String) -> NormalizedContent {
    let cleaned = clean_text(&text);
    let language = detect_language(&cleaned).unwrap_or_else(|| "und".to_string());
    let mut metadata = HashMap::new();
    let signals = alert_signals(&cleaned);
    if !signals.is_empty() {
        metadata.insert("signaux_alerte".to_string(), signals.join(","));
    }
    let content_hash_bytes = compute_content_hash(&cleaned);
    NormalizedContent {
        text: cleaned,
        language,
        metadata,
        content_hash_bytes,
    }
}

pub fn media_document(kind: &str, notes: &[String], caption: &str, contexte: &str, observation: &str, warnings: &[String]) -> String {
    let mut parts = vec![format!(
        "{kind}. Les indices ci-dessous ne concluent pas à une manipulation ni à l'authenticité du média."
    )];
    parts.extend(notes.iter().cloned());
    if !caption.trim().is_empty() {
        parts.push(format!("Légende ou transcription : {}", caption.trim()));
    }
    if !contexte.trim().is_empty() {
        parts.push(format!("Contexte : {}", contexte.trim()));
    }
    if !observation.trim().is_empty() {
        parts.push(format!("Observation : {}", observation.trim()));
    }
    for warning in warnings {
        parts.push(format!("Avertissement : {warning}"));
    }
    clean_text(&parts.join("\n"))
}

fn validate_and_guard_url(url_str: &str) -> Result<Url> {
    let url = Url::parse(url_str).context("URL invalide")?;
    if !matches!(url.scheme(), "http" | "https") {
        anyhow::bail!("Schéma non autorisé: {}", url.scheme());
    }
    if !url.username().is_empty() || url.password().is_some() {
        anyhow::bail!("URL avec identifiants refusée");
    }
    if let Some(host) = url.host_str() {
        let host_lower = host.to_lowercase();
        if host_lower == "localhost"
            || host_lower.starts_with("127.")
            || host_lower.starts_with("10.")
            || host_lower.starts_with("192.168.")
            || host_lower.starts_with("169.254.")
            || host_lower.ends_with(".local")
        {
            anyhow::bail!("Accès aux adresses internes interdit (SSRF)");
        }
    }
    Ok(url)
}

fn clean_text(text: &str) -> String {
    text.nfc()
        .collect::<String>()
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn normalize_plain_text(input: &str) -> String {
    input
        .nfc()
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn detect_language(text: &str) -> Option<String> {
    let info = whatlang::detect(text)?;
    Some(match info.lang().code() {
        "fra" => "fr".into(),
        "eng" => "en".into(),
        other => other.to_string(),
    })
}

fn alert_signals(texte: &str) -> Vec<String> {
    let lower = texte.to_lowercase();
    let mut signals = Vec::new();
    if ["urgent", "immédiat", "immediat", "dernière chance", "breaking"]
        .iter()
        .any(|word| lower.contains(word))
    {
        signals.push("urgence".into());
    }
    if ["partage", "partager", "envoie à tous", "forward"]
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
) -> Result<(Url, String)> {
    let mut current = start;
    for hop in 0..=MAX_REDIRECTS {
        assert_public_url(&current)
            .await
            .map_err(|err| anyhow::anyhow!("{err}"))?;

        let response = tokio::time::timeout(
            std::time::Duration::from_secs(FETCH_TIMEOUT_SECS),
            http.get(current.clone())
                .header("User-Agent", "ProofNews/0.1 (verification)")
                .send(),
        )
        .await
        .context("délai dépassé")?
        .context("requête HTTP")?;

        if response.status().is_redirection() {
            anyhow::ensure!(hop < MAX_REDIRECTS, "trop de redirections (max 5)");
            let location = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|value| value.to_str().ok())
                .context("redirection sans Location")?;
            current = current.join(location).context("URL de redirection")?;
            continue;
        }

        anyhow::ensure!(
            response.status().is_success(),
            "HTTP {}",
            response.status()
        );
        let bytes = response.bytes().await.context("lecture du corps")?;
        anyhow::ensure!(bytes.len() <= MAX_BODY_BYTES, "page trop volumineuse");
        let html = String::from_utf8_lossy(&bytes).into_owned();
        return Ok((current, html));
    }
    anyhow::bail!("trop de redirections (max 5)")
}

fn compute_content_hash(text: &str) -> Vec<u8> {
    use tiny_keccak::{Hasher, Keccak};
    let mut hasher = Keccak::v256();
    hasher.update(text.as_bytes());
    let mut out = [0u8; 32];
    hasher.finalize(&mut out);
    out.to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_normalize_text() {
        let result = normalize_text("  Bonjour le monde!  ", None).await.unwrap();
        assert_eq!(result.content_type, ContentType::Texte);
        assert_eq!(result.normalized.text, "Bonjour le monde!");
    }

    #[test]
    fn test_validate_url_ssrf() {
        assert!(validate_and_guard_url("https://example.com").is_ok());
        assert!(validate_and_guard_url("http://localhost").is_err());
        assert!(validate_and_guard_url("http://127.0.0.1").is_err());
        assert!(validate_and_guard_url("http://192.168.1.1").is_err());
        assert!(validate_and_guard_url("ftp://example.com").is_err());
    }

    #[test]
    fn test_compute_content_hash() {
        let hash1 = compute_content_hash("test");
        let hash2 = compute_content_hash("test");
        let hash3 = compute_content_hash("different");
        assert_eq!(hash1, hash2);
        assert_ne!(hash1, hash3);
        assert_eq!(hash1.len(), 32);
    }
}
