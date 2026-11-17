export declare const operations: {
    readonly get_v1_organizations_org_members: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/members";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_audit: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/audit";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_sandbox_jobs: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/sandbox/jobs";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_sandbox_jobs_job: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/sandbox/jobs/{job}";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_onboarding: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/onboarding";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_onboarding_kyb: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/onboarding/kyb";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_onboarding_kyb_submission: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/onboarding/kyb/{submission}";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get__v1_organizations_org_registry: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/registry";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get__v1_organizations_org_registry_source_checks: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/registry/source-checks";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get__v1_organizations_org_registry_source_checks_check: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/registry/source-checks/{check}";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get__v1_organizations_org_signers_catalog: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/signers/catalog";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get__v1_organizations_org_signers_bindings: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/signers/bindings";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get__v1_organizations_org_signers_bindings_binding: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/signers/bindings/{binding}";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get__v1_organizations_org_signers_operations: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/signers/operations";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get__v1_organizations_org_signers_operations_operation: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/signers/operations/{operation}";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_wallets_capabilities: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/wallets/capabilities";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_wallets: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/wallets";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly post_v1_organizations_org_wallets: {
        readonly method: "POST";
        readonly path: "/v1/organizations/{org}/wallets";
        readonly idempotency: true;
        readonly hasBody: true;
    };
    readonly get_v1_organizations_org_wallets_wallet: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/wallets/{wallet}";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_deposit-destinations_capabilities": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/deposit-destinations/capabilities";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_deposit-destinations": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/deposit-destinations";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "post_v1_organizations_org_deposit-destinations": {
        readonly method: "POST";
        readonly path: "/v1/organizations/{org}/deposit-destinations";
        readonly idempotency: true;
        readonly hasBody: true;
    };
    readonly "get_v1_organizations_org_deposit-destinations_destination": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/deposit-destinations/{destination}";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_deposit-destinations_observations": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/deposit-destinations/observations";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_deposit-destinations_observations_observation": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/deposit-destinations/observations/{observation}";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_solana-indexer_capabilities": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/solana-indexer/capabilities";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_solana-indexer_examples": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/solana-indexer/examples";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_solana-indexer_streams": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/solana-indexer/streams";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_solana-indexer_streams_stream": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/solana-indexer/streams/{stream}";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_solana-indexer_streams_stream_events": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/solana-indexer/streams/{stream}/events";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_solana-indexer_streams_stream_pages": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/solana-indexer/streams/{stream}/pages";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_solana-indexer_pages_page": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/solana-indexer/pages/{page}";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_base-indexer_capabilities": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/base-indexer/capabilities";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_base-indexer_examples": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/base-indexer/examples";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_base-indexer_streams": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/base-indexer/streams";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_base-indexer_streams_stream": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/base-indexer/streams/{stream}";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_base-indexer_streams_stream_events": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/base-indexer/streams/{stream}/events";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_base-indexer_streams_stream_pages": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/base-indexer/streams/{stream}/pages";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_base-indexer_pages_page": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/base-indexer/pages/{page}";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_base_indexer_streams_stream_transactions: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/base-indexer/streams/{stream}/transactions";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_collections_capabilities: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/collections/capabilities";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_collections: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/collections";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly post_v1_organizations_org_collections: {
        readonly method: "POST";
        readonly path: "/v1/organizations/{org}/collections";
        readonly idempotency: true;
        readonly hasBody: true;
    };
    readonly get_v1_organizations_org_collections_control: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/collections/control";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_collections_movements: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/collections/movements";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_collections_unmatched: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/collections/unmatched";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_collections_events: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/collections/events";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_collections_events_event: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/collections/events/{event}";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_webhooks: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/webhooks";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_webhooks_deliveries: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/webhooks/deliveries";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_webhooks_deliveries_delivery: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/webhooks/deliveries/{delivery}";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_webhooks_receipts: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/webhooks/receipts";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_checkout_capabilities: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/checkout/capabilities";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_checkout_settings: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/checkout/settings";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_payment-orders": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/payment-orders";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "post_v1_organizations_org_payment-orders": {
        readonly method: "POST";
        readonly path: "/v1/organizations/{org}/payment-orders";
        readonly idempotency: true;
        readonly hasBody: true;
    };
    readonly "get_v1_organizations_org_payment-orders_order": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/payment-orders/{order}";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_payment-orders_order_allocations": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/payment-orders/{order}/allocations";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_payment-orders_order_events": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/payment-orders/{order}/events";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_payment-orders_order_events_event": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/payment-orders/{order}/events/{event}";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_payouts_capabilities: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/payouts/capabilities";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_payouts_control: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/payouts/control";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_payouts: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/payouts";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly post_v1_organizations_org_payouts: {
        readonly method: "POST";
        readonly path: "/v1/organizations/{org}/payouts";
        readonly idempotency: true;
        readonly hasBody: true;
    };
    readonly get_v1_organizations_org_payouts_payout: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/payouts/{payout}";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_payouts_payout_events: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/payouts/{payout}/events";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_payout-batches_capabilities": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/payout-batches/capabilities";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_payout-batches": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/payout-batches";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_payout-batches_batch": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/payout-batches/{batch}";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_payout-batches_batch_events": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/payout-batches/{batch}/events";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_payout-batches_batch_events_event": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/payout-batches/{batch}/events/{event}";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_financial_capabilities: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/financial/capabilities";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_financial_control: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/financial/control";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_financial_policies: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/financial/policies";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_financial_budgets: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/financial/budgets";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_financial_authorizations: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/financial/authorizations";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_financial_authorizations_authorization: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/financial/authorizations/{authorization}";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_financial_authorizations_authorization_events: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/financial/authorizations/{authorization}/events";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_solana-sponsorship_capabilities": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/solana-sponsorship/capabilities";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_solana-sponsorship_control": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/solana-sponsorship/control";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_solana-sponsorship_policies": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/solana-sponsorship/policies";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_solana-sponsorship_requests": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/solana-sponsorship/requests";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_solana-sponsorship_reservations": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/solana-sponsorship/reservations";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_solana-sponsorship_reservations_reservation": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/solana-sponsorship/reservations/{reservation}";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_solana-sponsorship_reservations_reservation_events": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/solana-sponsorship/reservations/{reservation}/events";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_solana-sponsorship_usage": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/solana-sponsorship/usage";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_base-sponsorship_capabilities": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/base-sponsorship/capabilities";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_base-sponsorship_control": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/base-sponsorship/control";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_base-sponsorship_policies": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/base-sponsorship/policies";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_base-sponsorship_requests": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/base-sponsorship/requests";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_base-sponsorship_reservations": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/base-sponsorship/reservations";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_base-sponsorship_reservations_reservation": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/base-sponsorship/reservations/{reservation}";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_base-sponsorship_reservations_reservation_events": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/base-sponsorship/reservations/{reservation}/events";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_base-sponsorship_usage": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/base-sponsorship/usage";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly "get_v1_organizations_org_base-sponsorship_accounts": {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/base-sponsorship/accounts";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_treasury: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/treasury";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_treasury_capabilities: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/treasury/capabilities";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_treasury_rules: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/treasury/rules";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_treasury_proposals: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/treasury/proposals";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_treasury_events: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/treasury/events";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_risk_capabilities: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/risk/capabilities";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_risk_control: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/risk/control";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_risk_cases: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/risk/cases";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_risk_reviews: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/risk/reviews";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_risk_authorizations: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/risk/authorizations";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_crosschain_capabilities: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/crosschain-intents/capabilities";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_crosschain_control: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/crosschain-intents/control";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_crosschain_: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/crosschain-intents";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_crosschain_intent: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/crosschain-intents/{intent}";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_crosschain_intent_events: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/crosschain-intents/{intent}/events";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly m26_get__obligations: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/obligations";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly m26_get__capabilities_obligations: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/obligations/capabilities";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly m26_get__obligation_obligations: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/obligations/{obligation}";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly m26_get__obligation_allocations_obligations: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/obligations/{obligation}/allocations";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly m26_get__obligation_acknowledgements_obligations: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/obligations/{obligation}/acknowledgements";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly m26_get__obligation_disputes_obligations: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/obligations/{obligation}/disputes";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly m26_get__obligation_events_obligations: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/obligations/{obligation}/events";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly evidenceCapabilities: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/evidence/capabilities";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly evidenceIssuerKey: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/evidence/issuer-key";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly evidenceListReceipts: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/evidence/receipts";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly evidenceGetReceipt: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/evidence/receipts/{receipt}";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly evidenceExportReceipt: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/evidence/receipts/{receipt}/export";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly evidenceReceiptFacts: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/evidence/receipts/{receipt}/facts";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly evidenceUnsignedEvidence: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/obligations/{obligation}/evidence";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly evidenceObligationReceipts: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/obligations/{obligation}/receipts";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly recoveryCapabilities: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/recovery/capabilities";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly recoveryListCases: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/recovery/cases";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly recoveryInspectCase: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/recovery/cases/{case}";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly recoveryCaseEvents: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/recovery/cases/{case}/events";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly billingCapabilities: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/billing/capabilities";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly billingCatalog: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/billing/catalog";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly billingSubscription: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/billing/subscription";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly billingPreview: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/billing/preview";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly billingHistoricalPreview: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/billing/preview/{month}";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly billingInvoices: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/billing/invoices";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly billingInvoice: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/billing/invoices/{invoice}";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly billingUsage: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/billing/usage";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly billingCosts: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/billing/costs";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly billingLedger: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/billing/ledger";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly billingEvents: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/billing/events";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly billingExports: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/billing/exports";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_developer_overview: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/developer/overview";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_developer_transactions_id: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/developer/transactions/{id}";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_support_capabilities: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/support/capabilities";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_support_requests: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/support/requests";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_support_requests_id: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/support/requests/{id}";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_support_requests_id_events: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/support/requests/{id}/events";
        readonly idempotency: false;
        readonly hasBody: false;
    };
    readonly get_v1_organizations_org_support_requests_id_grants: {
        readonly method: "GET";
        readonly path: "/v1/organizations/{org}/support/requests/{id}/grants";
        readonly idempotency: false;
        readonly hasBody: false;
    };
};
