//! Outbound customer HTTPS, with no proxy or second DNS resolution.
use crate::{Result, test_environment};
use std::{net::IpAddr, time::Duration};
pub fn destination(raw: &str, allowed: &[String]) -> Result<reqwest::Url> {
    let url = reqwest::Url::parse(raw).map_err(|_| "invalid webhook destination")?;
    let host = url.host_str().ok_or("missing webhook host")?;
    if raw.len() > 512
        || url.scheme() != "https"
        || url.port().is_some_and(|p| p != 443)
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || host.parse::<IpAddr>().is_ok()
        || !allowed.iter().any(|v| v == host)
    {
        return Err("destination is not approved");
    }
    Ok(url)
}
pub fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let [a, b, c, _] = v.octets();
            !v.is_private()
                && !v.is_loopback()
                && !v.is_link_local()
                && !v.is_multicast()
                && a != 0
                && a < 224
                && !(a == 100 && (64..=127).contains(&b))
                && !(a == 192 && (b == 0 || b == 168 || b == 88))
                && !(a == 198 && (b == 18 || b == 19 || b == 51))
                && !(a == 203 && b == 0 && c == 113)
        }
        IpAddr::V6(v) => {
            let s = v.segments();
            (0x2000..0x4000).contains(&s[0])
                && !(s[0] == 0x2001 && s[1] < 0x200)
                && !(s[0] == 0x2001 && s[1] == 0xdb8)
                && s[0] != 0x2002
                && s[0] != 0x3fff
        }
    }
}
pub async fn send(
    environment: &str,
    raw: &str,
    allowed: &[String],
    body: &str,
    id: &str,
    timestamp: u64,
    signature: &str,
) -> Result<u16> {
    test_environment(environment)?;
    let url = destination(raw, allowed)?;
    let host = url.host_str().ok_or("missing host")?;
    let addresses =
        tokio::time::timeout(Duration::from_secs(3), tokio::net::lookup_host((host, 443)))
            .await
            .map_err(|_| "DNS timeout")?
            .map_err(|_| "DNS unavailable")?
            .take(17)
            .collect::<Vec<_>>();
    if addresses.is_empty() || addresses.len() > 16 || addresses.iter().any(|v| !public(v.ip())) {
        return Err("DNS contains a non-public address");
    }
    let http = reqwest::Client::builder()
        .https_only(true)
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .resolve_to_addrs(host, &addresses)
        .connect_timeout(Duration::from_secs(3))
        .timeout(Duration::from_secs(8))
        .pool_max_idle_per_host(0)
        .user_agent("Azums-Webhooks/1.0")
        .build()
        .map_err(|_| "TLS unavailable")?;
    exchange(http, url, body, id, timestamp, signature).await
}
async fn exchange(
    http: reqwest::Client,
    url: reqwest::Url,
    body: &str,
    id: &str,
    timestamp: u64,
    signature: &str,
) -> Result<u16> {
    let mut stamp =
        reqwest::header::HeaderValue::from_str(signature).map_err(|_| "invalid stamp")?;
    stamp.set_sensitive(true);
    let response = http
        .post(url)
        .header("content-type", "application/json")
        .header("webhook-id", id)
        .header("webhook-timestamp", timestamp.to_string())
        .header("webhook-signature", stamp)
        .body(body.to_owned())
        .send()
        .await
        .map_err(|_| "delivery uncertain")?;
    // Never retain or log an untrusted response body.
    Ok(response.status().as_u16())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    #[ignore = "requires the isolated HTTPS receiver"]
    async fn isolated_https() {
        let url =
            std::env::var("AZUMS_WEBHOOK_TEST_URL").unwrap_or_else(|_| panic!("receiver missing"));
        let cert =
            std::env::var("AZUMS_WEBHOOK_TEST_CERT").unwrap_or_else(|_| panic!("CA missing"));
        let signature =
            std::env::var("AZUMS_WEBHOOK_TEST_STAMP").unwrap_or_else(|_| panic!("stamp missing"));
        let parsed = reqwest::Url::parse(&url).unwrap_or_else(|_| panic!("URL"));
        assert_eq!(parsed.host_str(), Some("localhost"));
        let ca =
            reqwest::Certificate::from_pem(&std::fs::read(cert).unwrap_or_else(|_| panic!("CA")))
                .unwrap_or_else(|_| panic!("CA"));
        let http = reqwest::Client::builder()
            .https_only(true)
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .add_root_certificate(ca)
            .resolve(
                "localhost",
                std::net::SocketAddr::from(([127, 0, 0, 1], parsed.port().unwrap_or(443))),
            )
            .timeout(Duration::from_secs(1))
            .build()
            .unwrap_or_else(|_| panic!("client"));
        let event = "11111111-1111-4111-8111-111111111111";
        let body = "{\"amount_raw\":\"9007199254740993\",\"decimals\":6}\n";
        let target = |path: &str| {
            reqwest::Url::parse(&format!("{url}/{path}")).unwrap_or_else(|_| panic!("target"))
        };
        assert!(
            exchange(
                http.clone(),
                target("ack-loss"),
                body,
                event,
                100,
                &signature
            )
            .await
            .is_err()
        );
        assert_eq!(
            exchange(
                http.clone(),
                target("ack-loss"),
                body,
                event,
                100,
                &signature
            )
            .await
            .ok(),
            Some(200)
        );
        assert_eq!(
            exchange(
                http.clone(),
                target("redirect"),
                body,
                event,
                100,
                &signature
            )
            .await
            .ok(),
            Some(302)
        );
        assert_eq!(
            exchange(
                http.clone(),
                target("invalid"),
                body,
                event,
                100,
                "v1,invalid"
            )
            .await
            .ok(),
            Some(401)
        );
    }
    #[test]
    fn denies_ssrf_and_unapproved_targets() {
        let hosts = vec!["merchant.example".into()];
        assert!(destination("https://merchant.example/events", &hosts).is_ok());
        for url in [
            "http://merchant.example/events",
            "https://merchant.example:444/events",
            "https://user@merchant.example/events",
            "https://merchant.example/events?secret=x",
            "https://merchant.example/events#x",
            "https://127.0.0.1/events",
            "https://other.example/events",
        ] {
            assert!(destination(url, &hosts).is_err());
        }
        for ip in [
            "0.0.0.0",
            "127.0.0.1",
            "10.0.0.1",
            "169.254.169.254",
            "100.64.1.1",
            "192.0.2.1",
            "198.18.1.1",
            "203.0.113.1",
            "::1",
            "::ffff:8.8.8.8",
            "fc00::1",
            "2001:db8::1",
            "2002::1",
        ] {
            assert!(!public(ip.parse().unwrap_or_else(|_| panic!("test IP"))));
        }
        for ip in ["8.8.8.8", "1.1.1.1", "2606:4700::1"] {
            assert!(public(ip.parse().unwrap_or_else(|_| panic!("test IP"))));
        }
    }
}
