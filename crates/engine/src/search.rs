//! Rust. Recherche documentaire (BF-011) et lecture des pages sources.
//! Le niveau N1–N4 vient du fichier de domaines, jamais du modèle.

use std::collections::{HashSet, VecDeque};
#[cfg(test)]
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use async_trait::async_trait;
use chrono::Utc;
use proofnews_canonical::keccak256_hex;
use reqwest::header::{HeaderMap, LOCATION};
use serde::Deserialize;
use url::Url;

use crate::ingest::{self, ErreurUrl};
use crate::llm::Affirmation;

const MAX_SOURCES: usize = 5;
const MAX_LECTURES: usize = 8;
const MAX_EXTRAIT: usize = 500;
const MAX_OCTETS: usize = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
pub enum Niveau {
    N1,
    N2,
    N3,
    N4,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultatBrut {
    pub url: String,
    pub titre: Option<String>,
    pub extrait: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceRetenue {
    pub url: String,
    pub domaine: String,
    pub niveau: Niveau,
    pub titre: Option<String>,
    pub extrait: String,
    pub empreinte_texte: String,
    pub consultee_le: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DossierAffirmation {
    pub affirmation: String,
    pub sources: Vec<SourceRetenue>,
    pub inaccessibles: Vec<String>,
    pub peu_de_resultats: bool,
    pub avertissement: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DossierRecherche {
    pub dossiers: Vec<DossierAffirmation>,
    pub appels: u32,
    pub degrade: bool,
}

#[derive(Debug)]
pub enum ErreurRecherche {
    Quota(String),
    Panne(String),
}

impl std::fmt::Display for ErreurRecherche {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Quota(message) | Self::Panne(message) => write!(f, "{message}"),
        }
    }
}

#[derive(Debug)]
pub enum ErreurPage {
    Interdite(ErreurUrl),
    Lecture(String),
}

#[async_trait]
pub trait RechercheWeb: Send + Sync {
    async fn chercher(&self, requete: &str) -> Result<Vec<ResultatBrut>, ErreurRecherche>;
    fn nom(&self) -> &str;
}

#[async_trait]
pub trait LecteurPage: Send + Sync {
    async fn lire(&self, url: &str) -> Result<PageLue, ErreurPage>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageLue {
    pub texte: String,
}

#[derive(Debug, Clone)]
struct Candidat {
    url: String,
    domaine: String,
    niveau: Niveau,
    titre: Option<String>,
    extrait: Option<String>,
}

pub struct Catalogue {
    niveaux: Vec<(String, Niveau)>,
    interdits: Vec<String>,
}

impl Catalogue {
    pub fn depuis_json(contenu: &str) -> Result<Self, String> {
        let fichier: FichierDomaines =
            serde_json::from_str(contenu).map_err(|erreur| erreur.to_string())?;
        let mut niveaux = Vec::new();
        for entree in fichier.domaines {
            let domaine = normaliser_hote(&entree.domaine);
            if domaine.is_empty() {
                return Err("domaine vide".into());
            }
            niveaux.push((domaine, entree.niveau));
        }
        niveaux.sort_by(|gauche, droite| droite.0.len().cmp(&gauche.0.len()));
        let interdits = fichier
            .interdits
            .into_iter()
            .map(|hote| normaliser_hote(&hote))
            .filter(|hote| !hote.is_empty())
            .collect();
        Ok(Self { niveaux, interdits })
    }

    pub fn defaut() -> Self {
        Self::depuis_json(include_str!("../data/trusted_domains.json"))
            .expect("liste de domaines embarquée")
    }

    pub fn niveau_de(&self, hote: &str) -> Niveau {
        let hote = normaliser_hote(hote);
        self.niveaux
            .iter()
            .find(|(domaine, _)| hote == *domaine || hote.ends_with(&format!(".{domaine}")))
            .map(|(_, niveau)| *niveau)
            .unwrap_or(Niveau::N4)
    }

    fn interdit(&self, hote: &str) -> bool {
        let hote = normaliser_hote(hote);
        self.interdits
            .iter()
            .any(|domaine| hote == *domaine || hote.ends_with(&format!(".{domaine}")))
    }
}

#[derive(Deserialize)]
struct FichierDomaines {
    domaines: Vec<EntreeDomaine>,
    #[serde(default)]
    interdits: Vec<String>,
}

#[derive(Deserialize)]
struct EntreeDomaine {
    domaine: String,
    niveau: Niveau,
}

/// Filtre, classe N1–N4 et ne garde qu'une source par domaine indépendant (RG-010).
fn classer(resultats: &[ResultatBrut], catalogue: &Catalogue) -> Vec<Candidat> {
    let mut vus = HashSet::new();
    let mut candidats = Vec::new();
    for resultat in resultats {
        let Some(url) = url_utilisable(&resultat.url) else {
            continue;
        };
        let Some(hote) = url.host_str().map(normaliser_hote) else {
            continue;
        };
        if hote.is_empty() || catalogue.interdit(&hote) {
            continue;
        }
        if let Some(ip) = hote.parse::<IpAddr>().ok() {
            if ingest::controler_destination(url.as_str(), &[]).is_err() {
                let _ = ip;
                continue;
            }
        }
        let cle = cle_url(&url);
        if !vus.insert(cle) {
            continue;
        }
        candidats.push(Candidat {
            url: url.to_string(),
            domaine: hote.clone(),
            niveau: catalogue.niveau_de(&hote),
            titre: resultat.titre.clone(),
            extrait: resultat.extrait.clone(),
        });
    }
    candidats.sort_by(|gauche, droite| {
        gauche
            .niveau
            .cmp(&droite.niveau)
            .then_with(|| gauche.url.cmp(&droite.url))
    });
    let mut gardes = Vec::new();
    let mut domaines = HashSet::new();
    for candidat in candidats {
        let cle = domaine_independant(&candidat.domaine);
        if domaines.insert(cle) {
            gardes.push(candidat);
        }
    }
    gardes
}

pub async fn documenter(
    recherche: &impl RechercheWeb,
    lecteur: &impl LecteurPage,
    catalogue: &Catalogue,
    affirmations: &[Affirmation],
) -> Result<DossierRecherche, ErreurRecherche> {
    let mut dossiers = Vec::new();
    let mut appels = 0u32;
    let mut succes_api = 0u32;
    let mut echecs_api = 0u32;
    let mut degrade = false;
    let mut stop = false;

    for affirmation in affirmations.iter().filter(|affirmation| affirmation.verifiable) {
        let mut bruts = Vec::new();
        if !stop {
            for requete in &affirmation.requetes {
                appels += 1;
                match recherche.chercher(requete).await {
                    Ok(liste) => {
                        succes_api += 1;
                        bruts.extend(liste);
                    }
                    Err(ErreurRecherche::Quota(message)) => {
                        degrade = true;
                        stop = true;
                        let _ = message;
                        break;
                    }
                    Err(ErreurRecherche::Panne(_)) => {
                        echecs_api += 1;
                    }
                }
            }
        }
        let candidats = classer(&bruts, catalogue);
        let mut sources = Vec::new();
        let mut inaccessibles = Vec::new();
        for candidat in candidats.into_iter().take(MAX_LECTURES) {
            if sources.len() == MAX_SOURCES {
                break;
            }
            match lecteur.lire(&candidat.url).await {
                Ok(page) => {
                    let visible = texte_visible(&page.texte);
                    let extrait = if visible.trim().is_empty() {
                        candidat.extrait.unwrap_or_default()
                    } else {
                        visible.clone()
                    };
                    let extrait = extrait_court(&extrait);
                    if extrait.is_empty() {
                        inaccessibles.push(candidat.url);
                        continue;
                    }
                    sources.push(SourceRetenue {
                        url: candidat.url,
                        domaine: candidat.domaine,
                        niveau: candidat.niveau,
                        titre: candidat.titre,
                        empreinte_texte: keccak256_hex(visible.as_bytes()),
                        extrait,
                        consultee_le: Utc::now().to_rfc3339(),
                    });
                }
                Err(_) => inaccessibles.push(candidat.url),
            }
        }
        let peu = sources.len() < 2;
        let avertissement = if degrade {
            Some("Quota de recherche atteint : moins de sources consultées.".into())
        } else if peu {
            Some("Peu de sources indépendantes.".into())
        } else {
            None
        };
        dossiers.push(DossierAffirmation {
            affirmation: affirmation.texte.clone(),
            sources,
            inaccessibles,
            peu_de_resultats: peu,
            avertissement,
        });
    }

    if succes_api == 0 && echecs_api > 0 && !degrade {
        return Err(ErreurRecherche::Panne(
            "recherche documentaire indisponible".into(),
        ));
    }
    Ok(DossierRecherche {
        dossiers,
        appels,
        degrade,
    })
}

pub struct MockRecherche {
    file: Mutex<VecDeque<Result<Vec<ResultatBrut>, ErreurRecherche>>>,
    pub appels: AtomicU32,
}

impl MockRecherche {
    pub fn reponses(items: Vec<Result<Vec<ResultatBrut>, ErreurRecherche>>) -> Self {
        Self {
            file: Mutex::new(VecDeque::from(items)),
            appels: AtomicU32::new(0),
        }
    }
}

#[async_trait]
impl RechercheWeb for MockRecherche {
    async fn chercher(&self, _requete: &str) -> Result<Vec<ResultatBrut>, ErreurRecherche> {
        self.appels.fetch_add(1, Ordering::SeqCst);
        self.file
            .lock()
            .expect("file recherche")
            .pop_front()
            .unwrap_or(Ok(Vec::new()))
    }

    fn nom(&self) -> &str {
        "mock"
    }
}

#[cfg(test)]
pub(crate) struct MockPages {
    pages: HashMap<String, Result<String, String>>,
}

#[cfg(test)]
impl MockPages {
    pub(crate) fn nouvelles(pages: HashMap<String, Result<String, String>>) -> Self {
        Self { pages }
    }
}

#[cfg(test)]
#[async_trait]
impl LecteurPage for MockPages {
    async fn lire(&self, url: &str) -> Result<PageLue, ErreurPage> {
        match self.pages.get(url) {
            Some(Ok(texte)) => Ok(PageLue {
                texte: texte.clone(),
            }),
            Some(Err(message)) => Err(ErreurPage::Lecture(message.clone())),
            None => Err(ErreurPage::Lecture("page absente".into())),
        }
    }
}

pub struct ClientBrave {
    http: reqwest::Client,
    cle: String,
}

impl ClientBrave {
    pub fn nouveau(cle: String) -> Self {
        Self {
            http: client_http(),
            cle,
        }
    }
}

#[async_trait]
impl RechercheWeb for ClientBrave {
    async fn chercher(&self, requete: &str) -> Result<Vec<ResultatBrut>, ErreurRecherche> {
        let mut derniere = String::from("échec réseau");
        for essai in 0..3 {
            if essai > 0 {
                tokio::time::sleep(Duration::from_millis(200 * 2u64.pow(essai - 1))).await;
            }
            match self.une_requete(requete).await {
                Ok(resultats) => return Ok(resultats),
                Err(ErreurRecherche::Quota(message)) => {
                    return Err(ErreurRecherche::Quota(message));
                }
                Err(ErreurRecherche::Panne(message)) => derniere = message,
            }
        }
        Err(ErreurRecherche::Panne(derniere))
    }

    fn nom(&self) -> &str {
        "brave"
    }
}

impl ClientBrave {
    async fn une_requete(&self, requete: &str) -> Result<Vec<ResultatBrut>, ErreurRecherche> {
        let reponse = self
            .http
            .get("https://api.search.brave.com/res/v1/web/search")
            .header("X-Subscription-Token", &self.cle)
            .header("Accept", "application/json")
            .query(&[("q", requete), ("count", "8")])
            .send()
            .await
            .map_err(|erreur| ErreurRecherche::Panne(erreur.to_string()))?;
        let statut = reponse.status();
        if statut.as_u16() == 429 {
            return Err(ErreurRecherche::Quota(
                "quota de recherche atteint".into(),
            ));
        }
        if !statut.is_success() {
            return Err(ErreurRecherche::Panne(format!("HTTP {statut}")));
        }
        let corps: BraveReponse = reponse
            .json()
            .await
            .map_err(|erreur| ErreurRecherche::Panne(erreur.to_string()))?;
        let resultats = corps
            .web
            .and_then(|web| web.results)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|resultat| {
                let url = resultat.url?;
                Some(ResultatBrut {
                    url,
                    titre: resultat.title,
                    extrait: resultat.description,
                })
            })
            .collect();
        Ok(resultats)
    }
}

#[derive(Deserialize)]
struct BraveReponse {
    web: Option<BraveWeb>,
}

#[derive(Deserialize)]
struct BraveWeb {
    results: Option<Vec<BraveResultat>>,
}

#[derive(Deserialize)]
struct BraveResultat {
    url: Option<String>,
    title: Option<String>,
    description: Option<String>,
}

pub struct LecteurHttp {
    http: reqwest::Client,
}

impl LecteurHttp {
    pub fn nouveau() -> Self {
        Self { http: client_http() }
    }
}

#[async_trait]
impl LecteurPage for LecteurHttp {
    async fn lire(&self, url_initial: &str) -> Result<PageLue, ErreurPage> {
        let mut courant = url_initial.to_string();
        for redirection in 0..=5 {
            ingest::resoudre_publique(&courant)
                .await
                .map_err(ErreurPage::Interdite)?;
            let reponse = self
                .http
                .get(&courant)
                .send()
                .await
                .map_err(|erreur| ErreurPage::Lecture(erreur.to_string()))?;
            let statut = reponse.status();
            if statut.is_redirection() {
                if redirection == 5 {
                    return Err(ErreurPage::Lecture("trop de redirections".into()));
                }
                let lieu = reponse
                    .headers()
                    .get(LOCATION)
                    .and_then(|valeur| valeur.to_str().ok())
                    .ok_or_else(|| ErreurPage::Lecture("redirection sans cible".into()))?
                    .to_string();
                courant = joindre(&courant, &lieu)?;
                continue;
            }
            if !statut.is_success() {
                return Err(ErreurPage::Lecture(format!("HTTP {statut}")));
            }
            let type_contenu = reponse
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|valeur| valeur.to_str().ok())
                .unwrap_or("")
                .to_ascii_lowercase();
            if type_contenu.starts_with("image/")
                || type_contenu.starts_with("video/")
                || type_contenu.starts_with("audio/")
            {
                return Err(ErreurPage::Lecture("contenu non textuel".into()));
            }
            let octets = reponse
                .bytes()
                .await
                .map_err(|erreur| ErreurPage::Lecture(erreur.to_string()))?;
            if octets.len() > MAX_OCTETS {
                return Err(ErreurPage::Lecture("page trop volumineuse".into()));
            }
            return Ok(PageLue {
                texte: String::from_utf8_lossy(&octets).into_owned(),
            });
        }
        Err(ErreurPage::Lecture("lecture interrompue".into()))
    }
}

pub enum ClientRecherche {
    Mock(MockRecherche),
    Brave(ClientBrave),
}

#[async_trait]
impl RechercheWeb for ClientRecherche {
    async fn chercher(&self, requete: &str) -> Result<Vec<ResultatBrut>, ErreurRecherche> {
        match self {
            Self::Mock(client) => client.chercher(requete).await,
            Self::Brave(client) => client.chercher(requete).await,
        }
    }

