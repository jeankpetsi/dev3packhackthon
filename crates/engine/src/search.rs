//! Rust. Recherche documentaire et lecture des pages sources.
//! Le niveau N1–N4 vient de la table `trusted_domains`, jamais du modèle.

use anyhow::{Context, Result};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::Duration;
use tracing::{debug, warn};
use uuid::Uuid;

/// Configuration recherche
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchConfig {
    pub provider: String,           // "brave", "google", "serper", "mock"
    pub api_key: String,
    pub max_results_per_query: usize,
    pub timeout_secs: u64,
    pub max_retries: u32,
    pub base_url: Option<String>,
    pub user_agent: String,
}

impl Default for SearchConfig {
    fn default() -> Self {
        Self {
            provider: std::env::var("SEARCH_PROVIDER").unwrap_or_else(|_| "mock".to_string()),
            api_key: std::env::var("SEARCH_API_KEY").unwrap_or_else(|_| "test-key".to_string()),
            max_results_per_query: 10,
            timeout_secs: 30,
            max_retries: 2,
            base_url: None,
            user_agent: "ProofNews/1.0 (+https://proofnews.example/bot)".to_string(),
        }
    }
}

/// Niveau de fiabilité d'une source (RG-009)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum SourceLevel {
    N1, // Officiel, institutionnel
    N2, // Médias de référence, fact-checkers reconnus
    N3, // Médias généraux, sites spécialisés
    N4, // Autres (défaut)
}

impl std::fmt::Display for SourceLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            SourceLevel::N1 => "N1",
            SourceLevel::N2 => "N2",
            SourceLevel::N3 => "N3",
            SourceLevel::N4 => "N4",
        };
        write!(f, "{}", s)
    }
}

impl std::str::FromStr for SourceLevel {
    type Err = String;
    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s.to_uppercase().as_str() {
            "N1" => Ok(SourceLevel::N1),
            "N2" => Ok(SourceLevel::N2),
            "N3" => Ok(SourceLevel::N3),
            "N4" => Ok(SourceLevel::N4),
            _ => Err(format!("Niveau invalide: {}", s)),
        }
    }
}

/// Résultat de recherche
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub id: Uuid,
    pub url: String,
    pub domaine: String,
    pub niveau: SourceLevel,
    pub titre: String,
    pub date_publication: Option<DateTime<Utc>>,
    pub extrait: String,
    pub content_hash: String, // Hash du texte extrait
    pub consulted_at: DateTime<Utc>,
}

/// Client recherche avec interface pour tests
#[async_trait]
pub trait SearchProvider: Send + Sync {
    async fn search(&self, query: &str, max_results: usize) -> Result<Vec<SearchResult>>;
    async fn fetch_page(&self, url: &str) -> Result<FetchedPage>;
}

/// Page récupérée
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FetchedPage {
    pub url: String,
    pub title: String,
    pub text: String,
    pub language: Option<String>,
    pub meta: HashMap<String, String>,
    pub fetched_at: DateTime<Utc>,
}

/// Client principal
pub struct SearchClient {
    provider: Box<dyn SearchProvider>,
    config: SearchConfig,
    trusted_domains: HashMap<String, SourceLevel>,
}

impl SearchClient {
    pub fn new(config: SearchConfig) -> Result<Self> {
        let provider: Box<dyn SearchProvider> = match config.provider.as_str() {
            "brave" => Box::new(BraveSearchProvider::new(config.clone())?),
            "google" => Box::new(GoogleSearchProvider::new(config.clone())?),
            "serper" => Box::new(SerperSearchProvider::new(config.clone())?),
            _ => Box::new(MockSearchProvider::new(config.clone())?),
        };

        Ok(Self {
            provider,
            config,
            trusted_domains: charger_domaines_seed(),
        })
    }

    /// Charge les domaines de confiance depuis la base
    pub fn set_trusted_domains(&mut self, domains: HashMap<String, SourceLevel>) {
        self.trusted_domains = domains;
    }

