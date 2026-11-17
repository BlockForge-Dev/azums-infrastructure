//! Explicit HTTPS ingress. Deployment identity never comes from a visitor header.
use std::net::IpAddr;

#[derive(Clone, Default)]
pub struct BrowserBoundary {
    pub hosted: bool,
    trusted_proxy: Option<IpAddr>,
}

impl BrowserBoundary {
    pub fn configure(
        environment: &str,
        origin: &str,
        approved_https_origin: Option<&str>,
        trusted_proxy: Option<&str>,
    ) -> Result<Self, &'static str> {
        super::validate_environment(environment)?;
        if let Some(approved) = approved_https_origin {
            if !matches!(environment, "sandbox" | "staging" | "production")
                || approved != origin
                || !https_origin(origin)
            {
                return Err("hosted deployment requires one exact approved HTTPS origin");
            }
            let proxy: IpAddr = trusted_proxy
                .ok_or("hosted sandbox requires one fixed private proxy IP")?
                .parse()
                .map_err(|_| "invalid trusted proxy IP")?;
            let private = match proxy {
                IpAddr::V4(ip) => ip.is_private(),
                IpAddr::V6(ip) => ip.is_unique_local(),
            };
            if !private {
                return Err("trusted proxy must be one private container IP");
            }
            Ok(Self {
                hosted: true,
                trusted_proxy: Some(proxy),
            })
        } else {
            if super::runtime::real_service(environment) {
                return Err("staging and production require explicit trusted HTTPS ingress");
            }
            let port = origin
                .strip_prefix("http://127.0.0.1:")
                .or_else(|| origin.strip_prefix("http://localhost:"))
                .and_then(|p| p.parse::<u16>().ok())
                .filter(|p| *p > 0);
            if port.is_none() || trusted_proxy.is_some() {
                return Err("local browser origin must be an explicit loopback HTTP port");
            }
            Ok(Self::default())
        }
    }

    /// Forwarding is ignored locally; hosted identity accepts only the fixed hop.
    pub fn client_identity(
        &self,
        peer: Option<IpAddr>,
        client_ip: Option<&str>,
        exactly_one_header: bool,
    ) -> Result<String, &'static str> {
        if !self.hosted {
            return Ok(peer.map_or_else(|| "local".to_owned(), |p| p.to_string()));
        }
        if peer.is_none() || peer != self.trusted_proxy || !exactly_one_header {
            return Err("untrusted application ingress");
        }
        let value = client_ip.ok_or("trusted proxy client IP required")?;
        if value != value.trim() {
            return Err("invalid trusted client IP");
        }
        let ip: IpAddr = value.parse().map_err(|_| "invalid trusted client IP")?;
        if ip.is_unspecified() || ip.is_multicast() {
            return Err("invalid trusted client IP");
        }
        Ok(ip.to_string())
    }
}

fn https_origin(origin: &str) -> bool {
    let Some(host) = origin.strip_prefix("https://") else {
        return false;
    };
    host.len() <= 253
        && host.contains('.')
        && host.parse::<IpAddr>().is_err()
        && !host.ends_with(".localhost")
        && !host.ends_with(".local")
        && host.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hosted() -> BrowserBoundary {
        match BrowserBoundary::configure(
            "sandbox",
            "https://app.getazums.com",
            Some("https://app.getazums.com"),
            Some("172.29.45.10"),
        ) {
            Ok(value) => value,
            Err(_) => panic!("valid hosted sandbox rejected"),
        }
    }
    #[test]
    fn https_requires_explicit_deployment_origin_and_private_hop() {
        assert!(hosted().hosted);
        for env in ["local", "mainnet"] {
            assert!(
                BrowserBoundary::configure(
                    env,
                    "https://app.getazums.com",
                    Some("https://app.getazums.com"),
                    Some("172.29.45.10")
                )
                .is_err()
            );
        }
        for env in ["production", "staging"] {
            assert!(BrowserBoundary::configure(env, "http://127.0.0.1:8080", None, None).is_err());
            assert!(
                BrowserBoundary::configure(
                    env,
                    "https://app.getazums.com",
                    Some("https://app.getazums.com"),
                    Some("172.29.45.10")
                )
                .is_ok()
            );
        }
        for origin in [
            "http://app.getazums.com",
            "https://app.getazums.com/",
            "https://app.getazums.com:443",
            "https://user@app.getazums.com",
            "https://app.getazums.com?x=1",
            "https://app.getazums.com#x",
            "https://APP.getazums.com",
            "https://127.0.0.1",
            "https://x.localhost",
            "https://-app.getazums.com",
        ] {
            assert!(
                BrowserBoundary::configure("sandbox", origin, Some(origin), Some("172.29.45.10"))
                    .is_err(),
                "{origin}"
            );
        }
        assert!(
            BrowserBoundary::configure("sandbox", "https://app.getazums.com", None, None).is_err()
        );
        assert!(
            BrowserBoundary::configure(
                "sandbox",
                "https://app.getazums.com",
                Some("https://other.getazums.com"),
                Some("172.29.45.10")
            )
            .is_err()
        );
        for proxy in [
            None,
            Some("127.0.0.1"),
            Some("0.0.0.0"),
            Some("1.1.1.1"),
            Some("172.29.45.0/24"),
        ] {
            assert!(
                BrowserBoundary::configure(
                    "sandbox",
                    "https://app.getazums.com",
                    Some("https://app.getazums.com"),
                    proxy
                )
                .is_err()
            );
        }
    }
    #[test]
    fn local_does_not_trust_visitor_forwarding() {
        for origin in ["http://127.0.0.1:18080", "http://localhost:18090"] {
            let Ok(boundary) = BrowserBoundary::configure("sandbox", origin, None, None) else {
                panic!("valid local origin rejected")
            };
            assert!(!boundary.hosted);
            assert_eq!(
                boundary
                    .client_identity(None, Some("spoofed"), false)
                    .ok()
                    .as_deref(),
                Some("local")
            );
        }
    }
    #[test]
    fn only_fixed_proxy_can_supply_one_valid_client_address() {
        let boundary = hosted();
        let trusted = "172.29.45.10".parse().ok();
        assert!(
            boundary
                .client_identity(None, Some("198.51.100.1"), true)
                .is_err()
        );
        assert!(
            boundary
                .client_identity("172.29.45.11".parse().ok(), Some("198.51.100.1"), true)
                .is_err()
        );
        assert!(
            boundary
                .client_identity(trusted, Some("198.51.100.1"), false)
                .is_err()
        );
        for ip in [
            None,
            Some("198.51.100.1,198.51.100.2"),
            Some(" 198.51.100.1"),
            Some("0.0.0.0"),
            Some("224.0.0.1"),
            Some("::"),
        ] {
            assert!(boundary.client_identity(trusted, ip, true).is_err());
        }
        let first = boundary.client_identity(trusted, Some("198.51.100.1"), true);
        let second = boundary.client_identity(trusted, Some("198.51.100.2"), true);
        assert!(first.is_ok() && second.is_ok() && first != second);
    }
}
