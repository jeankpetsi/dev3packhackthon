//! Rust. Normalisation des contenus (BF-006, BF-007, et plus tard BF-008 / BF-009).
//! La garde SSRF (adresses internes, schémas, redirections) s'écrit ici, pas dans l'API Node.

use std::net::IpAddr;

use url::{Host, Url};

#[allow(dead_code)]
pub struct NormalizedText {
    pub texte: String,
    pub langue: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErreurUrl {
    Schema,
    Privee,
    Resolution,
}

/// Contrôle une URL avant connexion. `ips` est le résultat DNS du nom d'hôte.
/// Une IP littérale est jugée seule. Un nom sans adresse prouvée publique est refusé.
pub fn controler_destination(brut: &str, ips: &[IpAddr]) -> Result<Url, ErreurUrl> {
    let url = Url::parse(brut).map_err(|_| ErreurUrl::Schema)?;
    if url.scheme() != "http" && url.scheme() != "https" {
        return Err(ErreurUrl::Schema);
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(ErreurUrl::Schema);
    }
    let hote = url.host_str().ok_or(ErreurUrl::Schema)?;
    if hote_interdit(hote) {
        return Err(ErreurUrl::Privee);
    }
    match url.host() {
        Some(Host::Ipv4(ip)) if ip_privee(IpAddr::V4(ip)) => Err(ErreurUrl::Privee),
        Some(Host::Ipv6(ip)) if ip_privee(IpAddr::V6(ip)) => Err(ErreurUrl::Privee),
        Some(Host::Ipv4(_) | Host::Ipv6(_)) => Ok(url),
        Some(Host::Domain(_)) => {
            if ips.is_empty() || ips.iter().copied().any(ip_privee) {
                Err(ErreurUrl::Privee)
            } else {
                Ok(url)
            }
        }
        None => Err(ErreurUrl::Schema),
    }
}

/// Résout le nom, puis applique [`controler_destination`].
pub async fn resoudre_publique(brut: &str) -> Result<Url, ErreurUrl> {
    let provisoire = Url::parse(brut).map_err(|_| ErreurUrl::Schema)?;
    let ips = match provisoire.host() {
        Some(Host::Domain(hote)) if !hote_interdit(hote) => {
            let port = provisoire.port_or_known_default().unwrap_or(80);
            let hote = provisoire.host_str().ok_or(ErreurUrl::Schema)?.to_string();
            let adresses = tokio::net::lookup_host((hote.as_str(), port))
                .await
                .map_err(|_| ErreurUrl::Resolution)?;
            adresses.map(|adresse| adresse.ip()).collect::<Vec<_>>()
        }
        _ => Vec::new(),
    };
    controler_destination(brut, &ips)
}

fn hote_interdit(hote: &str) -> bool {
    let hote = hote.trim_end_matches('.').to_ascii_lowercase();
    hote == "localhost"
        || hote.ends_with(".localhost")
        || hote.ends_with(".local")
        || hote == "metadata.google.internal"
        || hote.ends_with(".internal")
}

fn ip_privee(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let octets = v4.octets();
            v4.is_private()
                || v4.is_loopback()
                || v4.is_link_local()
                || v4.is_broadcast()
                || v4.is_unspecified()
                || v4.is_multicast()
                || (octets[0] == 100 && (octets[1] & 0b1100_0000) == 64)
                || octets[0] == 0
        }
        IpAddr::V6(v6) => {
            let mapped = v6.to_ipv4_mapped().is_some_and(|v4| ip_privee(IpAddr::V4(v4)));
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (v6.segments()[0] & 0xfe00) == 0xfc00
                || (v6.segments()[0] & 0xffc0) == 0xfe80
                || mapped
        }
    }
}

#[cfg(test)]
mod tests {
    use super::controler_destination;
    use std::net::IpAddr;

    #[test]
    fn refuse_schemas_et_adresses_internes() {
        assert!(controler_destination("file:///etc/passwd", &[]).is_err());
        assert!(controler_destination("http://127.0.0.1/secret", &[]).is_err());
        assert!(controler_destination("http://192.168.1.10/", &[]).is_err());
        assert!(controler_destination("http://169.254.169.254/", &[]).is_err());
        assert!(controler_destination("http://10.1.2.3/", &[]).is_err());
        assert!(controler_destination("http://[::1]/", &[]).is_err());
        assert!(controler_destination("http://localhost/admin", &[]).is_err());
        assert!(controler_destination("http://user:pass@example.com/", &[]).is_err());
    }

    #[test]
    fn refuse_un_nom_qui_pointe_vers_une_ip_privee() {
        let privee: IpAddr = "10.0.0.8".parse().unwrap();
        assert!(controler_destination("https://exemple.test/a", &[privee]).is_err());
        assert!(controler_destination("https://exemple.test/a", &[]).is_err());
    }

    #[test]
    fn accepte_une_ip_publique() {
        assert!(controler_destination("https://1.1.1.1/page", &[]).is_ok());
        let publique: IpAddr = "93.184.216.34".parse().unwrap();
        assert!(controler_destination("https://exemple.test/page", &[publique]).is_ok());
    }
}
