//! Product boundaries and customer responsibilities, independent of provider
//! connectivity or execution authorization. No service purchase is implied.
use super::*;

pub(super) struct Service {
    pub id: &'static str,
    pub title: &'static str,
    pub permission: &'static str,
    pub purpose: &'static str,
    pub reliability: &'static str,
    pub customer_responsibility: &'static str,
}
pub(super) const SERVICES: &[Service] = &[
    Service {
        id: "wallets",
        title: "Wallets",
        permission: "wallets:read",
        purpose: "Provision or connect wallets with an explicit customer signing arrangement.",
        reliability: "Confirm ownership and original provisioning results before reporting a usable wallet.",
        customer_responsibility: "Choose the wallet model and retain the required signing control.",
    },
    Service {
        id: "collections",
        title: "Collections",
        permission: "collections:read",
        purpose: "Attribute supported stablecoin deposits to the correct customer and obligation.",
        reliability: "Verify the actual token, destination, amount and finality; deduplicate and backfill observations.",
        customer_responsibility: "Maintain the authoritative end-customer ledger and credit only accepted evidence.",
    },
    Service {
        id: "checkout",
        title: "Checkout",
        permission: "orders:read",
        purpose: "Create payment orders and hosted checkout links for supported stablecoins.",
        reliability: "Keep partial, late, overpaid, wrong-token and expired payments distinct.",
        customer_responsibility: "Define the obligation and fulfill according to its verified payment status.",
    },
    Service {
        id: "payouts",
        title: "Payouts and batch transfers",
        permission: "payouts:read",
        purpose: "Coordinate individually authorized outgoing stablecoin payments.",
        reliability: "Preserve each original intent and per-recipient outcome; uncertain submission is not retry permission.",
        customer_responsibility: "Authorize the exact recipients, amounts, limits and signing policies.",
    },
    Service {
        id: "gas",
        title: "Gas sponsorship",
        permission: "payouts:read",
        purpose: "Coordinate eligible transaction fees under approved sponsorship policies.",
        reliability: "Enforce native-unit budgets under concurrency without acquiring customer asset authority.",
        customer_responsibility: "Approve the sponsorship terms, expenditure limits and eligible transaction paths.",
    },
    Service {
        id: "treasury",
        title: "Treasury",
        permission: "payouts:read",
        purpose: "Consolidate eligible funds into verified business-controlled treasury wallets.",
        reliability: "Bind approved destinations and original sweeps; a failed sweep does not erase a deposit.",
        customer_responsibility: "Control treasury destinations and explicitly authorize each supported policy.",
    },
    Service {
        id: "cross-chain",
        title: "Cross-chain",
        permission: "payouts:read",
        purpose: "Coordinate separately certified native USDC routes through CCTP.",
        reliability: "Track source burn, attestation and destination mint separately; never reburn on timeout.",
        customer_responsibility: "Authorize the native USDC route, fees and destination; USDT bridging is not included.",
    },
    Service {
        id: "compliance",
        title: "Risk and compliance",
        permission: "payouts:read",
        purpose: "Apply supported intelligence, policies and review decisions around financial activity.",
        reliability: "An unavailable provider or unsupported network cannot become a clearance.",
        customer_responsibility: "Retain applicable business-specific compliance obligations and authorized review decisions.",
    },
    Service {
        id: "outcomes",
        title: "Verified Outcomes",
        permission: "outcomes:read",
        purpose: "Relate settlement evidence to the actual financial obligation.",
        reliability: "A finalized transfer is not proof of full payment, ledger credit or business fulfillment.",
        customer_responsibility: "Declare the obligation accurately and distinguish business assertions from independent facts.",
    },
    Service {
        id: "recovery",
        title: "Recovery",
        permission: "outcomes:read",
        purpose: "Investigate delayed, unsuccessful or uncertain original workflows.",
        reliability: "Retain uncertainty and original identities until supported evidence resolves them.",
        customer_responsibility: "Approve permitted recovery actions; recovery does not grant replacement signing authority.",
    },
    Service {
        id: "developers",
        title: "Developer platform",
        permission: "organization:read",
        purpose: "Integrate scoped APIs, documented contracts, webhooks and operational records.",
        reliability: "Version contracts, verify webhook signatures and separate test and production credentials.",
        customer_responsibility: "Keep API secrets server-side and deduplicate webhook effects in the business application.",
    },
    Service {
        id: "billing",
        title: "Infrastructure billing",
        permission: "billing:read",
        purpose: "Subscribe to Azums services and reconcile separately disclosed infrastructure charges.",
        reliability: "Meter unique canonical operations and verify authorized provider payments before granting paid access.",
        customer_responsibility: "Authorize fees and collection terms; customer stablecoin principal is separate from SaaS billing.",
    },
];

pub(super) fn catalog(config: &Config, p: &operations::Principal, org: Uuid) -> Value {
    let status = integrations::snapshot(config);
    let services:Vec<Value>=SERVICES.iter().map(|s|{
        let m=status["modules"].as_array().and_then(|ms|ms.iter().find(|m|m["id"]==s.id));
        json!({"id":s.id,"title":s.title,"href":format!("/app/{}",s.id),"purpose":s.purpose,
            "reliability":s.reliability,"customer_responsibility":s.customer_responsibility,
            "read_permission":s.permission,"read_access":operations::require(p,s.permission,false).is_ok(),
            "connection_status":m.map(|m|m["status"].clone()).unwrap_or(json!("unavailable")),
            "detail":m.map(|m|m["detail"].clone()).unwrap_or(json!("Integration has not completed acceptance.")),
            "production_certified":false})
    }).collect();
    json!({"organization_id":org,"environment":config.environment,"version":"platform-services-v1","organization_ledger_owned_by":"integrating_business",
        "custody":"customer_or_business_controlled","services":services,"modular_products":true,
        "availability_grants_execution_authority":false,"real_money_enabled":false})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_service_has_its_own_permission_route_and_responsibility() {
        let ids: std::collections::BTreeSet<_> = SERVICES.iter().map(|s| s.id).collect();
        assert_eq!(ids.len(), 12);
        for service in SERVICES {
            assert!(KEY_SCOPES.contains(&service.permission));
            assert!(
                !service.purpose.is_empty()
                    && !service.reliability.is_empty()
                    && !service.customer_responsibility.is_empty()
            );
        }
        assert!(ids.contains("collections") && ids.contains("checkout"));
        assert!(ids.contains("outcomes") && ids.contains("recovery") && ids.contains("compliance"));
    }
}
