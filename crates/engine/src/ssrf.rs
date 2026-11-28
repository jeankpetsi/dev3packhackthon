use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use url::Url;

#[derive(Debug)]
pub enum SsrfError {
    Scheme,
    Host,
    Credentials,
    Dns,
    PrivateAddress(IpAddr),
}

impl std::fmt::Display for SsrfError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SsrfError::Scheme => write!(f, "schéma non HTTP/HTTPS"),
            SsrfError::Host => write!(f, "hôte manquant ou interdit"),
            SsrfError::Credentials => write!(f, "URL avec identifiants refusée"),
            SsrfError::Dns => write!(f, "résolution DNS impossible"),
            SsrfError::PrivateAddress(ip) => {
                write!(f, "adresse interne ou privée refusée ({ip})")
            }
        }
    }
}

fn forbidden_v4(ip: Ipv4Addr) -> bool {
    ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_documentation()
        || ip.octets()[0] == 0
}

fn forbidden_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => forbidden_v4(v4),
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return forbidden_v4(v4);
            }
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || v6.is_unique_local()
                || v6.is_unicast_link_local()
        }
    }
}

fn blocked_hostname(host: &str) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    host == "localhost"
        || host == "localhost.localdomain"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.ends_with(".internal")
}

pub async fn assert_public_url(url: &Url) -> Result<(), SsrfError> {
    if url.scheme() != "http" && url.scheme() != "https" {
        return Err(SsrfError::Scheme);
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(SsrfError::Credentials);
    }
    let host = url.host_str().ok_or(SsrfError::Host)?;
    if blocked_hostname(host) {
        return Err(SsrfError::Host);
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        if forbidden_ip(ip) {
            return Err(SsrfError::PrivateAddress(ip));
        }
        return Ok(());
    }

    let port = url.port_or_known_default().unwrap_or(80);
    let lookup = format!("{host}:{port}");
    let addrs: Vec<SocketAddr> = tokio::net::lookup_host(&lookup)
        .await
        .map_err(|_| SsrfError::Dns)?
        .collect();
    if addrs.is_empty() {
        return Err(SsrfError::Dns);
    }
    for addr in addrs {
        if forbidden_ip(addr.ip()) {
            return Err(SsrfError::PrivateAddress(addr.ip()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_loopback_literal() {
        assert!(forbidden_ip(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1))));
        assert!(forbidden_ip(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1))));
        assert!(forbidden_ip(IpAddr::V4(Ipv4Addr::new(169, 254, 169, 254))));
    }
}