    fn nom(&self) -> &str {
        match self {
            Self::Mock(client) => client.nom(),
            Self::Brave(client) => client.nom(),
        }
    }
}

pub fn depuis_env() -> ClientRecherche {
    let fournisseur = std::env::var("SEARCH_PROVIDER").unwrap_or_default();
    let cle = std::env::var("SEARCH_API_KEY").unwrap_or_default();
    if fournisseur.eq_ignore_ascii_case("brave") && !cle.is_empty() {
        ClientRecherche::Brave(ClientBrave::nouveau(cle))
    } else {
        ClientRecherche::Mock(MockRecherche::reponses(Vec::new()))
    }
}

fn client_http() -> reqwest::Client {
    let mut entetes = HeaderMap::new();
    entetes.insert(
        reqwest::header::USER_AGENT,
        reqwest::header::HeaderValue::from_static("ProofNews/0.1"),
    );
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(15))
        .default_headers(entetes)
        .build()
        .expect("client HTTP")
}

fn joindre(courant: &str, lieu: &str) -> Result<String, ErreurPage> {
    let base = Url::parse(courant).map_err(|_| ErreurPage::Lecture("url".into()))?;
    base.join(lieu)
        .map(|url| url.to_string())
        .map_err(|_| ErreurPage::Lecture("redirection".into()))
}

