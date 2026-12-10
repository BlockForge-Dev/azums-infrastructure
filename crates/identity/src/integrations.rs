//! One capability view for the customer workspace and read-only staff console.
//! Connectivity is independent of product readiness. No financial dispatch here.
use super::*;
use azums_providers::{Network, alchemy::Alchemy, anchain::Anchain, turnkey::Turnkey};
use std::{path::Path, time::Duration};

fn alchemy(config: &Config) -> Option<Alchemy> {
    let path = std::env::var("AZUMS_ALCHEMY_SETTINGS_FILE").ok()?;
    Alchemy::load(&config.environment, Path::new(&path)).ok()
}
fn turnkey(config: &Config) -> Option<Turnkey> {
    let path = std::env::var("AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE").ok()?;
    Turnkey::load(&config.environment, Path::new(&path)).ok()
}
fn paystack(config: &Config) -> Option<super::paystack_client::Paystack> {
    super::paystack_client::Paystack::load(config)
        .ok()
        .flatten()
}
fn anchain(config: &Config) -> bool {
    std::env::var("AZUMS_ANCHAIN_SETTINGS_FILE")
        .ok()
        .is_some_and(|p| Anchain::load(&config.environment, Path::new(&p)).is_ok())
}
fn provider(id: &str, configured: bool, detail: &str, networks: &[&str]) -> Value {
    json!({"id":id,"configured":configured,"mode":"test","connection":"not_checked","checked_at_epoch":null,"detail":detail,"networks":networks,"production_approved":false})
}
fn anchain_status(config: &Config) -> Value {
    let mut p = provider(
        "anchain",
        anchain(config),
        "Read-only Ethereum and Solana mainnet intelligence. No automatic credit-consuming probe, testnet clearance, Base coverage or sanctions decision is implied.",
        &["solana_mainnet", "ethereum_mainnet"],
    );
    p["mode"] = json!("read_only_intelligence");
    p
}
fn module(id: &str, title: &str, status: &str, detail: &str, href: &str) -> Value {
    json!({"id":id,"title":title,"status":status,"detail":detail,"href":href})
}
pub(super) fn snapshot(config: &Config) -> Value {
    let rpc = alchemy(config).is_some();
    let custody = turnkey(config).is_some();
    let payment_provider = paystack(config);
    let payments = payment_provider.is_some();
    let restricted_checkout = super::paystack_client::acceptance_restricted();
    let acceptance_open = super::paystack_client::acceptance_open();
    let checkout = payment_provider
        .as_ref()
        .is_some_and(|p| !p.transport_only && p.mode == "test")
        && !restricted_checkout;
    let wallets = native_wallets::enabled(config) && rpc && custody;
    // A configured provider cannot imply a currently authorized customer workflow.
    // In particular, neither local approval-file presence nor a paid provider
    // account proves an unused, active Turnkey creation window.
    json!({
        "environment":config.environment,"generated_at_epoch":now(),
        "real_money_enabled":false,
        "providers":[
            provider("alchemy",rpc,"RPC observations use Solana Devnet and Base Sepolia. Connectivity does not authorize transfers.",&["solana_devnet","base_sepolia"]),
            provider("turnkey",custody,"Customer passkey and a fresh bounded provider approval are required to create a wallet. Azums holds no customer signing key.",&["solana_devnet","base_sepolia"]),
            provider("paystack",payments,if restricted_checkout && !acceptance_open {"Test purchases are closed. Existing verified receipts, paid terms and reconciliation remain available."} else if restricted_checkout {"Test checkout is restricted to a time-limited acceptance workspace. Other customer purchases and all live collections remain closed."} else if checkout {"Test checkout and fixed renewal operations use Paystack test mode. No live payments are enabled."} else {"Provider credentials are configured for read-only test access; checkout configuration is incomplete."},&[]),
            anchain_status(config)
        ],
        "modules":[
            module("account","Account and team","available","Azums login, email verification, MFA, invitations and member access are connected. New staging workspaces include the proposed two-seat Developer allowance.","/app/team"),
            module("wallets","Wallets and balances",if wallets {"limited"} else {"unavailable"},"Existing customer-bound testnet wallets and observations can be read when providers are configured. New enrollment requires an active one-creation approval and customer passkey. USDT is not connected.","/app/wallets"),
            module("billing","Plans and billing",if checkout {"available"} else {"limited"},if restricted_checkout && !acceptance_open {"Test purchases are closed pending renewal acceptance. Existing billing records, paid terms and monitoring remain available."} else if restricted_checkout {"Test checkout is restricted to a time-limited acceptance workspace. Existing billing records and monitoring remain available."} else if checkout {"Paystack test checkout, verified receipts, fixed renewal consent, subscription status, invoices and cancellation are connected. Quotes disclose the actual NGN test charge; production tariff approval is separate."} else {"Proposed tariffs and existing records are available. Test checkout configuration is incomplete."},"/app/billing"),
            module("developers","API keys and webhooks","limited","Create, rotate and revoke staging API keys with tenant scopes. Developer test access does not require a paid receipt. Signed financial event delivery, retries, attempt history and dead letters are implemented. External delivery requires a configured approved HTTPS receiver; no external receiver is configured by this local work.","/app/developers"),
            module("collections","Collections",if wallets {"limited"} else {"unavailable"},"Verified existing USDC receiving accounts, finalized transfer attribution and durable scanning are implemented for Solana Devnet and Base Sepolia. First customer wallet and genuine deposit acceptance remain required. Signed delivery infrastructure is implemented; external receiver acceptance remains deferred.","/app/collections"),
            module("checkout","Merchant checkout",if wallets {"limited"} else {"unavailable"},"Native checkout uses a dedicated backend-verified address, exact USDC amounts, QR code, backend expiry and finalized payment status. Solana Pay prepares an unsigned payer-wallet request from genuine account discovery. Partial, late and overpayments remain distinct. Genuine customer payment acceptance is outstanding.","/app/checkout"),
            module("payouts","Payouts and batch transfers",if wallets {"limited"} else {"unavailable"},"Exact native USDC admission, customer-passkey signing, original dispatch fencing and independent batch items are implemented. Network submission remains separately gated pending genuine customer signing and transfer acceptance.","/app/payouts"),
            module("gas","Gas sponsorship",if wallets {"limited"} else {"unavailable"},"Solana fee-payer and Base paymaster workflows retain original customer approval, finite company budgets, uncertain submissions and verified operation costs. Operator configuration and genuine funded acceptance remain required.","/app/gas"),
            module("treasury","Treasury",if wallets {"limited"} else {"unavailable"},"Customer-controlled destinations, same-network USDC sweeps and bounded automatic unsigned proposals use original payout authorization and reconciliation controls. Every transfer still requires customer approval. Genuine sweep acceptance and network submission activation are outstanding.","/app/treasury"),
            module("cross-chain","Cross-chain",if wallets {"limited"} else {"unavailable"},"The Solana Devnet to Base Sepolia CCTP workflow includes source authorization, original burn reconciliation, durable attestation polling and customer-authorized destination minting. Funded route acceptance and certification remain outstanding.","/app/cross-chain"),
            module("compliance","Risk and compliance","limited","Customer manual review holds and immutable release history are available. Holds prevent new transfer admission, signing and dispatch while monitoring remains available. Supported-network external financial screening and sanctions clearance remain unaccepted.","/app/compliance"),
            module("outcomes","Verified Outcomes",if wallets {"limited"} else {"unavailable"},"Native facts, attributed business assertions and Ed25519 as-of receipt issuance are implemented. Issuance requires a configured company evidence key. Company signatures never establish independent chain finality, customer ledger credit or merchant fulfillment.","/app/outcomes"),
            module("recovery","Recovery",if wallets {"limited"} else {"unavailable"},"Native unresolved transfer records and original transaction reconciliation are implemented. Unknown results retain reservations; signing and network submission are never automatically repeated. Wallet creation guards remain closed.","/app/recovery")
        ]
    })
}

