//! Asset scope and diagnostic-only contracts. No transaction construction or signing.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Network {
    Solana,
    Base,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "UPPERCASE")]
pub enum Asset {
    Usdc,
    Usdt,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Scenario {
    Success,
    ProviderTimeout,
    WorkerError,
    CrashOnce,
}

impl Scenario {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::ProviderTimeout => "provider_timeout",
            Self::WorkerError => "worker_error",
            Self::CrashOnce => "crash_once",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct DiagnosticRequest {
    pub network: Network,
    pub asset: Asset,
    pub scenario: Scenario,
}

impl DiagnosticRequest {
    pub fn validate(&self, faults_enabled: bool) -> Result<(), &'static str> {
        if self.network == Network::Base && self.asset == Asset::Usdt {
            return Err("USDT on Base is outside the MVP asset scope");
        }
        if self.scenario != Scenario::Success && !faults_enabled {
            return Err("fault simulation is disabled");
        }
        Ok(())
    }

    pub const fn network_name(&self) -> &'static str {
        match self.network {
            Network::Solana => "solana",
            Network::Base => "base",
        }
    }

    pub const fn asset_name(&self) -> &'static str {
        match self.asset {
            Asset::Usdc => "USDC",
            Asset::Usdt => "USDT",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_matrix_rejects_base_usdt() {
        for (network, asset, allowed) in [
            (Network::Solana, Asset::Usdc, true),
            (Network::Solana, Asset::Usdt, true),
            (Network::Base, Asset::Usdc, true),
            (Network::Base, Asset::Usdt, false),
        ] {
            assert_eq!(
                DiagnosticRequest {
                    network,
                    asset,
                    scenario: Scenario::Success
                }
                .validate(false)
                .is_ok(),
                allowed
            );
        }
    }

    #[test]
    fn fault_scenarios_require_explicit_enablement() {
        for scenario in [
            Scenario::ProviderTimeout,
            Scenario::WorkerError,
            Scenario::CrashOnce,
        ] {
            let request = DiagnosticRequest {
                network: Network::Solana,
                asset: Asset::Usdt,
                scenario,
            };
            assert!(request.validate(false).is_err());
            assert!(request.validate(true).is_ok());
        }
    }
}
