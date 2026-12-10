//! Explicit private operator diagnostics in the existing API executable.
//! Never exposes an HTTP signing endpoint or accepts production networks.
use crate::{Network, Result, alchemy::Alchemy};
use serde_json::json;
use std::path::Path;

pub async fn run(args: Vec<String>) -> Result<()> {
    match args.first().map(String::as_str) {
        Some("receipt-keygen") if args.len() == 2 => {
            let key = crate::native_receipts::Issuer::generate(Path::new(&args[1]))?;
            println!(
                "Company staging receipt issuer public key: {key}. No wallet authority granted."
            );
            Ok(())
        }
        Some("inspect-passkey-plan") if args.len() == 3 => {
            use std::io::Write;
            let raw = std::fs::read(&args[1]).map_err(|_| "retained public plan unavailable")?;
            if raw.len() > 32768 {
                return Err("bounded public plan required");
            }
            let plan: serde_json::Value =
                serde_json::from_slice(&raw).map_err(|_| "invalid public plan")?;
            let auth = &plan["parameters"]["rootUsers"][0]["authenticators"][0];
            let attestation: crate::passkey::Attestation =
                serde_json::from_value(auth["attestation"].clone())
                    .map_err(|_| "public registration missing")?;
            let challenge = crate::native::unhex(
                auth["challenge"]
                    .as_str()
                    .ok_or("registration challenge missing")?,
            )?;
            let key = attestation.public_credential(
                &data_encoding::BASE64URL_NOPAD.encode(&challenge),
                "https://staging.getazums.com",
            )?;
            let report = json!({"status":"PASS","scope":"RETAINED_PUBLIC_REGISTRATION_VALIDATION_ONLY","public_key_sha256":crate::digest(&key.public_key),"registration_sha256":crate::digest(attestation.registration_json()?.as_bytes()),"authenticator_counter":key.counter,"backup_eligible":key.backup_eligible,"customer_possession_proven":false,"provider_wallet_created":false,"provider_requests":0,"wallet_acceptance_complete":false});
            let mut options = std::fs::OpenOptions::new();
            options.create_new(true).write(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let mut file = options
                .open(&args[2])
                .map_err(|_| "new private report path required")?;
            file.write_all(
                &serde_json::to_vec_pretty(&report).map_err(|_| "report encoding failed")?,
            )
            .map_err(|_| "report write failed")?;
            println!(
                "Retained public registration passed; no device, provider or financial operation performed."
            );
            Ok(())
        }
        Some("anchain-score") if args.len() == 5 => {
            let provider = crate::anchain::Anchain::load("staging", Path::new(&args[1]))?;
            let protocol: crate::anchain::Protocol = serde_json::from_value(json!(args[2]))
                .map_err(|_| "explicit supported mainnet intelligence protocol required")?;
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|_| "system clock unavailable")?
                .as_secs();
            let value = provider.score(protocol, &args[3], now).await?;
            save_report(
                Path::new(&args[4]),
                &serde_json::to_value(value).map_err(|_| "intelligence encoding unavailable")?,
            )?;
            println!(
                "Provider intelligence saved privately. No financial clearance, signing, transfer or testnet substitution."
            );
            Ok(())
        }
        Some("wallet-balances") if args.len() == 5 => {
            let provider = Alchemy::load("staging", Path::new(&args[1]))?;
            let sol = provider
                .wallet_balances(Network::SolanaDevnet, &args[2])
                .await?;
            let base = provider
                .wallet_balances(Network::BaseSepolia, &args[3])
                .await?;
            save_report(
                Path::new(&args[4]),
                &json!({"scope":"GENUINE_TESTNET_BALANCE_OBSERVATIONS_ONLY","observations":[sol,base],"funding_attempted":false,"broadcast_attempted":false,"production_approved":false}),
            )?;
            println!(
                "Genuine unfunded testnet wallet observations saved; no ledger credits or transfers."
            );
            Ok(())
        }
        Some("fx-reference") if args.len() == 2 => {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|_| "system clock unavailable")?
                .as_secs();
            let (rates, _) = crate::fx::fetch_reference_rates(now).await?;
            let rate = rates.rate("NGN")?;
            // Retain one concrete conversion, never redistribute the full rate feed.
            save_report(
                Path::new(&args[1]),
                &json!({"source":"https://www.exchangerate-api.com","source_epoch":rates.time_last_update_unix,"observed_epoch":now,"catalog_currency":"USD","catalog_amount_minor":"9900","reference_currency":"NGN","reference_amount_minor":rate.paystack_amount(9900,"NGN")?.to_string(),"rate_numerator":rate.numerator.to_string(),"rate_denominator":rate.denominator.to_string(),"reference_only":true,"payment_authorized":false}),
            )?;
            println!(
                "Genuine USD/NGN reference quote saved; no payment authorization or currency execution."
            );
            Ok(())
        }
        Some("alchemy-probe") if args.len() == 3 => {
            let provider = Alchemy::load("staging", Path::new(&args[1]))?;
            let mut report = provider.probe().await?;
            let mut subscriptions = Vec::new();
            for network in [Network::SolanaDevnet, Network::BaseSepolia] {
                subscriptions.push(match provider.subscription_probe(network).await {
                    Ok(value) => value,
                    Err(reason) => json!({"network":network,"subscribed":false,"reason":reason}),
                });
            }
            report["subscriptions"] = json!(subscriptions);
            let mut observations = Vec::new();
            for network in [Network::SolanaDevnet, Network::BaseSepolia] {
                observations.push(match provider.observe_test_tokens(network).await {
                    Ok(value) => value,
                    Err(reason) => {
                        json!({"network":network,"observation_completed":false,"reason":reason})
                    }
                });
            }
            report["token_observations"] = json!(observations);
            save_report(Path::new(&args[2]), &report)?;
            println!("Genuine Alchemy testnet probe completed; sanitized report saved.");
            Ok(())
        }
        Some("turnkey-keygen") if args.len() == 3 => {
            crate::turnkey::generate_key(Path::new(&args[1]), &args[2])?;
            println!(
                "Turnkey API credential generated privately; only its public key may be registered."
            );
            Ok(())
        }
        Some("turnkey-probe") if args.len() == 3 => {
            let provider = crate::turnkey::Turnkey::load("staging", Path::new(&args[1]))?;
            let report = provider.validate_platform_identity().await?;
            save_report(Path::new(&args[2]), &report)?;
            println!(
                "Genuine Turnkey identity and non-root service-user checks completed; sanitized report saved."
            );
            Ok(())
        }
        Some("turnkey-provision") if args.len() == 4 => {
            use std::{fs::OpenOptions, io::Write};
            let platform = crate::turnkey::Turnkey::load("staging", Path::new(&args[1]))?;
            let public = crate::turnkey::local_customer_public(Path::new(&args[2]))?;
            let evidence = Path::new(&args[3]);
            let dispatch = evidence.with_extension("dispatch.json");
            let mut file=OpenOptions::new().write(true).create_new(true).open(dispatch).map_err(|_|"prior customer provisioning dispatch exists; reconcile instead of repeating")?;
            file.write_all(json!({"operation":"create_customer_test_suborganization","customer_public_key_sha256":crate::digest(public.as_bytes()),"state":"dispatch_persisted"}).to_string().as_bytes()).map_err(|_|"customer provisioning dispatch could not be persisted")?;
            file.sync_all()
                .map_err(|_| "provisioning dispatch durability unavailable")?;
            let response = platform
                .create_customer("Azums founder customer testnet proof", &public)
                .await?;
            save_report(evidence, &response)?;
            if response
                .pointer("/activity/status")
                .and_then(serde_json::Value::as_str)
                != Some("ACTIVITY_STATUS_COMPLETED")
            {
                return Err(
                    "customer provisioning not completed; reconcile the retained original activity",
                );
            }
            println!(
                "Turnkey customer-isolated test provisioning activity completed; retained provider evidence requires root and signing-denial verification before funding."
            );
            Ok(())
        }
        Some("turnkey-control") if args.len() == 6 => {
            crate::turnkey_control::run(
                Path::new(&args[1]),
                Path::new(&args[2]),
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
            )
            .await
        }
        Some("turnkey-finish") if args.len() == 6 => {
            crate::turnkey_control::finish(
                Path::new(&args[1]),
                Path::new(&args[2]),
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
            )
            .await
        }
        _ => Err(
            "provider-test commands: alchemy-probe, turnkey-keygen, turnkey-probe, turnkey-provision, turnkey-control, turnkey-finish; provide the command's documented private file paths",
        ),
    }
}

pub fn save_report(path: &Path, value: &serde_json::Value) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|_| "report encoding failed")?;
    std::fs::write(path, bytes).map_err(|_| "report could not be saved")
}