// Single-flight, bounded, read-only probes. No customer endpoint calls providers.
// Only redacted statuses are retained; failed checks never become a success.
type ProbeCache = tokio::sync::Mutex<Option<(std::time::Instant, u64, [bool; 3])>>;
static PROBES: OnceLock<ProbeCache> = OnceLock::new();
async fn bounded(future: impl std::future::Future<Output = bool>) -> bool {
    tokio::time::timeout(Duration::from_secs(8), future)
        .await
        .unwrap_or(false)
}
pub(super) async fn staff_snapshot(config: &Config) -> Value {
    let mut value = snapshot(config);
    if config.environment != "staging" {
        return value;
    }
    let mut cache = PROBES
        .get_or_init(|| tokio::sync::Mutex::new(None))
        .lock()
        .await;
    if cache
        .as_ref()
        .is_none_or(|(time, _, _)| time.elapsed() >= Duration::from_secs(60))
    {
        let (rpc, custody, payments) = tokio::join!(
            bounded(async {
                let Some(p) = alchemy(config) else {
                    return false;
                };
                let (solana, base) = tokio::join!(
                    p.verify_network(Network::SolanaDevnet),
                    p.verify_network(Network::BaseSepolia)
                );
                solana.is_ok() && base.is_ok()
            }),
            bounded(async {
                let Some(p) = turnkey(config) else {
                    return false;
                };
                p.validate_platform_identity().await.is_ok()
            }),
            bounded(async {
                let Some(p) = paystack(config) else {
                    return false;
                };
                p.operator_get("/plan?perPage=50").await.is_ok()
            })
        );
        *cache = Some((std::time::Instant::now(), now(), [rpc, custody, payments]));
    }
    if let Some((_, checked, statuses)) = &*cache {
        for (index, connected) in statuses.iter().enumerate() {
            let provider = &mut value["providers"][index];
            if provider["configured"] == true {
                provider["connection"] = json!(if *connected {
                    "connected"
                } else {
                    "unavailable"
                });
                provider["checked_at_epoch"] = json!(checked);
            }
        }
    }
    value
}

pub(super) fn path(path: &str) -> bool {
    let parts: Vec<_> = path.trim_matches('/').split('/').collect();
    matches!(parts.as_slice(), ["v1", "organizations", org, "integrations"] if uid(org).is_ok())
}
pub(super) async fn customer(
    state: &IdentityState,
    method: &Method,
    path: &str,
    headers: &HeaderMap,
) -> Result<Reply> {
    if method != Method::GET {
        return Err(missing());
    }
    let org = uid(path
        .trim_matches('/')
        .split('/')
        .nth(2)
        .ok_or_else(missing)?)?;
    let mut conn = state.pool.acquire().await?;
    let principal = operations::authenticate_org(&mut conn, headers, org, &state.config).await?;
    operations::require(&principal, "organization:read", false)?;
    rate(&mut conn, &format!("integrations:{org}"), 60).await?;
    Ok(ok(snapshot(&state.config)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn routes_are_exact_and_do_not_offer_mutations() {
        let org = Uuid::new_v4();
        assert!(path(&format!("/v1/organizations/{org}/integrations")));
        assert!(!path("/v1/organizations/invalid/integrations"));
        assert!(!path(&format!(
            "/v1/organizations/{org}/integrations/enable"
        )));
    }
}
