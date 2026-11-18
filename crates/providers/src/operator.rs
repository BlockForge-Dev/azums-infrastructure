//! Explicit private operator diagnostics in the existing API executable.
//! Never exposes an HTTP signing endpoint or accepts production networks.
use crate::{Network, Result, alchemy::Alchemy};
use serde_json::json;
use std::path::Path;

pub async fn run(args: Vec<String>) -> Result<()> {
    match args.first().map(String::as_str) {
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