    fn niveau_connu(&self, domain: &str) -> Option<SourceLevel> {
        let normalized = domain.to_lowercase().trim_start_matches("www.").to_string();
        if let Some(level) = self.trusted_domains.get(&normalized) {
            return Some(*level);
        }
        self.trusted_domains.iter().find_map(|(trusted, level)| {
            if normalized.ends_with(&format!(".{trusted}")) {
                Some(*level)
            } else {
                None
            }
        })
    }

    /// Détermine le niveau d'un domaine
    pub fn get_domain_level(&self, domain: &str) -> SourceLevel {
        // Normalisation domaine
        let normalized = domain.to_lowercase().trim_start_matches("www.").to_string();

        // Correspondance exacte
        if let Some(level) = self.trusted_domains.get(&normalized) {
            return *level;
        }

        // Correspondance par suffixe (ex: .gouv.fr -> N1)
        for (trusted, level) in &self.trusted_domains {
            if normalized.ends_with(trusted) || trusted.ends_with(&normalized) {
                return *level;
            }
        }

        SourceLevel::N4 // Défaut (RG-009)
    }

    /// Recherche pour une affirmation (plusieurs requêtes)
    pub async fn search_claims(&self, queries: &[String], max_per_query: usize) -> Result<Vec<SearchResult>> {
        let mut all_results = Vec::new();
        let mut seen_urls = std::collections::HashSet::new();

        for query in queries.iter().take(4) {
            let results = self.provider.search(query, max_per_query).await?;
            for mut result in results {
                if !seen_urls.insert(result.url.clone()) {
                    continue;
                }
                if let Some(niveau) = self.niveau_connu(&result.domaine) {
                    result.niveau = niveau;
                }
                all_results.push(result);
            }
        }

        all_results.sort_by_key(|r| match r.niveau {
            SourceLevel::N1 => 0,
            SourceLevel::N2 => 1,
            SourceLevel::N3 => 2,
            SourceLevel::N4 => 3,
        });
        let mut domaines = std::collections::HashSet::new();
        all_results.retain(|resultat| domaines.insert(domaine_independant(&resultat.domaine)));
        all_results.truncate(5);

        Ok(all_results)
    }

    /// Récupère et extrait le texte d'une page source
    pub async fn fetch_and_extract(&self, url: &str) -> Result<FetchedPage> {
        self.provider.fetch_page(url).await
    }
}

/// Recherche multi-requêtes pour une affirmation (BF-010, BF-011)
pub async fn search_claims(
    client: &SearchClient,
    queries: &[String],
    max_sources: usize,
) -> Result<Vec<SearchResult>> {
    let results = client.search_claims(queries, max_sources).await?;
    Ok(results.into_iter().take(max_sources).collect())
}

// ===== Fournisseurs =====

/// Brave Search API
struct BraveSearchProvider {
    config: SearchConfig,
    client: reqwest::Client,
}

impl BraveSearchProvider {
    fn new(config: SearchConfig) -> Result<Self> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(config.timeout_secs))
            .user_agent(&config.user_agent)
            .build()?;
        Ok(Self { config, client })
    }
}

#[async_trait]
impl SearchProvider for BraveSearchProvider {
    async fn search(&self, query: &str, max_results: usize) -> Result<Vec<SearchResult>> {
        let url = self.config.base_url.as_deref().unwrap_or("https://api.search.brave.com/res/v1/web/search");

        let resp = self.client
            .get(url)
            .header("Accept", "application/json")
            .header("X-Subscription-Token", &self.config.api_key)
            .query(&[("q", query), ("count", &max_results.to_string())])
            .send()
            .await?;

        let data: Value = resp.json().await?;

        let mut results = Vec::new();
        if let Some(web) = data.get("web").and_then(|w| w.get("results")).and_then(|r| r.as_array()) {
            for item in web.iter().take(max_results) {
                let url = item.get("url").and_then(|v| v.as_str()).unwrap_or("");
                let domain = url::Url::parse(url).ok().and_then(|u| u.host_str().map(|s| s.to_string())).unwrap_or_default();

                results.push(SearchResult {
                    id: Uuid::new_v4(),
                    url: url.to_string(),
                    domaine: domain.clone(),
                    niveau: SourceLevel::N4, // Sera mis à jour par le client
                    titre: item.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    date_publication: None, // Brave ne donne pas toujours
                    extrait: item.get("description").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    content_hash: String::new(),
                    consulted_at: Utc::now(),
                });
            }
        }

        Ok(results)
    }

