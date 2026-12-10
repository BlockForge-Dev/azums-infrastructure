//! Deployment identity and the boundary between real services and local fixtures.
pub const MAX_IN_FLIGHT_REQUESTS: usize = 32;
/// Shared nonqueued ingress bound. It grants no financial authority.
pub fn admit_request() -> Result<tokio::sync::SemaphorePermit<'static>, tokio::sync::TryAcquireError>
{
    static REQUESTS: tokio::sync::Semaphore =
        tokio::sync::Semaphore::const_new(MAX_IN_FLIGHT_REQUESTS);
    REQUESTS.try_acquire()
}
#[cfg(test)]
mod admission_tests {
    #[test]
    fn ingress_rejects_the_33rd_request_and_releases_after_cancellation() {
        let mut held = Vec::new();
        for _ in 0..super::MAX_IN_FLIGHT_REQUESTS {
            held.push(super::admit_request().unwrap_or_else(|e| panic!("{e}")));
        }
        assert!(super::admit_request().is_err());
        drop(held.pop());
        assert!(super::admit_request().is_ok());
        drop(held);
        let permits: Vec<_> = (0..super::MAX_IN_FLIGHT_REQUESTS)
            .map(|_| super::admit_request().unwrap_or_else(|e| panic!("{e}")))
            .collect();
        assert_eq!(permits.len(), 32);
    }
}
pub fn real_service(environment: &str) -> bool {
    matches!(environment, "staging" | "production")
}

pub fn validate_fixture_configuration(
    environment: &str,
    faults_enabled: bool,
    lab_enabled: bool,
    signer_fixture_enabled: bool,
) -> Result<(), &'static str> {
    if real_service(environment) && (faults_enabled || lab_enabled || signer_fixture_enabled) {
        return Err("staging and production cannot enable fixture workers, faults or signing");
    }
    Ok(())
}

pub fn api_key_prefix(environment: &str) -> &'static str {
    match environment {
        "production" => "azums_live_",
        "staging" => "azums_staging_",
        _ => "azums_test_",
    }
}

pub fn credential_environment(environment: &str) -> &str {
    if real_service(environment) {
        environment
    } else {
        "sandbox"
    }
}

/// Only provider-independent identity operations can enter legacy routing in
/// a real service. Product adapters require explicit real implementations.
pub fn identity_path(path: &str) -> bool {
    if matches!(path, "/v1/organizations" | "/v1/invitations/accept") {
        return true;
    }
    if let Some(action) = path.strip_prefix("/v1/auth/") {
        return matches!(
            action,
            "register"
                | "login"
                | "me"
                | "logout"
                | "verify-email"
                | "resend-verification"
                | "mfa/enroll"
                | "mfa/confirm"
                | "mfa/verify"
        );
    }
    let parts: Vec<_> = path.split('/').collect();
    if parts.len() < 4
        || parts[1] != "v1"
        || parts[2] != "organizations"
        || uuid::Uuid::parse_str(parts[3]).is_err()
    {
        return false;
    }
    match &parts[4..] {
        [] | ["members"] | ["invitations"] | ["keys"] | ["audit"] => true,
        ["members", id] | ["keys", id] | ["keys", id, "rotate"] => {
            uuid::Uuid::parse_str(id).is_ok()
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn real_deployments_reject_every_fixture_activation() {
        for env in ["production", "staging"] {
            assert!(validate_fixture_configuration(env, false, false, false).is_ok());
            for flags in [
                (true, false, false),
                (false, true, false),
                (false, false, true),
            ] {
                assert!(validate_fixture_configuration(env, flags.0, flags.1, flags.2).is_err());
            }
        }
        assert!(validate_fixture_configuration("local", true, true, true).is_ok());
    }
    #[test]
    fn credentials_are_separate_for_each_customer_deployment() {
        assert_ne!(api_key_prefix("staging"), api_key_prefix("production"));
        assert_eq!(credential_environment("local"), "sandbox");
        assert_eq!(credential_environment("production"), "production");
    }
    #[test]
    fn fixture_financial_and_privileged_actions_never_enter_real_routing() {
        let root = "/v1/organizations/00000000-0000-0000-0000-000000000001";
        for action in [
            "wallets",
            "deposit-destinations",
            "payouts",
            "checkout",
            "billing",
            "risk",
            "onboarding",
            "production/activate",
            "signers/bindings",
            "treasury/rules",
            "sandbox/jobs",
        ] {
            assert!(!identity_path(&format!("{root}/{action}")), "{action}");
        }
        assert!(identity_path(&format!("{root}/keys")));
        assert!(identity_path("/v1/auth/mfa/verify"));
        assert!(!identity_path("/v1/auth/local-mailbox"));
        assert!(!identity_path("/v1/billing/provider-callback"));
    }
}