fn url_utilisable(brut: &str) -> Option<Url> {
    let mut url = Url::parse(brut).ok()?;
    if url.scheme() != "http" && url.scheme() != "https" {
        return None;
    }
    url.set_fragment(None);
    let conserves: Vec<(String, String)> = url
        .query_pairs()
        .filter(|(cle, _)| {
            let cle = cle.to_ascii_lowercase();
            !cle.starts_with("utm_") && cle != "fbclid" && cle != "gclid"
        })
        .map(|(cle, valeur)| (cle.into_owned(), valeur.into_owned()))
        .collect();
    if url.query().is_some() {
        if conserves.is_empty() {
            url.set_query(None);
        } else {
            url.query_pairs_mut().clear().extend_pairs(&conserves);
        }
    }
    Some(url)
}

fn cle_url(url: &Url) -> String {
    url.to_string().trim_end_matches('/').to_string()
}

fn normaliser_hote(hote: &str) -> String {
    hote.trim()
        .trim_end_matches('.')
        .trim_start_matches("www.")
        .to_ascii_lowercase()
}

fn domaine_independant(hote: &str) -> String {
    let hote = normaliser_hote(hote);
    if hote.parse::<IpAddr>().is_ok() {
        return hote;
    }
    let labels: Vec<&str> = hote.split('.').filter(|label| !label.is_empty()).collect();
    if labels.len() <= 2 {
        return hote;
    }
    const MULTIPLES: &[&str] = &[
        "co.uk", "org.uk", "ac.uk", "gov.uk", "gouv.fr", "com.au", "co.jp",
    ];
    let deux = format!(
        "{}.{}",
        labels[labels.len() - 2],
        labels[labels.len() - 1]
    );
    if MULTIPLES.contains(&deux.as_str()) {
        return format!(
            "{}.{}.{}",
            labels[labels.len() - 3],
            labels[labels.len() - 2],
            labels[labels.len() - 1]
        );
    }
    deux
}