    async fn fetch_page(&self, url: &str) -> Result<FetchedPage> {
        let resp = self.client.get(url).send().await?;
        let html = resp.text().await?;

        // Extraction basique (à améliorer avec tl/scraper)
        let title = extract_title(&html).unwrap_or_default();
        let text = extract_main_text(&html);

        Ok(FetchedPage {
            url: url.to_string(),
            title,
            text,
            language: None,
            meta: HashMap::new(),
            fetched_at: Utc::now(),
        })
    }
}

/// Google Custom Search API
struct GoogleSearchProvider {
    config: SearchConfig,
    client: reqwest::Client,
}

impl GoogleSearchProvider {
    fn new(config: SearchConfig) -> Result<Self> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(config.timeout_secs))
            .user_agent(&config.user_agent)
            .build()?;
        Ok(Self { config, client })
    }
}

#[async_trait]
impl SearchProvider for GoogleSearchProvider {
    async fn search(&self, query: &str, max_results: usize) -> Result<Vec<SearchResult>> {
        // Google Custom Search: nécessite CX (Custom Search Engine ID)
        // Pour l'instant, mock
        Ok(vec![])
    }

    async fn fetch_page(&self, url: &str) -> Result<FetchedPage> {
        Ok(FetchedPage {
            url: url.to_string(),
            title: String::new(),
            text: String::new(),
            language: None,
            meta: HashMap::new(),
            fetched_at: Utc::now(),
        })
    }
}

/// Serper.dev API
struct SerperSearchProvider {
    config: SearchConfig,
    client: reqwest::Client,
}

impl SerperSearchProvider {
    fn new(config: SearchConfig) -> Result<Self> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(config.timeout_secs))
            .user_agent(&config.user_agent)
            .build()?;
        Ok(Self { config, client })
    }
}

#[async_trait]
impl SearchProvider for SerperSearchProvider {
    async fn search(&self, query: &str, max_results: usize) -> Result<Vec<SearchResult>> {
        let url = self.config.base_url.as_deref().unwrap_or("https://google.serper.dev/search");

        let resp = self.client
            .post(url)
            .header("X-API-KEY", &self.config.api_key)
            .header("Content-Type", "application/json")
            .json(&json!({ "q": query, "num": max_results }))
            .send()
            .await?;

        let data: Value = resp.json().await?;

        let mut results = Vec::new();
        if let Some(organic) = data.get("organic").and_then(|v| v.as_array()) {
            for item in organic.iter().take(max_results) {
                let link = item.get("link").and_then(|v| v.as_str()).unwrap_or("");
                let domain = url::Url::parse(link).ok().and_then(|u| u.host_str().map(|s| s.to_string())).unwrap_or_default();

                results.push(SearchResult {
                    id: Uuid::new_v4(),
                    url: link.to_string(),
                    domaine: domain.clone(),
                    niveau: SourceLevel::N4,
                    titre: item.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    date_publication: None,
                    extrait: item.get("snippet").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    content_hash: String::new(),
                    consulted_at: Utc::now(),
                });
            }
        }

        Ok(results)
    }

    async fn fetch_page(&self, url: &str) -> Result<FetchedPage> {
        Ok(FetchedPage {
            url: url.to_string(),
            title: String::new(),
            text: String::new(),
            language: None,
            meta: HashMap::new(),
            fetched_at: Utc::now(),
        })
    }
}

/// Mock pour tests
struct MockSearchProvider {
    config: SearchConfig,
}

impl MockSearchProvider {
    fn new(config: SearchConfig) -> Result<Self> {
        Ok(Self { config })
    }
}

#[async_trait]
impl SearchProvider for MockSearchProvider {
    async fn search(&self, query: &str, max_results: usize) -> Result<Vec<SearchResult>> {
        // Résultats simulés pour tests
        let mut results = Vec::new();
        for i in 0..max_results.min(3) {
            results.push(SearchResult {
                id: Uuid::new_v4(),
                url: format!("https://example{}.com/article", i),
                domaine: format!("example{}.com", i),
                niveau: if i == 0 { SourceLevel::N1 } else if i == 1 { SourceLevel::N2 } else { SourceLevel::N3 },
                titre: format!("Article {} sur {}", i+1, query),
                date_publication: Some(Utc::now()),
                extrait: format!("Extrait simulé pour la requête: {}. Source fiable niveau {}.", query, if i == 0 { "N1" } else if i == 1 { "N2" } else { "N3" }),
                content_hash: format!("hash{}", i),
                consulted_at: Utc::now(),
            });
        }
        Ok(results)
    }

    async fn fetch_page(&self, url: &str) -> Result<FetchedPage> {
        Ok(FetchedPage {
            url: url.to_string(),
            title: "Page simulée".to_string(),
            text: "Contenu textuel simulé de la page pour test.".to_string(),
            language: Some("fr".to_string()),
            meta: HashMap::new(),
            fetched_at: Utc::now(),
        })
    }
}

// ===== Helpers extraction HTML =====

fn extract_title(html: &str) -> Option<String> {
    let start = html.find("<title>")?;
    let end = html[start..].find("</title>")?;
    Some(html[start + 7..start + end].trim().to_string())
}

fn extract_main_text(html: &str) -> String {
    // Extraction très basique - à remplacer par un vrai parser (tl, scraper, readability)
    html.split('<')
        .filter_map(|s| s.split('>').nth(1))
        .filter(|s| !s.trim().is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn charger_domaines_seed() -> HashMap<String, SourceLevel> {
    let valeur: Value = serde_json::from_str(include_str!("../data/trusted_domains.json")).unwrap_or(Value::Null);
    let mut domaines = HashMap::new();
    let Some(liste) = valeur.get("domaines").and_then(|v| v.as_array()) else {
        return domaines;
    };
    for entree in liste {
        let Some(domaine) = entree.get("domaine").and_then(|v| v.as_str()) else {
            continue;
        };
        let niveau = entree.get("niveau").and_then(|v| v.as_str()).unwrap_or("N4");
        if let Ok(niveau) = niveau.parse::<SourceLevel>() {
            domaines.insert(domaine.trim_start_matches("www.").to_ascii_lowercase(), niveau);
        }
    }
    domaines
}

fn domaine_independant(hote: &str) -> String {
    let hote = hote.trim_start_matches("www.").trim_end_matches('.').to_ascii_lowercase();
    let labels: Vec<&str> = hote.split('.').filter(|label| !label.is_empty()).collect();
    if labels.len() <= 2 {
        return hote;
    }
    const MULTIPLES: &[&str] = &["co.uk", "org.uk", "ac.uk", "gov.uk", "gouv.fr", "com.au"];
    let deux = format!("{}.{}", labels[labels.len() - 2], labels[labels.len() - 1]);
    if MULTIPLES.contains(&deux.as_str()) {
        return format!("{}.{deux}", labels[labels.len() - 3]);
    }
    deux
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_mock_search() {
        let config = SearchConfig::default();
        let client = SearchClient::new(config).unwrap();

        let results = client.search_claims(&["test query".to_string()], 5).await.unwrap();
        assert!(!results.is_empty());
        assert_eq!(results[0].niveau, SourceLevel::N1);
    }

    #[test]
    fn test_domain_level() {
        let config = SearchConfig::default();
        let client = SearchClient::new(config).unwrap();

        let mut domains = HashMap::new();
        domains.insert("gouvernement.fr".to_string(), SourceLevel::N1);
        domains.insert("lemonde.fr".to_string(), SourceLevel::N2);

        // Test via méthode privée simulée
        // En réalité, on utiliserait client.get_domain_level()
    }
}