fn texte_visible(entree: &str) -> String {
    let mut sortie = String::new();
    let mut reste = entree;
    while !reste.is_empty() {
        if reste.starts_with('<') {
            let apres = &reste[1..];
            let bas = apres.to_ascii_lowercase();
            let fin = if bas.starts_with("script") {
                Some("</script>")
            } else if bas.starts_with("style") {
                Some("</style>")
            } else {
                None
            };
            if let Some(fin) = fin {
                let tout = reste.to_ascii_lowercase();
                if let Some(pos) = tout.find(fin) {
                    reste = &reste[pos + fin.len()..];
                    sortie.push(' ');
                    continue;
                }
            }
            if let Some(pos) = reste.find('>') {
                reste = &reste[pos + 1..];
                sortie.push(' ');
                continue;
            }
        }
        let caractere = reste.chars().next().unwrap();
        sortie.push(caractere);
        reste = &reste[caractere.len_utf8()..];
    }
    let avec_entites = sortie
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'");
    collapse(avec_entites)
}

fn collapse(texte: String) -> String {
    texte.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn extrait_court(texte: &str) -> String {
    texte.chars().take(MAX_EXTRAIT).collect()
}

#[cfg(test)]
mod tests {
    use super::{
        classer, documenter, texte_visible, Catalogue, ErreurRecherche, MockPages, MockRecherche,
        Niveau, ResultatBrut,
    };
    use crate::llm::Affirmation;
    use std::collections::HashMap;

    fn catalogue() -> Catalogue {
        Catalogue::depuis_json(
            r#"{
                "domaines": [
                    {"domaine": "who.int", "niveau": "N1"},
                    {"domaine": "reuters.com", "niveau": "N2"}
                ],
                "interdits": ["spam.test"]
            }"#,
        )
        .unwrap()
    }

    fn hit(url: &str) -> ResultatBrut {
        ResultatBrut {
            url: url.into(),
            titre: Some("titre".into()),
            extrait: Some("extrait moteur".into()),
        }
    }

    #[test]
    fn classe_n1_avant_n4_et_fusionne_le_domaine() {
        let catalogue = catalogue();
        let resultats = vec![
            hit("https://blog.exemple/a"),
            hit("https://www.who.int/news?utm_source=x"),
            hit("https://who.int/autre"),
            hit("https://spam.test/piege"),
            hit("http://127.0.0.1/local"),
            hit("https://www.reuters.com/article"),
        ];
        let classes = classer(&resultats, &catalogue);
        assert_eq!(classes.len(), 3);
        assert_eq!(classes[0].niveau, Niveau::N1);
        assert_eq!(classes[0].domaine, "who.int");
        assert_eq!(classes[1].niveau, Niveau::N2);
        assert_eq!(classes[2].niveau, Niveau::N4);
    }

    #[test]
    fn retire_le_script_du_texte() {
        let texte = texte_visible("<style>secret</style><p>Le chiffre est 12.</p><script>alert(1)</script>");
        assert_eq!(texte, "Le chiffre est 12.");
    }

    #[tokio::test]
    async fn ignore_une_page_injoignable_et_signale_le_peu_de_sources() {
        let recherche = MockRecherche::reponses(vec![Ok(vec![
            hit("https://who.int/a"),
            hit("https://reuters.com/b"),
        ])]);
        let mut pages = HashMap::new();
        pages.insert(
            "https://who.int/a".into(),
            Ok("<p>L'OMS confirme le chiffre.</p>".into()),
        );
        pages.insert(
            "https://reuters.com/b".into(),
            Err("timeout".into()),
        );
        let lecteur = MockPages::nouvelles(pages);
        let affirmation = Affirmation {
            texte: "Le chiffre est 12.".into(),
            verifiable: true,
            rang: 1,
            centrale: true,
            requetes: vec!["chiffre".into(), "oms".into()],
        };
        let dossier = documenter(&recherche, &lecteur, &catalogue(), &[affirmation])
            .await
            .unwrap();
        assert_eq!(dossier.dossiers[0].sources.len(), 1);
        assert_eq!(dossier.dossiers[0].inaccessibles.len(), 1);
        assert!(dossier.dossiers[0].peu_de_resultats);
        assert!(dossier.dossiers[0].sources[0].empreinte_texte.starts_with("0x"));
        assert!(!dossier.dossiers[0].sources[0].extrait.is_empty());
    }

    #[tokio::test]
    async fn mode_degrade_si_le_quota_est_atteint() {
        let recherche = MockRecherche::reponses(vec![
            Ok(vec![hit("https://who.int/a"), hit("https://reuters.com/b")]),
            Err(ErreurRecherche::Quota("429".into())),
        ]);
        let mut pages = HashMap::new();
        pages.insert("https://who.int/a".into(), Ok("Texte A assez long.".into()));
        pages.insert("https://reuters.com/b".into(), Ok("Texte B assez long.".into()));
        let lecteur = MockPages::nouvelles(pages);
        let affirmations = vec![
            Affirmation {
                texte: "A".into(),
                verifiable: true,
                rang: 1,
                centrale: true,
                requetes: vec!["a1".into(), "a2".into()],
            },
            Affirmation {
                texte: "B".into(),
                verifiable: true,
                rang: 2,
                centrale: false,
                requetes: vec!["b1".into(), "b2".into()],
            },
        ];
        let dossier = documenter(&recherche, &lecteur, &catalogue(), &affirmations)
            .await
            .unwrap();
        assert!(dossier.degrade);
        assert_eq!(dossier.dossiers[0].sources.len(), 2);
        assert!(dossier.dossiers[1].sources.is_empty());
        assert_eq!(recherche.appels.load(std::sync::atomic::Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn panne_totale() {
        let recherche = MockRecherche::reponses(vec![
            Err(ErreurRecherche::Panne("réseau".into())),
            Err(ErreurRecherche::Panne("réseau".into())),
        ]);
        let affirmation = Affirmation {
            texte: "A".into(),
            verifiable: true,
            rang: 1,
            centrale: true,
            requetes: vec!["a".into(), "b".into()],
        };
        let erreur = documenter(
            &recherche,
            &MockPages::nouvelles(HashMap::new()),
            &catalogue(),
            &[affirmation],
        )
        .await
        .unwrap_err();
        assert!(matches!(erreur, ErreurRecherche::Panne(_)));
    }

    #[test]
    fn la_liste_embarquée_contient_des_n1() {
        let catalogue = Catalogue::defaut();
        assert_eq!(catalogue.niveau_de("www.who.int"), Niveau::N1);
        assert_eq!(catalogue.niveau_de("blog.inconnu.example"), Niveau::N4);
    }
}
