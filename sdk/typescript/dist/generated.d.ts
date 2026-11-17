export interface Models {
    "Register": {
        "email": string;
        "password": string;
        "display_name": string;
    };
    "Login": {
        "email": string;
        "password": string;
    };
    "Token": {
        "token": string;
    };
    "MfaCode": (unknown | unknown);
    "OrganizationCreate": {
        "name": string;
    };
    "InvitationCreate": {
        "email": string;
        "role": ("admin" | "developer" | "operator" | "finance" | "approver" | "auditor");
    };
    "MemberChange": {
        "role": ("admin" | "developer" | "operator" | "finance" | "approver" | "auditor");
        "active": boolean;
    };
    "KeyCreate": {
        "name": string;
        "scopes": ReadonlyArray<("organization:read" | "members:read" | "jobs:read" | "jobs:write" | "audit:read" | "signers:read" | "signers:write" | "wallets:read" | "wallets:write" | "destinations:read" | "destinations:write" | "solana:read" | "solana:write" | "base:read" | "base:write" | "collections:read" | "collections:write" | "webhooks:read" | "webhooks:write" | "orders:read" | "orders:write" | "payouts:read" | "payouts:write" | "outcomes:read" | "outcomes:write" | "billing:read" | "support:read")>;
        "environment": ("sandbox");
        "expires_in_seconds": number;
    };
    "DiagnosticRequest": {
        "network": ("solana" | "base");
        "asset": ("USDC" | "USDT");
        "scenario": ("success" | "provider_timeout" | "worker_error");
    };
    "Problem": {
        "code": string;
        "message": string;
        "request_id": string;
        [key: string]: unknown;
    };
    "Envelope": {
        "request_id": string;
        [key: string]: unknown;
    };
    "OneTimeKey": {
        "id": string;
        "secret": string;
        "shown_once": true;
        "environment": "sandbox";
        "request_id": string;
        [key: string]: unknown;
    };
    "EnrollmentConfirm": {
        "code": string;
    };
    "BusinessDeclaration": {
        "business_name": string;
        "country_code": string;
        "business_model": ("payment_fintech" | "merchant_platform" | "business_payouts" | "other");
        "sandbox_notice_version": "sandbox-onboarding-v1";
        "sandbox_notice_accepted": true;
        "expected_revision": number;
    };
    "SandboxPlanSelection": {
        "plan_id": ("sandbox_free" | "evaluation");
        "catalog_version": "sandbox-catalog-v1";
        "expected_revision": number;
    };
    "KybSubmission": {
        "expected_revision": number;
    };
    "RegistryIdentity": {
        "asset_id": ("USDC_SOL" | "USDT_SOL" | "USDC_BASE");
        "asset_version": "2026-11-12.1";
        "network_id": ("solana-mainnet" | "base-mainnet");
        "token_identifier": string;
        "decimals": 6;
    };
    "RegistryConversion": {
        "asset_id": ("USDC_SOL" | "USDT_SOL" | "USDC_BASE");
        "asset_version": "2026-11-12.1";
        "direction": ("to_raw" | "to_decimal");
        "value": string;
    };
    "RegistrySourceCheck": {
        "asset_id": ("USDC_SOL" | "USDT_SOL" | "USDC_BASE");
        "asset_version": "2026-11-12.1";
        "scenario": ("success" | "primary_timeout" | "secondary_timeout" | "both_timeout" | "wrong_chain" | "wrong_decimals" | "wrong_program" | "missing_token" | "malformed" | "rpc_error" | "lagging" | "wrong_id" | "wrong_environment");
    };
    "SignerConnection": {
        "profile": ("fixture_strict" | "fixture_observe_only");
        "network_id": ("solana-mainnet" | "base-mainnet");
        "wallet_reference": string;
        "customer_public_key": string;
    };
    "SignerRequest": {
        "asset_id": ("USDC_SOL" | "USDT_SOL" | "USDC_BASE");
        "asset_version": "2026-11-12.1";
        "recipient": string;
        "amount_raw": string;
        "ttl_seconds": number;
    };
    "SignerRevision": {
        "expected_revision": number;
    };
    "SignerIntent": {
        "asset_id": string;
        "asset_version": string;
        "token_identifier": string;
        "recipient": string;
        "amount_raw": string;
        "policy_reference": string;
    };
    "SignerApproval": {
        "protocol": "azums-fixture-signer-v1";
        "environment": ("local" | "sandbox");
        "organization_id": string;
        "binding_id": string;
        "operation_id": string;
        "nonce": string;
        "expires_at": number;
        "profile": ("fixture_strict" | "fixture_observe_only");
        "network_id": ("solana-mainnet" | "base-mainnet");
        "wallet_reference": string;
        "customer_public_key": string;
        "kind": ("connect" | "sign" | "revoke");
        "intent": (null | Models["SignerIntent"]);
    };
    "SignerCustomerProof": {
        "approval": Models["SignerApproval"];
        "customer_signature": string;
    };
    "SignerReceipt": {
        "proof": Models["SignerCustomerProof"];
        "approval_digest": string;
        "outcome": ("connected_fixture" | "signed_fixture_protocol" | "revoked_fixture");
        "provider_signature": string;
    };
    "FixtureWalletProviderRequest": {
        "protocol": "azums-fixture-wallet-v1";
        "environment": ("local" | "sandbox");
        "organization_id": string;
        "wallet_id": string;
        "customer_reference": string;
        "binding_id": string;
        "binding_revision": number;
        "network_id": ("solana-mainnet" | "base-mainnet");
        "customer_public_key": string;
        "fixture_scenario": ("success" | "commit_then_timeout" | "unavailable_before_create" | "crash_after_dispatch");
    };
    "FixtureWalletReceipt": {
        "request": Models["FixtureWalletProviderRequest"];
        "provider_wallet_reference": string;
        "provider_signature": string;
    };
    "FixtureWallet": {
        "id": string;
        "customer_reference": string;
        "network_id": ("solana-mainnet" | "base-mainnet");
        "binding_id": string;
        "state": ("queued" | "dispatching" | "unknown_outcome" | "provisioned_fixture" | "cancelled_authorization");
        "dispatch_attempts": number;
        "result_code": string;
        "fixture_binding_current": boolean;
        "receipt": (null | Models["FixtureWalletReceipt"]);
        "address": null;
        "token_accounts_created": false;
        "live_deposits_enabled": false;
        "key_control_certified": false;
        "fixture_only": true;
    };
    "FixtureWalletList": (Models["Envelope"] & {
        "wallets": ReadonlyArray<Models["FixtureWallet"]>;
        "limit": 200;
        "fixture_only": true;
        [key: string]: unknown;
    });
    "FixtureDestinationAssignment": {
        "wallet_id": string;
        "asset_id": ("USDC_SOL" | "USDT_SOL" | "USDC_BASE");
        "asset_version": string;
        "model": "fixture_wallet_asset";
    };
    "FixtureDepositObservationInput": {
        "event_id": string;
        "provider_wallet_reference": string;
        "network_id": ("solana-mainnet" | "base-mainnet");
        "asset_id": ("USDC_SOL" | "USDT_SOL" | "USDC_BASE");
        "asset_version": string;
        "token_identifier": string;
        "amount_raw": string;
        "account_status": ("fixture_funded" | "fixture_unfunded" | "fixture_rent_required");
    };
    "FixtureDepositDestination": {
        "id": string;
        "wallet_id": string;
        "customer_reference": string;
        "network_id": string;
        "asset_id": string;
        "asset_version": string;
        "token_identifier": string;
        "provider_wallet_reference": string;
        "fixture_binding_current": boolean;
        "model": "fixture_wallet_asset";
        "receiving_address": null;
        "token_accounts_created": false;
        "rent_lamports": null;
        "live_deposits_enabled": false;
        "key_control_certified": false;
    };
    "FixtureDepositObservation": {
        "id": string;
        "event_id": string;
        "destination_id": string;
        "customer_reference": string;
        "network_id": string;
        "asset_id": string;
        "asset_version": string;
        "provider_wallet_reference": string;
        "amount_raw": string;
        "account_status": ("fixture_funded" | "fixture_unfunded" | "fixture_rent_required");
        "status": ("attributed_fixture" | "blocked_fixture_unfunded" | "blocked_fixture_rent_required");
        "credited": false;
        "source_mode": "synthetic_fixture";
        "rent_lamports": null;
    };
    "SolanaFixturePeer": {
        "genesis": {
            [key: string]: unknown;
        };
        "produced_slots": {
            [key: string]: unknown;
        };
        "block": {
            [key: string]: unknown;
        };
        "status_signatures": ReadonlyArray<string>;
        "statuses": {
            [key: string]: unknown;
        };
    };
    "SolanaFixtureObservation": {
        "slot": number;
        "commitment": ("confirmed" | "finalized");
        "skipped_slots": ReadonlyArray<number>;
        "primary": Models["SolanaFixturePeer"];
        "secondary": Models["SolanaFixturePeer"];
    };
    "SolanaFixturePageInput": {
        "expected_revision": number;
        "mode": ("stream" | "backfill" | "reorg" | "finalize");
        "anchor_slot": number;
        "anchor_hash": string;
        "blocks": ReadonlyArray<Models["SolanaFixtureObservation"]>;
    };
    "SolanaFixtureStreamInput": {
        "name": string;
        "anchor_slot": number;
        "anchor_hash": string;
        "watch_token_accounts": ReadonlyArray<string>;
    };
    "SolanaFixtureControl": {
        "expected_control_revision": number;
        "paused": boolean;
    };
    "SolanaFixtureStream": {
        "id": string;
        "name": string;
        "watch_token_accounts": ReadonlyArray<string>;
        "anchor_slot": number;
        "anchor_hash": string;
        "current_slot": number;
        "current_hash": string;
        "finalized_slot": (number | null);
        "revision": number;
        "paused": boolean;
        "control_revision": number;
        "last_error": (string | null);
        "canonical_events": number;
        "source_mode": "rpc_shaped_fixture";
        "transaction_signature_verified": false;
        "deposit_credited": false;
        "live_ingestion": false;
    };
    "SolanaFixturePage": {
        "id": string;
        "stream_id": string;
        "state": ("queued" | "applied" | "rejected");
        "error_code": (string | null);
        "result": ({
            [key: string]: unknown;
        } | null);
        "input_digest": string;
        "source_mode": "rpc_shaped_fixture";
        "deposit_credited": false;
    };
    "SolanaFixtureTransfer": {
        "event_key": string;
        "signature": string;
        "instruction_path": string;
        "source_token_account": string;
        "destination_token_account": string;
        "sender_owner": string;
        "recipient_owner": string;
        "mint": string;
        "asset_version": string;
        "blockhash": string;
        "asset_id": ("USDC_SOL" | "USDT_SOL");
        "amount_raw": string;
        "decimals": 6;
        "direction": ("incoming" | "outgoing");
        "slot": number;
        "canonical": boolean;
        "state": ("confirmed_fixture" | "finalized_fixture" | "orphaned_fixture");
        "source_mode": "rpc_shaped_fixture";
        "transaction_signature_verified": false;
        "deposit_credited": false;
    };
    "BaseFixturePeer": {
        "chain_id": {
            [key: string]: unknown;
        };
        "block": {
            [key: string]: unknown;
        };
        "receipts": ReadonlyArray<{
            [key: string]: unknown;
        }>;
        "logs": {
            [key: string]: unknown;
        };
        "level_tag": ("latest" | "safe" | "finalized");
        "level_block": {
            [key: string]: unknown;
        };
    };
    "BaseFixtureObservation": {
        "finality": ("unsafe" | "safe" | "finalized");
        "primary": Models["BaseFixturePeer"];
        "secondary": Models["BaseFixturePeer"];
    };
    "BaseFixturePageInput": {
        "expected_revision": number;
        "mode": ("stream" | "backfill" | "reorg" | "promote");
        "anchor_block": number;
        "anchor_hash": string;
        "blocks": ReadonlyArray<Models["BaseFixtureObservation"]>;
    };
    "BaseFixtureStreamInput": {
        "name": string;
        "anchor_block": number;
        "anchor_hash": string;
        "watch_addresses": ReadonlyArray<string>;
    };
    "BaseFixtureControl": {
        "expected_control_revision": number;
        "paused": boolean;
    };
    "BaseFixtureStream": {
        "id": string;
        "name": string;
        "watch_addresses": ReadonlyArray<string>;
        "anchor_block": number;
        "anchor_hash": string;
        "current_block": number;
        "current_hash": string;
        "finalized_block": (number | null);
        "revision": number;
        "paused": boolean;
        "control_revision": number;
        "last_error": (string | null);
        "canonical_events": number;
        "source_mode": "rpc_shaped_fixture";
        "transaction_signature_verified": false;
        "deposit_credited": false;
        "live_ingestion": false;
        "safe_block": (number | null);
    };
    "BaseFixturePage": {
        "id": string;
        "stream_id": string;
        "state": ("queued" | "applied" | "rejected");
        "error_code": (string | null);
        "result": ({
            [key: string]: unknown;
        } | null);
        "input_digest": string;
        "source_mode": "rpc_shaped_fixture";
        "deposit_credited": false;
    };
    "BaseFixtureTransfer": {
        "event_key": string;
        "transaction_hash": string;
        "sender": string;
        "recipient": string;
        "contract": string;
        "asset_version": string;
        "blockhash": string;
        "receipt_log_index": number;
        "log_index": number;
        "asset_id": "USDC_BASE";
        "amount_raw": string;
        "decimals": 6;
        "direction": ("incoming" | "outgoing");
        "block_number": number;
        "canonical": boolean;
        "state": ("unsafe_fixture" | "safe_fixture" | "finalized_fixture" | "orphaned_fixture");
        "source_mode": "rpc_shaped_fixture";
        "transaction_signature_verified": false;
        "deposit_credited": false;
    };
    "BaseFixtureTransaction": {
        "transaction_hash": string;
        "sender": string;
        "nonce": string;
        "to": (string | null);
        "receipt_success": boolean;
        "blockhash": string;
        "block_number": number;
        "canonical": boolean;
        "state": ("unsafe_fixture" | "safe_fixture" | "finalized_fixture" | "orphaned_fixture");
        "replaced_by": ReadonlyArray<string>;
        "transaction_signature_verified": false;
        "replacement_scope": "same_sender_nonce_in_fixture_branch_history";
    };
    "CollectionRegistrationInput": {
        "destination_id": string;
        "source_kind": ("solana_fixture" | "base_fixture");
        "stream_id": string;
        "observed_account": string;
    };
    "CollectionControlInput": {
        "expected_revision": number;
        "paused": boolean;
    };
    "WebhookEndpointInput": {
        "name": string;
        "receiver": "local_fixture";
    };
    "WebhookControlInput": {
        "expected_revision": number;
        "enabled": boolean;
        "scenario": ("accept" | "outage" | "ack_lost_once" | "permanent_error" | "crash_after_dispatch");
    };
    "WebhookReplayInput": {
        "expected_revision": number;
    };
    "CollectionRawEvent": {
        "id": string;
        "payload": string;
        "payload_sha256": string;
    };
    "CollectionFixturePayload": {
        "id": string;
        "organization_id": string;
        "environment": ("local" | "sandbox");
        "type": "deposit.finalized_fixture";
        "created_at": number;
        "data": {
            "movement_id": string;
            "collection_id": string;
            "destination_id": string;
            "customer_reference": string;
            "network_id": ("solana-mainnet" | "base-mainnet");
            "transfer": Models["CollectionFixtureTransfer"];
            "source_evidence": ReadonlyArray<Models["CollectionSourceEvidence"]>;
        };
        "source_mode": "rpc_shaped_fixture";
        "financial_credit_created": false;
        "chain_signature_verified": false;
    };
    "EmptyObject": {};
    "CollectionFixtureTransfer": {
        "asset_id": ("USDC_SOL" | "USDT_SOL" | "USDC_BASE");
        "asset_version": string;
        "token_identifier": string;
        "amount_raw": string;
        "sender": string;
        "recipient": string;
        "observed_account": string;
        "transaction_id": string;
        "event_position": (string | number);
    };
    "CollectionSourceEvidence": {
        "source_kind": ("solana_fixture" | "base_fixture");
        "stream_id": string;
        "blockhash": string;
        "event_key": string;
        "canonical": boolean;
        "finality": ("unsafe_fixture" | "safe_fixture" | "confirmed_fixture" | "finalized_fixture");
    };
    "CollectionRegistration": {
        "id": string;
        "destination_id": string;
        "source_kind": ("solana_fixture" | "base_fixture");
        "stream_id": string;
        "observed_account": string;
        "network_id": string;
        "asset_id": string;
        "asset_version": string;
        "customer_reference": string;
        "ownership_verified": false;
        "financial_credit_created": false;
    };
    "CollectionMovement": {
        "id": string;
        "network_id": string;
        "event_key": string;
        "state": ("unmatched" | "pending_finality_fixture" | "orphaned_fixture" | "attributed_fixture" | "evidence_conflict");
        "reason": string;
        "data": Models["CollectionFixtureTransfer"];
        "source_evidence": ReadonlyArray<Models["CollectionSourceEvidence"]>;
        "collection_id": (string | null);
        "event_id": (string | null);
        "financial_credit_created": false;
        "chain_signature_verified": false;
    };
    "WebhookEndpoint": {
        "id": string;
        "name": string;
        "receiver": "local_fixture";
        "enabled": boolean;
        "scenario": ("accept" | "outage" | "ack_lost_once" | "permanent_error" | "crash_after_dispatch");
        "revision": number;
        "secret_available": false;
    };
    "WebhookAttempt": {
        "ordinal": number;
        "state": ("started" | "acknowledged" | "failed" | "unknown");
        "result_code": (string | null);
        "payload_sha256": string;
    };
    "WebhookDelivery": {
        "id": string;
        "endpoint_id": string;
        "event_id": string;
        "state": ("queued" | "dispatching" | "delivered" | "retry_scheduled" | "dead_letter" | "blocked_authority");
        "attempts": number;
        "cycle_attempts": number;
        "revision": number;
        "last_error": (string | null);
        "attempt_history": ReadonlyArray<Models["WebhookAttempt"]>;
        "financial_credit_created": false;
    };
    "WebhookReceipt": {
        "endpoint_id": string;
        "event_id": string;
        "payload": string;
        "payload_sha256": string;
        "request_count": number;
        "fixture_effect_count": 1;
        "webhook_timestamp": string;
        "webhook_signature": string;
        "financial_credit_created": false;
    };
    "CheckoutBrand": {
        "display_name": string;
        "accent": ("green" | "blue" | "purple");
        "revision": number;
        "business_identity_verified": false;
    };
    "CheckoutBrandInput": {
        "expected_revision": number;
        "display_name": string;
        "accent": ("green" | "blue" | "purple");
    };
    "PaymentOrderInput": {
        "merchant_reference": string;
        "collection_id": string;
        "amount": string;
        "title": string;
        "expires_in_seconds"?: number;
    };
    "CheckoutSummary": {
        "state": ("awaiting_payment_fixture" | "pending_finality_fixture" | "partially_paid_fixture" | "paid_fixture" | "overpaid_fixture" | "expired_fixture" | "late_payment_fixture" | "wrong_asset_fixture" | "review_fixture");
        "finalized_on_time_raw": string;
        "pending_on_time_raw": string;
        "late_observed_raw": string;
        "remaining_raw": string;
        "overpaid_raw": string;
        "wrong_asset_movements": number;
        "conflicting_movements": number;
        "source_holds": number;
        "link_expired": boolean;
        "review_required": boolean;
        "financial_credit_created": false;
        "actual_deposit_verified": false;
        "merchant_invoice_settled": false;
    };
    "PublicCheckout": {
        "id": string;
        "title": string;
        "merchant": Models["CheckoutBrand"];
        "asset_id": ("USDC_SOL" | "USDT_SOL" | "USDC_BASE");
        "asset_version": string;
        "symbol": ("USDC" | "USDT");
        "network_id": ("solana-mainnet" | "base-mainnet");
        "token_identifier": string;
        "decimals": 6;
        "amount_raw": string;
        "amount_decimal": string;
        "expires_at_epoch": number;
        "server_now_epoch": number;
        "state": ("awaiting_payment_fixture" | "pending_finality_fixture" | "partially_paid_fixture" | "paid_fixture" | "overpaid_fixture" | "expired_fixture" | "late_payment_fixture" | "wrong_asset_fixture" | "review_fixture");
        "summary": Models["CheckoutSummary"];
        "revision": number;
        "source_mode": "rpc_shaped_fixture";
        "timing_policy": "first_retained_fixture_movement";
        "receiving_address": null;
        "payment_qr": null;
        "wallet_connection_enabled": false;
        "financial_credit_created": false;
        "actual_deposit_verified": false;
        "merchant_invoice_settled": false;
        "live_payments_enabled": false;
        "projection_stale": boolean;
    };
    "PaymentOrder": {
        "id": string;
        "title": string;
        "merchant": Models["CheckoutBrand"];
        "asset_id": ("USDC_SOL" | "USDT_SOL" | "USDC_BASE");
        "asset_version": string;
        "symbol": ("USDC" | "USDT");
        "network_id": ("solana-mainnet" | "base-mainnet");
        "token_identifier": string;
        "decimals": 6;
        "amount_raw": string;
        "amount_decimal": string;
        "expires_at_epoch": number;
        "server_now_epoch": number;
        "state": ("awaiting_payment_fixture" | "pending_finality_fixture" | "partially_paid_fixture" | "paid_fixture" | "overpaid_fixture" | "expired_fixture" | "late_payment_fixture" | "wrong_asset_fixture" | "review_fixture");
        "summary": Models["CheckoutSummary"];
        "revision": number;
        "source_mode": "rpc_shaped_fixture";
        "timing_policy": "first_retained_fixture_movement";
        "receiving_address": null;
        "payment_qr": null;
        "wallet_connection_enabled": false;
        "financial_credit_created": false;
        "actual_deposit_verified": false;
        "merchant_invoice_settled": false;
        "live_payments_enabled": false;
        "projection_stale": boolean;
        "organization_id": string;
        "collection_id": string;
        "merchant_reference": string;
        "checkout_path": string;
        "last_error": (string | null);
    };
    "OrderAllocation": {
        "movement_id": string;
        "source_event_id": (string | null);
        "classification": ("finalized_on_time" | "pending_finality" | "late" | "wrong_asset" | "source_hold" | "conflict" | "orphaned");
        "on_time": boolean;
        "first_retained_at_epoch": number;
        "source_state": ("unmatched" | "pending_finality_fixture" | "orphaned_fixture" | "attributed_fixture" | "evidence_conflict");
        "source_reason": string;
        "transfer": Models["CollectionFixtureTransfer"];
        "source_evidence": ReadonlyArray<Models["CollectionSourceEvidence"]>;
        "financial_credit_created": false;
    };
    "CheckoutEvent": {
        "id": string;
        "revision": number;
        "state": ("awaiting_payment_fixture" | "pending_finality_fixture" | "partially_paid_fixture" | "paid_fixture" | "overpaid_fixture" | "expired_fixture" | "late_payment_fixture" | "wrong_asset_fixture" | "review_fixture");
        "allocation_snapshot_sha256": string;
        "payload": string;
        "payload_sha256": string;
    };
    "CheckoutEventDetail": {
        "id": string;
        "revision": number;
        "state": ("awaiting_payment_fixture" | "pending_finality_fixture" | "partially_paid_fixture" | "paid_fixture" | "overpaid_fixture" | "expired_fixture" | "late_payment_fixture" | "wrong_asset_fixture" | "review_fixture");
        "allocation_snapshot_sha256": string;
        "payload": string;
        "payload_sha256": string;
        "allocation_snapshot": string;
    };
    "CheckoutFixturePayload": {
        "id": string;
        "organization_id": string;
        "environment": ("local" | "sandbox");
        "type": "checkout.updated_fixture";
        "created_at": number;
        "source_mode": "rpc_shaped_fixture";
        "financial_credit_created": false;
        "chain_signature_verified": false;
        "data": {
            "order_id": string;
            "merchant_reference": string;
            "collection_id": string;
            "network_id": ("solana-mainnet" | "base-mainnet");
            "asset_id": ("USDC_SOL" | "USDT_SOL" | "USDC_BASE");
            "asset_version": string;
            "amount_raw": string;
            "revision": number;
            "summary": Models["CheckoutSummary"];
            "allocation_snapshot_sha256": string;
            "allocation_count": number;
            "receiving_address": null;
            "merchant_invoice_settled": false;
        };
    };
    "PayoutInput": {
        "wallet_id": string;
        "merchant_reference": string;
        "asset_id": ("USDC_SOL" | "USDT_SOL" | "USDC_BASE");
        "asset_version": string;
        "recipient_reference": string;
        "amount_raw": string;
        "max_fee_raw": string;
        "scenario": ("success" | "commit_then_timeout" | "unavailable_before_submit" | "failed" | "pending" | "reorg" | "crash_after_dispatch");
    };
    "PayoutApproveInput": {
        "expected_revision": number;
        "ttl_seconds": number;
    };
    "PayoutControlInput": {
        "expected_revision": number;
        "paused": boolean;
    };
    "PayoutControl": {
        "revision": number;
        "paused": boolean;
        "fixture_only": true;
        "live_payouts_enabled": false;
    };
    "PayoutTemplate": (unknown);
    "PayoutCustomerProof": {
        "template": Models["PayoutTemplate"];
        "customer_signature": string;
    };
    "SignedPayout": {
        "proof": Models["PayoutCustomerProof"];
        "provider_signature": string;
        "fee_signature"?: Models["SponsorFeeSignature"];
    };
    "PayoutNetworkEvidence": {
        "environment": ("local" | "sandbox");
        "template": Models["PayoutTemplate"];
        "signed_sha256": string;
        "fixture_tx_id": string;
        "state": ("submitted_fixture" | "chain_confirmed_fixture" | "chain_finalized_fixture" | "failed_confirmed_fixture" | "orphaned_fixture");
        "fee_raw": string;
        "actual_payout_verified": false;
        "native_transaction_signed": false;
        "model": "elapsed_development_clock_not_chain_finality";
    };
    "Payout": {
        "id": string;
        "organization_id": string;
        "wallet_id": string;
        "merchant_reference": string;
        "network_id": ("solana-mainnet" | "base-mainnet");
        "asset_id": ("USDC_SOL" | "USDT_SOL" | "USDC_BASE");
        "asset_version": string;
        "token_identifier": string;
        "symbol": string;
        "amount_raw": string;
        "amount_decimal": string;
        "recipient_reference": string;
        "max_fee_raw": string;
        "state": ("received_fixture" | "fee_required_fixture" | "awaiting_customer_approval" | "queued_fixture" | "dispatching_fixture" | "submitted_fixture" | "chain_confirmed_fixture" | "chain_finalized_fixture" | "unknown_outcome" | "expired_fixture" | "failed_confirmed_fixture" | "action_required_fixture");
        "revision": number;
        "result_code": string;
        "reservation_held": boolean;
        "dispatch_attempts": number;
        "template": (Models["PayoutTemplate"] | null);
        "signed_envelope": (Models["SignedPayout"] | null);
        "signed_sha256": (string | null);
        "fixture_tx_id": (string | null);
        "evidence": (Models["PayoutNetworkEvidence"] | null);
        "fixture_only": true;
        "native_transaction_signed": false;
        "actual_payout_verified": false;
        "financial_credit_created": false;
        "merchant_invoice_settled": false;
        "production_enabled": false;
        "created_by": string;
        "approved_by": (string | null);
        "actor_key_id": (string | null);
        "binding_id": string;
        "request_id": string;
        "binding_revision": number;
        "control_revision": (number | null);
    };
    "PayoutEvent": {
        "id": string;
        "revision": number;
        "state": ("received_fixture" | "fee_required_fixture" | "awaiting_customer_approval" | "queued_fixture" | "dispatching_fixture" | "submitted_fixture" | "chain_confirmed_fixture" | "chain_finalized_fixture" | "unknown_outcome" | "expired_fixture" | "failed_confirmed_fixture" | "action_required_fixture");
        "payload": string;
        "payload_sha256": string;
    };
    "PayoutCapabilities": {
        "mode": "fixture_only";
        "assets": ["USDC_SOL", "USDT_SOL", "USDC_BASE"];
        "transaction_encoding": "azums-payout-fixture-v1";
        "external_customer_protocol_approval_required": true;
        "live_signing": false;
        "live_broadcast": false;
        "actual_payouts_verified": 0;
        "risk_cleared": false;
        "financial_policy_certified": false;
        "gas_sponsorship": false;
        "recovery": string;
        "request_id": string;
    };
    "PayoutResult": (Models["Envelope"] & {
        "payout": Models["Payout"];
        "replayed"?: boolean;
        "customer_approval_required"?: boolean;
        [key: string]: unknown;
    });
    "PayoutList": (Models["Envelope"] & {
        "payouts": ReadonlyArray<Models["Payout"]>;
        "limit": 200;
        [key: string]: unknown;
    });
    "PayoutEvents": (Models["Envelope"] & {
        "events": ReadonlyArray<Models["PayoutEvent"]>;
        "limit": 200;
        [key: string]: unknown;
    });
    "PayoutControlResult": (Models["Envelope"] & {
        "control": Models["PayoutControl"];
        [key: string]: unknown;
    });
    "PayoutLookupQueued": (Models["Envelope"] & {
        "payout_id": string;
        "lookup_queued": true;
        "external_submit_retried": false;
        [key: string]: unknown;
    });
    "EmptyInput": {};
    "BatchInstruction": {
        "wallet_id": string;
        "asset_id": string;
        "asset_version": string;
        "recipient_reference": string;
        "amount_raw": string;
        "max_fee_raw": string;
        "scenario": ("success" | "commit_then_timeout" | "unavailable_before_submit" | "failed" | "pending" | "reorg" | "crash_after_dispatch");
        "item_reference": string;
    };
    "BatchInput": {
        "merchant_reference": string;
        "items": ReadonlyArray<Models["BatchInstruction"]>;
    };
    "BatchRetryInput": {
        "expected_revision": number;
    };
    "BatchCounts": {
        "total": number;
        "successful": number;
        "failed": number;
        "denied": number;
        "unknown": number;
        "pending": number;
    };
    "BatchFeeGroup": {
        "network_id": ("solana-mainnet" | "base-mainnet");
        "unit": ("lamports" | "wei");
        "modeled_terminal_fee_raw": string;
    };
    "BatchPrincipalGroup": {
        "network_id": ("solana-mainnet" | "base-mainnet");
        "asset_id": ("USDC_SOL" | "USDT_SOL" | "USDC_BASE");
        "asset_version": string;
        "admitted_raw": string;
        "successful_fixture_raw": string;
        "unknown_fixture_raw": string;
    };
    "BatchAccounting": {
        "contract_version": "batch-fixture-accounting-v1";
        "logical_instruction_units": number;
        "submitted_logical_units": number;
        "dispatch_attempt_units": number;
        "unsettled_fee_attempts": number;
        "modeled_terminal_fees": ReadonlyArray<Models["BatchFeeGroup"]>;
        "principal_by_asset": ReadonlyArray<Models["BatchPrincipalGroup"]>;
        "billable_units": 0;
        "actual_network_fees_verified": false;
        "actual_principal_settled": false;
        "billing_enabled": false;
    };
    "BatchSummary": {
        "state": ("action_required_fixture" | "all_successful_fixture" | "partial_success_fixture" | "pending_fixture" | "all_denied_fixture" | "failed_fixture");
        "counts": Models["BatchCounts"];
        "accounting": Models["BatchAccounting"];
    };
    "BatchPayoutCompact": {
        "id": string;
        "state": ("received_fixture" | "fee_required_fixture" | "awaiting_customer_approval" | "queued_fixture" | "dispatching_fixture" | "submitted_fixture" | "chain_confirmed_fixture" | "chain_finalized_fixture" | "unknown_outcome" | "expired_fixture" | "failed_confirmed_fixture" | "action_required_fixture");
        "revision": number;
        "asset_id": ("USDC_SOL" | "USDT_SOL" | "USDC_BASE");
        "asset_version": string;
        "network_id": ("solana-mainnet" | "base-mainnet");
        "amount_raw": string;
        "amount_decimal": string;
        "symbol": string;
        "dispatch_attempts": number;
        "reservation_held": boolean;
        "native_transaction_signed": false;
        "actual_payout_verified": false;
    };
    "BatchAttempt": {
        "payout_id": string;
        "attempt_no": number;
        "state": ("received_fixture" | "fee_required_fixture" | "awaiting_customer_approval" | "queued_fixture" | "dispatching_fixture" | "submitted_fixture" | "chain_confirmed_fixture" | "chain_finalized_fixture" | "unknown_outcome" | "expired_fixture" | "failed_confirmed_fixture" | "action_required_fixture");
        "revision": number;
        "dispatch_attempts": number;
    };
    "BatchItem": {
        "id": string;
        "item_reference": string;
        "position": number;
        "instruction": Models["BatchInstruction"];
        "current_payout_id": (string | null);
        "attempt_no": number;
        "admission_tries": number;
        "revision": number;
        "admission_code": string;
        "outcome": ("successful" | "failed" | "denied" | "unknown" | "pending");
        "safe_reprepare": boolean;
        "attempts": ReadonlyArray<Models["BatchAttempt"]>;
        "payout": (Models["BatchPayoutCompact"] | null);
    };
    "Batch": {
        "id": string;
        "organization_id": string;
        "merchant_reference": string;
        "environment": ("local" | "sandbox");
        "revision": number;
        "item_count": number;
        "summary": Models["BatchSummary"];
        "items": ReadonlyArray<Models["BatchItem"]>;
        "fingerprint": string;
        "snapshot_stale": boolean;
        "summary_source": "canonical_child_payouts_and_retained_attempts";
        "actual_payouts_verified": 0;
        "financial_credits": 0;
        "native_transactions_signed": 0;
        "live_broadcast": false;
        "fixture_only": true;
    };
    "BatchListEntry": {
        "id": string;
        "organization_id": string;
        "merchant_reference": string;
        "environment": ("local" | "sandbox");
        "revision": number;
        "item_count": number;
        "summary": Models["BatchSummary"];
        "fingerprint": string;
        "snapshot_stale": boolean;
        "summary_source": "canonical_child_payouts_and_retained_attempts";
        "actual_payouts_verified": 0;
        "financial_credits": 0;
        "native_transactions_signed": 0;
        "live_broadcast": false;
        "fixture_only": true;
    };
    "BatchEvent": {
        "id": string;
        "revision": number;
        "snapshot": string;
        "snapshot_sha256": string;
    };
    "BatchRetryItem": {
        "item_id": string;
        "disposition": ("original_authority_denied" | "retry_limit_reached" | "successful_not_resubmitted" | "retained_outcome_not_replaced" | "admitted" | "reprepared_unsigned_expiry" | "admission_denied");
        "payout_id": (string | null);
        "prior_payout_id"?: (string | null);
    };
    "BatchRetryReceipt": {
        "id": string;
        "batch_id": string;
        "items": ReadonlyArray<Models["BatchRetryItem"]>;
        "additional_billable_units": 0;
        "combined_transaction": false;
    };
    "BatchCapabilities": {
        "request_id": string;
        "mode": "fixture_only";
        "maximum_items": 50;
        "maximum_admission_tries": 8;
        "assets": ["USDC_SOL", "USDT_SOL", "USDC_BASE"];
        "accounting_contract": "batch-fixture-accounting-v1";
        "approval": string;
        "retry": string;
        "combined_transaction": false;
        "billable_units": 0;
        "actual_payouts_verified": 0;
        "live_broadcast": false;
    };
    "BatchResult": (Models["Envelope"] & {
        "batch": Models["Batch"];
        "replayed"?: boolean;
        "retry_receipt"?: Models["BatchRetryReceipt"];
        [key: string]: unknown;
    });
    "BatchReadResult": (Models["Envelope"] & {
        "batches": ReadonlyArray<Models["Batch"]>;
        "limit": 50;
        [key: string]: unknown;
    });
    "BatchListResult": (Models["Envelope"] & {
        "batches": ReadonlyArray<Models["BatchListEntry"]>;
        "limit": 50;
        [key: string]: unknown;
    });
    "BatchEventsResult": (Models["Envelope"] & {
        "events": ReadonlyArray<Models["BatchEvent"]>;
        "limit": 100;
        [key: string]: unknown;
    });
    "FinancialGrant": {
        "id": string;
        "policy_id": string;
        "policy_revision": number;
        "policy_sha256": string;
        "control_revision": number;
        "expires_at": number;
    };
    "FinancialPolicyInput": {
        "expected_revision": number;
        "asset_id": ("USDC_SOL" | "USDT_SOL" | "USDC_BASE");
        "asset_version": string;
        "recipients": ReadonlyArray<string>;
        "wallet_ids": ReadonlyArray<string>;
        "per_transfer_raw": string;
        "daily_limit_raw": string;
        "approval_roles": ReadonlyArray<("owner" | "admin" | "approver")>;
        "max_authorizations_per_minute": number;
        "authorization_ttl_seconds": number;
        "valid_for_seconds": number;
    };
    "FinancialPolicyDocument": {
        "policy_id": string;
        "organization_id": string;
        "environment": ("local" | "sandbox");
        "network_id": ("solana-mainnet" | "base-mainnet");
        "revision": number;
        "expires_at": number;
        "rules": Models["FinancialPolicyInput"];
    };
    "FinancialControlInput": {
        "expected_revision": number;
        "enabled": boolean;
        "halted": boolean;
    };
    "FinancialControl": {
        "enabled": boolean;
        "halted": boolean;
        "revision": number;
        "mode": ("azums_path_fixture_gated" | "monitor_only");
        "external_signer_enforcement": "monitor_only";
        "certified_signer_routes": 0;
        "live_payments_enabled": false;
    };
    "FinancialPolicy": {
        "id": string;
        "organization_id": string;
        "asset_id": ("USDC_SOL" | "USDT_SOL" | "USDC_BASE");
        "asset_version": string;
        "network_id": ("solana-mainnet" | "base-mainnet");
        "revision": number;
        "document": string;
        "document_sha256": string;
        "expires_at": number;
        "created_by": string;
        "created_at": string;
    };
    "FinancialAuthorization": {
        "id": string;
        "organization_id": string;
        "payout_id": string;
        "policy_id": string;
        "policy_revision": number;
        "policy_sha256": string;
        "control_revision": number;
        "asset_id": ("USDC_SOL" | "USDT_SOL" | "USDC_BASE");
        "asset_version": string;
        "network_id": ("solana-mainnet" | "base-mainnet");
        "recipient_reference": string;
        "amount_raw": string;
        "budget_day": number;
        "template_sha256": string;
        "expires_at": number;
        "approved_by": string;
        "approval_role": ("owner" | "admin" | "approver");
        "state": ("reserved" | "consumed" | "spent_fixture" | "released");
        "revision": number;
        "created_at": string;
        "updated_at": string;
    };
    "FinancialEvent": {
        "id": string;
        "organization_id": string;
        "authorization_id": string;
        "revision": number;
        "payload": string;
        "payload_sha256": string;
        "created_at": string;
    };
    "FinancialBudget": {
        "asset_id": ("USDC_SOL" | "USDT_SOL" | "USDC_BASE");
        "asset_version": string;
        "network_id": ("solana-mainnet" | "base-mainnet");
        "budget_day": number;
        "held_raw": string;
        "spent_fixture_raw": string;
        "released_raw": string;
        "issued_count": number;
    };
    "FinancialControlResult": (Models["Envelope"] & {
        "control": Models["FinancialControl"];
        [key: string]: unknown;
    });
    "FinancialPolicyResult": (Models["Envelope"] & {
        "policy_id": string;
        "revision": number;
        "policy_sha256": string;
        "expires_at": number;
        [key: string]: unknown;
    });
    "FinancialPoliciesResult": (Models["Envelope"] & {
        "policies": ReadonlyArray<Models["FinancialPolicy"]>;
        "current_policies": ReadonlyArray<Models["FinancialPolicy"]>;
        "limit": 100;
        [key: string]: unknown;
    });
    "FinancialBudgetsResult": (Models["Envelope"] & {
        "budget_day": number;
        "budgets": ReadonlyArray<Models["FinancialBudget"]>;
        "source": "canonical_authorization_reservations";
        "actual_funds_reserved": false;
        "actual_principal_settled": false;
        [key: string]: unknown;
    });
    "FinancialAuthorizationsResult": (Models["Envelope"] & {
        "authorizations": ReadonlyArray<Models["FinancialAuthorization"]>;
        "limit": 100;
        "external_signer_enforcement": "monitor_only";
        [key: string]: unknown;
    });
    "FinancialEventsResult": (Models["Envelope"] & {
        "events": ReadonlyArray<Models["FinancialEvent"]>;
        [key: string]: unknown;
    });
    "FinancialCapabilities": (Models["Envelope"] & {
        "mode": "fixture_only";
        "budget_contract": "authorization-day-principal-v1";
        "external_signer_enforcement": "monitor_only";
        "certified_signer_routes": 0;
        "live_payments_enabled": false;
        "actual_funds_reserved": false;
        "billing_enabled": false;
        "maximum_policy_recipients": 20;
        "maximum_policy_wallets": 50;
        [key: string]: unknown;
    });
    "SponsorGrant": {
        "id": string;
        "policy_id": string;
        "policy_revision": number;
        "policy_sha256": string;
        "control_revision": number;
        "fee_payer_public_key": string;
        "quoted_fee_lamports": 5000;
        "fee_ceiling_lamports": number;
        "quoted_rent_lamports": 0;
        "rent_ceiling_lamports": 0;
        "budget_day": number;
        "expires_at": number;
    };
    "SponsorFeeSignature": {
        "public_key": string;
        "signature": string;
    };
    "SponsorPolicyInput": {
        "expected_revision": number;
        "assets": ReadonlyArray<("USDC_SOL" | "USDT_SOL")>;
        "daily_fee_budget_lamports": string;
        "modeled_balance_lamports": string;
        "low_water_lamports": string;
        "fee_ceiling_lamports": number;
        "max_authorizations_per_minute": number;
        "authorization_ttl_seconds": number;
        "valid_for_seconds": number;
    };
    "SponsorPolicyDocument": {
        "id": string;
        "organization_id": string;
        "environment": ("local" | "sandbox");
        "network_id": "solana-mainnet";
        "revision": number;
        "expires_at": number;
        "rules": Models["SponsorPolicyInput"];
        "modeled_allocation_only": true;
    };
    "SponsorControlInput": {
        "expected_revision": number;
        "halted": boolean;
    };
    "SponsorControl": {
        "halted": boolean;
        "revision": number;
        "fixture_only": true;
        "live_sponsorship_enabled": false;
    };
    "SponsorCurrentPolicy": {
        "id": string;
        "revision": number;
        "document": string;
        "document_sha256": string;
        "expires_at": number;
    };
    "SponsorPolicy": {
        "id": string;
        "revision": number;
        "document": string;
        "document_sha256": string;
        "expires_at": number;
        "organization_id": string;
        "created_by": string;
        "created_at": string;
    };
    "SponsorRequestInput": {
        "payout_id": string;
        "expected_revision": number;
        "quote_scenario": ("standard" | "fee_spike" | "rent_required" | "quote_unavailable");
    };
    "SponsorRequest": {
        "id": string;
        "organization_id": string;
        "payout_id": string;
        "quote_scenario": ("standard" | "fee_spike" | "rent_required" | "quote_unavailable");
        "created_by": string;
        "actor_key_id": (string | null);
        "request_id": string;
        "created_at": string;
    };
    "SponsorReservation": {
        "id": string;
        "organization_id": string;
        "payout_id": string;
        "request_id": string;
        "policy_id": string;
        "policy_revision": number;
        "policy_sha256": string;
        "control_revision": number;
        "fee_payer_public_key": string;
        "grant_payload": string;
        "grant_sha256": string;
        "budget_day": number;
        "expires_at": number;
        "fee_ceiling_lamports": number;
        "rent_ceiling_lamports": 0;
        "modeled_fee_spent_lamports": (0 | 5000);
        "modeled_rent_spent_lamports": 0;
        "state": ("reserved" | "consumed" | "spent_fixture" | "released");
        "revision": number;
        "created_at": string;
        "updated_at": string;
    };
    "SponsorEvent": {
        "id": string;
        "organization_id": string;
        "reservation_id": string;
        "revision": number;
        "payload": string;
        "payload_sha256": string;
        "created_at": string;
    };
    "SponsorUsage": {
        "budget_day": number;
        "held_lamports": string;
        "modeled_fee_spent_lamports": string;
        "modeled_rent_spent_lamports": "0";
        "daily_committed_lamports": string;
        "issued_today": number;
    };
    "SponsorControlResult": (Models["Envelope"] & {
        "control": Models["SponsorControl"];
        [key: string]: unknown;
    });
    "SponsorPoliciesResult": (Models["Envelope"] & {
        "current_policy": (Models["SponsorCurrentPolicy"] | null);
        "policies": ReadonlyArray<Models["SponsorPolicy"]>;
        "limit": 100;
        [key: string]: unknown;
    });
    "SponsorPolicyResult": (Models["Envelope"] & {
        "policy_id": string;
        "revision": number;
        "document_sha256": string;
        "expires_at": number;
        [key: string]: unknown;
    });
    "SponsorRequestsResult": (Models["Envelope"] & {
        "requests": ReadonlyArray<Models["SponsorRequest"]>;
        "limit": 100;
        [key: string]: unknown;
    });
    "SponsorRequestResult": (Models["Envelope"] & {
        "sponsor_request_id": string;
        "payout_id": string;
        "replayed": boolean;
        [key: string]: unknown;
    });
    "SponsorReservationsResult": (Models["Envelope"] & {
        "reservations": ReadonlyArray<Models["SponsorReservation"]>;
        "limit": 100;
        [key: string]: unknown;
    });
    "SponsorEventsResult": (Models["Envelope"] & {
        "events": ReadonlyArray<Models["SponsorEvent"]>;
        [key: string]: unknown;
    });
    "SponsorUsageResult": (Models["Envelope"] & {
        "usage": Models["SponsorUsage"];
        "source": "canonical_sponsor_reservations";
        "actual_sol_spend_verified": false;
        "actual_sol_balance_verified": false;
        "actual_rent_verified": false;
        "customer_principal_charged": false;
        "billing_enabled": false;
        [key: string]: unknown;
    });
    "SponsorCapabilities": (Models["Envelope"] & {
        "mode": "fixture_only";
        "assets": ["USDC_SOL", "USDT_SOL"];
        "network_id": "solana-mainnet";
        "fee_payer_public_key": string;
        "customer_token_signature_required": true;
        "separate_company_fee_signature_required": true;
        "actual_sol_spend_verified": false;
        "actual_sol_balance_verified": false;
        "native_transaction_signed": false;
        "token_account_creation": false;
        "rent_quote_verified": false;
        "base_sponsorship": false;
        "billing_enabled": false;
        [key: string]: unknown;
    });
    "BaseSponsorGrant": {
        "id": string;
        "policy_id": string;
        "policy_revision": number;
        "policy_sha256": string;
        "control_revision": number;
        "fee_payer_public_key": string;
        "account_id": string;
        "account_revision": number;
        "account_sha256": string;
        "account_model": "fixture_erc4337_v0_7_transfer_only";
        "entry_point_reference": "fixture_entrypoint_v0_7";
        "paymaster_reference": "fixture_base_verifying_paymaster";
        "call_selector": "a9059cbb";
        "call_value_wei": "0";
        "modeled_gas_units": 210000;
        "max_fee_per_gas_wei": "200000000";
        "quoted_fee_wei": "42000000000000";
        "fee_ceiling_wei": string;
        "operation_sha256": string;
        "budget_day": number;
        "expires_at": number;
    };
    "BaseSponsorFeeSignature": {
        "public_key": string;
        "signature": string;
    };
    "BaseSponsorPolicyInput": {
        "expected_revision": number;
        "assets": ["USDC_BASE"];
        "daily_fee_budget_wei": string;
        "modeled_balance_wei": string;
        "low_water_wei": string;
        "fee_ceiling_wei": string;
        "max_authorizations_per_minute": number;
        "authorization_ttl_seconds": number;
        "valid_for_seconds": number;
        "accounts": ReadonlyArray<string>;
        "max_gas_units": number;
        "max_fee_per_gas_wei": string;
    };
    "BaseSponsorPolicyDocument": {
        "id": string;
        "organization_id": string;
        "environment": ("local" | "sandbox");
        "network_id": "base-mainnet";
        "revision": number;
        "expires_at": number;
        "rules": Models["BaseSponsorPolicyInput"];
        "modeled_allocation_only": true;
    };
    "BaseSponsorControlInput": {
        "expected_revision": number;
        "halted": boolean;
    };
    "BaseSponsorControl": {
        "halted": boolean;
        "revision": number;
        "fixture_only": true;
        "live_sponsorship_enabled": false;
    };
    "BaseSponsorCurrentPolicy": {
        "id": string;
        "revision": number;
        "document": string;
        "document_sha256": string;
        "expires_at": number;
    };
    "BaseSponsorPolicy": {
        "id": string;
        "revision": number;
        "document": string;
        "document_sha256": string;
        "expires_at": number;
        "organization_id": string;
        "created_by": string;
        "created_at": string;
    };
    "BaseSponsorRequestInput": {
        "payout_id": string;
        "expected_revision": number;
        "quote_scenario": ("standard" | "fee_spike" | "paymaster_rejected" | "validation_reentry" | "unsupported_call" | "quote_unavailable");
        "account_route": ("smart_account" | "eoa" | "relay");
    };
    "BaseSponsorRequest": {
        "id": string;
        "organization_id": string;
        "payout_id": string;
        "quote_scenario": ("standard" | "fee_spike" | "paymaster_rejected" | "validation_reentry" | "unsupported_call" | "quote_unavailable");
        "created_by": string;
        "actor_key_id": (string | null);
        "request_id": string;
        "created_at": string;
    };
    "BaseSponsorReservation": {
        "id": string;
        "organization_id": string;
        "payout_id": string;
        "request_id": string;
        "policy_id": string;
        "policy_revision": number;
        "policy_sha256": string;
        "control_revision": number;
        "fee_payer_public_key": string;
        "grant_payload": string;
        "grant_sha256": string;
        "budget_day": number;
        "expires_at": number;
        "fee_ceiling_wei": string;
        "modeled_fee_spent_wei": ("0" | "42000000000000");
        "state": ("reserved" | "consumed" | "spent_fixture" | "released");
        "revision": number;
        "created_at": string;
        "updated_at": string;
        "account_id": string;
        "account_revision": number;
        "account_sha256": string;
    };
    "BaseSponsorEvent": {
        "id": string;
        "organization_id": string;
        "reservation_id": string;
        "revision": number;
        "payload": string;
        "payload_sha256": string;
        "created_at": string;
    };
    "BaseSponsorUsage": {
        "budget_day": number;
        "held_wei": string;
        "modeled_fee_spent_wei": string;
        "daily_committed_wei": string;
        "issued_today": number;
    };
    "BaseSponsorControlResult": (Models["Envelope"] & {
        "control": Models["BaseSponsorControl"];
        [key: string]: unknown;
    });
    "BaseSponsorPoliciesResult": (Models["Envelope"] & {
        "current_policy": (Models["BaseSponsorCurrentPolicy"] | null);
        "policies": ReadonlyArray<Models["BaseSponsorPolicy"]>;
        "limit": 100;
        [key: string]: unknown;
    });
    "BaseSponsorPolicyResult": (Models["Envelope"] & {
        "policy_id": string;
        "revision": number;
        "document_sha256": string;
        "expires_at": number;
        [key: string]: unknown;
    });
    "BaseSponsorRequestsResult": (Models["Envelope"] & {
        "requests": ReadonlyArray<Models["BaseSponsorRequest"]>;
        "limit": 100;
        [key: string]: unknown;
    });
    "BaseSponsorRequestResult": (Models["Envelope"] & {
        "base_sponsor_request_id": string;
        "payout_id": string;
        "replayed": boolean;
        [key: string]: unknown;
    });
    "BaseSponsorReservationsResult": (Models["Envelope"] & {
        "reservations": ReadonlyArray<Models["BaseSponsorReservation"]>;
        "limit": 100;
        [key: string]: unknown;
    });
    "BaseSponsorEventsResult": (Models["Envelope"] & {
        "events": ReadonlyArray<Models["BaseSponsorEvent"]>;
        [key: string]: unknown;
    });
    "BaseSponsorUsageResult": (Models["Envelope"] & {
        "usage": Models["BaseSponsorUsage"];
        "source": "canonical_base_sponsor_reservations";
        "actual_eth_spend_verified": false;
        "actual_eth_balance_verified": false;
        "native_user_operation_encoded": false;
        "customer_principal_charged": false;
        "billing_enabled": false;
        [key: string]: unknown;
    });
    "BaseSponsorCapabilities": (Models["Envelope"] & {
        "mode": "fixture_only";
        "assets": ["USDC_BASE"];
        "network_id": "base-mainnet";
        "account_model": "fixture_erc4337_v0_7_transfer_only";
        "entry_point_reference": "fixture_entrypoint_v0_7";
        "paymaster_reference": "fixture_base_verifying_paymaster";
        "fee_payer_public_key": string;
        "customer_token_signature_required": true;
        "separate_company_fee_signature_required": true;
        "eoa_gasless_supported": false;
        "relay_supported": false;
        "actual_eth_spend_verified": false;
        "actual_eth_balance_verified": false;
        "native_user_operation_encoded": false;
        "smart_account_certified": false;
        "calldata_encoded": false;
        "billing_enabled": false;
        [key: string]: unknown;
    });
    "BaseSponsorAccountInput": {
        "wallet_id": string;
        "account_model": "fixture_erc4337_v0_7_transfer_only";
    };
    "BaseSponsorAccountChange": {
        "expected_revision": number;
        "active": boolean;
    };
    "BaseSponsorAccount": {
        "id": string;
        "organization_id": string;
        "wallet_id": string;
        "binding_id": string;
        "binding_revision": number;
        "account_model": "fixture_erc4337_v0_7_transfer_only";
        "document": string;
        "document_sha256": string;
        "active": boolean;
        "revision": number;
        "created_by": string;
        "updated_by": string;
        "created_at": string;
        "updated_at": string;
    };
    "BaseSponsorAccountDocument": {
        "id": string;
        "organization_id": string;
        "environment": ("local" | "sandbox");
        "wallet_id": string;
        "binding_id": string;
        "binding_revision": number;
        "model": "fixture_erc4337_v0_7_transfer_only";
        "entry_point_reference": "fixture_entrypoint_v0_7";
        "paymaster_reference": "fixture_base_verifying_paymaster";
        "token": "USDC_BASE";
        "call_selector": "a9059cbb";
        "call_value_wei": "0";
        "deployed": false;
        "certified": false;
    };
    "BaseSponsorAccountsResult": (Models["Envelope"] & {
        "accounts": ReadonlyArray<Models["BaseSponsorAccount"]>;
        "limit": 200;
        "certified": false;
        "deployed": false;
        [key: string]: unknown;
    });
    "BaseSponsorAccountResult": (Models["Envelope"] & {
        "account_id": string;
        "replayed": boolean;
        "certified": false;
        "document_sha256"?: string;
        [key: string]: unknown;
    });
    "BaseSponsorAccountChangeResult": (Models["Envelope"] & {
        "account_id": string;
        "active": boolean;
        "revision": number;
        "certified": false;
        [key: string]: unknown;
    });
    "TreasuryChallenge": {
        "protocol": "azums-treasury-fixture-v1";
        "environment": ("local" | "sandbox");
        "organization_id": string;
        "treasury_id": string;
        "wallet_id": string;
        "binding_id": string;
        "binding_revision": number;
        "network_id": ("solana-mainnet" | "base-mainnet");
        "customer_public_key": string;
        "recipient_reference": string;
        "nonce": string;
        "expires_at": number;
    };
    "TreasuryRegister": {
        "wallet_id": string;
    };
    "TreasuryConfirm": {
        "expected_revision": number;
        "customer_signature": string;
    };
    "TreasuryChange": {
        "expected_revision": number;
        "enabled": boolean;
    };
    "TreasuryEmpty": {};
    "TreasuryAttach": {
        "scenario": ("success" | "commit_then_timeout" | "unavailable_before_submit" | "failed" | "pending" | "reorg" | "crash_after_dispatch");
    };
    "FixtureTreasury": {
        "id": string;
        "wallet_id": string;
        "network_id": ("solana-mainnet" | "base-mainnet");
        "recipient_reference": string;
        "challenge": Models["TreasuryChallenge"];
        "challenge_sha256": string;
        "status": ("challenge_pending" | "verified_fixture" | "disabled");
        "revision": number;
        "customer_signature": (string | null);
        "chain_ownership_verified": false;
        "payout_compatible": boolean;
    };
    "SweepRuleInput": {
        "collection_id": string;
        "treasury_id": string;
        "min_confirmed_raw": string;
        "token_residual_raw": string;
        "max_sweep_raw": string;
        "daily_cap_raw": string;
        "max_fee_raw": string;
        "modeled_native_balance_raw": string;
        "native_residual_raw": string;
        "interval_seconds": number;
        "proposal_ttl_seconds": number;
        "mode": "MANUAL_SWEEP_ONLY";
    };
    "SweepRule": {
        "id": string;
        "wallet_id": string;
        "asset_id": ("USDC_SOL" | "USDT_SOL" | "USDC_BASE");
        "asset_version": string;
        "document": string;
        "document_sha256": string;
        "monitoring": boolean;
        "revision": number;
        "auto_execution_enabled": false;
    };
    "SweepAllocation": {
        "event_id": string;
        "payload_sha256": string;
        "amount_raw": string;
    };
    "SweepPlan": {
        "proposal_id": string;
        "rule_id": string;
        "rule_sha256": string;
        "rule_revision": number;
        "treasury_id": string;
        "treasury_revision": number;
        "recipient_reference": string;
        "wallet_id": string;
        "asset_id": ("USDC_SOL" | "USDT_SOL" | "USDC_BASE");
        "asset_version": string;
        "amount_raw": string;
        "max_fee_raw": string;
        "quoted_fee_raw": string;
        "allocations": ReadonlyArray<Models["SweepAllocation"]>;
        "source_available_raw": string;
        "token_residual_raw": string;
        "partial_sweep": boolean;
        "expires_at": number;
        "mode": "MANUAL_SWEEP_ONLY";
        "native_balance_verified": false;
        "actual_sweep_verified": false;
    };
    "SweepProposal": {
        "id": string;
        "rule_id": string;
        "amount_raw": string;
        "state": ("held" | "settled" | "released" | "unknown");
        "payout_id": (string | null);
        "expires_at": number;
        "plan": string;
        "plan_sha256": string;
        "mode": "MANUAL_SWEEP_ONLY";
        "actual_sweep_verified": false;
    };
    "SweepEvent": {
        "id": string;
        "rule_id": string;
        "proposal_id": (string | null);
        "payload": string;
        "payload_sha256": string;
    };
    "TreasuryResult": (Models["Envelope"] & {
        "treasury": Models["FixtureTreasury"];
        [key: string]: unknown;
    });
    "TreasuriesResult": (Models["Envelope"] & {
        "treasuries": ReadonlyArray<Models["FixtureTreasury"]>;
        "limit": 200;
        [key: string]: unknown;
    });
    "SweepRuleResult": (Models["Envelope"] & {
        "rule": Models["SweepRule"];
        [key: string]: unknown;
    });
    "SweepRulesResult": (Models["Envelope"] & {
        "rules": ReadonlyArray<Models["SweepRule"]>;
        "limit": 200;
        [key: string]: unknown;
    });
    "SweepProposalsResult": (Models["Envelope"] & {
        "proposals": ReadonlyArray<Models["SweepProposal"]>;
        "limit": 200;
        [key: string]: unknown;
    });
    "SweepProposalResult": (Models["Envelope"] & {
        "proposal": Models["SweepProposal"];
        [key: string]: unknown;
    });
    "SweepAttachResult": (Models["Envelope"] & {
        "payout_id": string;
        "replayed": boolean;
        [key: string]: unknown;
    });
    "SweepEventsResult": (Models["Envelope"] & {
        "events": ReadonlyArray<Models["SweepEvent"]>;
        "limit": 200;
        [key: string]: unknown;
    });
    "SweepEvaluation": (Models["Envelope"] & {
        "proposal": (Models["SweepProposal"] | null);
        "reason": string;
        "action_required"?: boolean;
        "mode"?: "MANUAL_SWEEP_ONLY";
        [key: string]: unknown;
    });
    "TreasuryCapabilities": (Models["Envelope"] & {
        "mode": "MANUAL_SWEEP_ONLY";
        "automatic_signing": false;
        "automatic_execution": false;
        "proposal_monitoring": true;
        "chain_ownership_verified": false;
        "native_balance_verified": false;
        "actual_sweep_verified": false;
        "delegation_enforced": false;
        "fee_route": "customer_funded_fixture";
        "assets": ["USDC_SOL", "USDT_SOL", "USDC_BASE"];
        [key: string]: unknown;
    });
    "RiskControlInput": {
        "expected_revision": number;
        "enabled": boolean;
        "halted": boolean;
        "max_age_seconds": number;
        "allowed_country_codes": ReadonlyArray<("NG" | "US" | "GB" | "KE" | "GH" | "ZA" | "CA" | "DE" | "FR" | "SG" | "AE")>;
    };
    "RiskControl": {
        "organization_id": string;
        "enabled": boolean;
        "halted": boolean;
        "revision": number;
        "max_age_seconds": number;
        "allowed_country_codes": ReadonlyArray<("NG" | "US" | "GB" | "KE" | "GH" | "ZA" | "CA" | "DE" | "FR" | "SG" | "AE")>;
        "mode": ("monitor_only" | "azums_path_fixture_gated");
        "vendor_connected": false;
        "production_cleared": false;
    };
    "RiskControlResult": {
        "control": Models["RiskControl"];
        "request_id": string;
    };
    "RiskScreenInput": {
        "subject_type": ("merchant" | "signer" | "wallet" | "recipient");
        "subject_ref": string;
        "network_id": ("organization" | "solana-mainnet" | "base-mainnet");
        "scenario": ("low_risk" | "ambiguous" | "sanctions_match" | "high_risk" | "outage" | "timeout" | "malformed");
    };
    "RiskScreenResult": {
        "case_id": string;
        "outcome": ("clear_fixture" | "review" | "blocked" | "unavailable");
        "fixture_only": true;
        "request_id": string;
    };
    "RiskReviewInput": {
        "disposition": ("clear_fixture" | "hold");
        "reason_code": ("fixture_false_positive" | "fixture_hold");
    };
    "RiskReviewResult": {
        "case_id": string;
        "disposition": ("clear_fixture" | "hold");
        "production_cleared": false;
        "request_id": string;
    };
    "RiskCapabilities": {
        "mode": "internal_fixture_only";
        "vendor_connected": false;
        "production_cleared": false;
        "native_signer_enforcement": false;
        "external_data_transfer": false;
        "outage_policy": "hold_no_override";
        "sanctions_override": false;
        "reviewer_must_differ": true;
        "scenarios": ["low_risk", "ambiguous", "sanctions_match", "high_risk", "outage", "timeout", "malformed"];
        "request_id": string;
    };
    "RiskCase": {
        "subject_type": ("merchant" | "signer" | "wallet" | "recipient");
        "subject_ref": string;
        "network_id": ("organization" | "solana-mainnet" | "base-mainnet");
        "scenario": ("low_risk" | "ambiguous" | "sanctions_match" | "high_risk" | "outage" | "timeout" | "malformed");
        "id": string;
        "sequence": number;
        "organization_id": string;
        "environment": ("local" | "sandbox");
        "context": string;
        "outcome": ("clear_fixture" | "review" | "blocked" | "unavailable");
        "evidence": string;
        "evidence_sha256": string;
        "created_by": string;
        "request_id": string;
        "created_at": string;
    };
    "RiskReview": {
        "id": string;
        "organization_id": string;
        "case_id": string;
        "disposition": ("clear_fixture" | "hold");
        "reason_code": ("fixture_false_positive" | "fixture_hold");
        "reviewed_by": string;
        "request_id": string;
        "created_at": string;
    };
    "RiskAuthorization": {
        "id": string;
        "organization_id": string;
        "payout_id": string;
        "template_sha256": string;
        "snapshot": string;
        "snapshot_sha256": string;
        "created_at": string;
    };
    "RiskCases": {
        "cases": ReadonlyArray<Models["RiskCase"]>;
        "limit": 200;
        "fixture_only": true;
        "request_id": string;
    };
    "RiskReviews": {
        "reviews": ReadonlyArray<Models["RiskReview"]>;
        "limit": 200;
        "fixture_only": true;
        "request_id": string;
    };
    "RiskAuthorizations": {
        "authorizations": ReadonlyArray<Models["RiskAuthorization"]>;
        "limit": 200;
        "fixture_only": true;
        "request_id": string;
    };
    "RiskEvidence": {
        "provider": "azums_internal_risk_dataset_v1";
        "fixture_only": true;
        "vendor_verified": false;
        "request": {
            "subject_sha256": string;
            "subject_type": ("merchant" | "signer" | "wallet" | "recipient");
            "network_id": ("organization" | "solana-mainnet" | "base-mainnet");
        };
        "scenario": ("low_risk" | "ambiguous" | "sanctions_match" | "high_risk" | "outage" | "timeout" | "malformed");
        "outcome": ("clear_fixture" | "review" | "blocked" | "unavailable");
        "source_ref": string;
    };
    "RiskSnapshot": {
        "control_revision": number;
        "cases": ReadonlyArray<{
            "case_id": string;
            "review_id": (string | null);
        }>;
    };
    "CctpQuoteInput": {
        "source_wallet_id": string;
        "destination_wallet_id": string;
        "asset": "USDC";
        "amount_raw": string;
        "max_protocol_fee_raw": string;
        "destination_fee_ceiling_raw": string;
        "mode": "standard";
        "valid_for_seconds": number;
    };
    "CctpQuote": {
        "protocol": "azums-cctp-v2-fixture-v1";
        "register_version": "circle-cctp-v2-reference-2026-11-16";
        "environment": ("local" | "sandbox");
        "organization_id": string;
        "source_wallet_id": string;
        "destination_wallet_id": string;
        "source_binding_id": string;
        "source_binding_revision": number;
        "destination_binding_id": string;
        "destination_binding_revision": number;
        "destination_customer_public_key": string;
        "source_network_id": ("solana-mainnet" | "base-mainnet");
        "destination_network_id": ("solana-mainnet" | "base-mainnet");
        "source_domain": (5 | 6);
        "destination_domain": (5 | 6);
        "source_asset_id": ("USDC_SOL" | "USDC_BASE");
        "source_asset_version": string;
        "destination_asset_id": ("USDC_SOL" | "USDC_BASE");
        "destination_asset_version": string;
        "recipient_reference": string;
        "amount_raw": string;
        "protocol_fee_raw": "0";
        "max_protocol_fee_raw": string;
        "expected_received_raw": string;
        "source_fee_unit": ("lamports" | "wei");
        "source_native_fee_raw": string;
        "destination_fee_unit": ("lamports" | "wei");
        "destination_fee_ceiling_raw": string;
        "expires_at": number;
        "mode": "standard_fixture_only";
        "forwarder": "unsupported";
        "native_fee_quote_verified": false;
        "actual_protocol_fee_verified": false;
    };
    "CctpQuoteResult": {
        "quote_id": string;
        "quote": Models["CctpQuote"];
        "document": string;
        "document_sha256": string;
        "fixture_only": true;
        "request_id": string;
    };
    "CctpBurnBinding": {
        "protocol": "azums-cctp-v2-fixture-v1";
        "transfer_id": string;
        "quote_id": string;
        "quote_sha256": string;
        "quote_expires_at": number;
        "control_revision": number;
        "destination_wallet_id": string;
        "destination_binding_id": string;
        "destination_binding_revision": number;
        "destination_customer_public_key": string;
        "destination_network_id": ("solana-mainnet" | "base-mainnet");
        "destination_asset_id": ("USDC_SOL" | "USDC_BASE");
        "destination_asset_version": string;
        "source_domain": (5 | 6);
        "destination_domain": (5 | 6);
        "mint_recipient": string;
        "protocol_fee_raw": "0";
        "max_protocol_fee_raw": string;
        "expected_received_raw": string;
        "destination_fee_unit": ("lamports" | "wei");
        "destination_fee_ceiling_raw": string;
        "source_risk_sha256": string;
        "destination_risk_sha256": string;
    };
    "CctpMessage": {
        "protocol": "azums-cctp-v2-fixture-v1";
        "environment": ("local" | "sandbox");
        "organization_id": string;
        "transfer_id": string;
        "source_payout_id": string;
        "burn_identity": string;
        "source_domain": (5 | 6);
        "destination_domain": (5 | 6);
        "nonce": string;
        "recipient_reference": string;
        "amount_raw": string;
        "fee_raw": "0";
        "mint_amount_raw": string;
        "source_envelope_sha256": string;
        "quote_sha256": string;
        "min_finality_threshold": 2000;
    };
    "CctpAttestation": {
        "message": Models["CctpMessage"];
        "provider_signature": string;
    };
    "CctpMintTemplate": {
        "protocol": "azums-cctp-v2-fixture-v1";
        "environment": ("local" | "sandbox");
        "organization_id": string;
        "transfer_id": string;
        "source_payout_id": string;
        "approval_id": string;
        "message_sha256": string;
        "nonce": string;
        "destination_domain": (5 | 6);
        "wallet_id": string;
        "binding_id": string;
        "binding_revision": number;
        "customer_public_key": string;
        "recipient_reference": string;
        "amount_raw": string;
        "native_fee_unit": ("lamports" | "wei");
        "max_fee_raw": string;
        "control_revision": number;
        "financial_control_revision": number;
        "source_risk_sha256": string;
        "destination_risk_sha256": string;
        "expires_at": number;
    };
    "CctpMintProof": {
        "template": Models["CctpMintTemplate"];
        "customer_signature": string;
    };
    "CctpMintFact": {
        "protocol": "azums-cctp-v2-fixture-v1";
        "environment": ("local" | "sandbox");
        "organization_id": string;
        "transfer_id": string;
        "source_payout_id": string;
        "mint_identity": string;
        "nonce": string;
        "destination_domain": (5 | 6);
        "recipient_reference": string;
        "amount_raw": string;
        "native_fee_unit": ("lamports" | "wei");
        "native_fee_raw": string;
        "state": ("pending_fixture" | "failed_fixture" | "finalized_fixture");
        "native_mint_verified": false;
    };
    "CctpTransfer": {
        "id": string;
        "organization_id": string;
        "environment": ("local" | "sandbox");
        "quote_id": string;
        "merchant_reference": string;
        "idempotency_hash": string;
        "input_digest": string;
        "source_payout_id": string;
        "scenario": ("success" | "source_commit_then_timeout" | "source_pending" | "source_failed" | "attestation_delayed" | "attestation_missing" | "attestation_malformed" | "attestation_wrong_context" | "mint_pending" | "mint_failed" | "mint_commit_then_timeout" | "mint_unavailable_before_submit" | "crash_after_mint_dispatch");
        "revision": number;
        "phase": ("SOURCE_BURN_PENDING" | "ATTESTATION_PENDING" | "DESTINATION_MINT_PENDING" | "MINT_DISPATCHING" | "IN_TRANSIT" | "DESTINATION_VERIFIED" | "CANCELLED");
        "result_code": string;
        "attestation": (string | null);
        "attestation_sha256": (string | null);
        "mint_approval": (string | null);
        "mint_proof": (string | null);
        "mint_approved_by": (string | null);
        "mint_dispatches": number;
        "mint_identity": (string | null);
        "mint_evidence": (string | null);
        "mint_evidence_sha256": (string | null);
        "lookup_requested": boolean;
        "created_by": string;
        "created_at": string;
        "status": ("SOURCE_BURN_PENDING" | "IN_TRANSIT" | "DESTINATION_VERIFIED_FIXTURE" | "CANCELLED");
        "source": Models["Payout"];
        "quote": Models["CctpQuote"];
        "fixture_only": true;
        "native_burn_verified": false;
        "circle_attestation_verified": false;
        "native_mint_verified": false;
        "production_enabled": false;
        "financial_credit_created": false;
    };
    "CctpTransferResult": {
        "transfer": Models["CctpTransfer"];
        "replayed"?: boolean;
        "request_id": string;
    };
    "CctpTransfersResult": {
        "transfers": ReadonlyArray<Models["CctpTransfer"]>;
        "limit": 200;
        "request_id": string;
    };
    "CctpEvent": {
        "id": string;
        "organization_id": string;
        "transfer_id": string;
        "revision": number;
        "payload": string;
        "payload_sha256": string;
        "created_at": string;
    };
    "CctpEventsResult": {
        "events": ReadonlyArray<Models["CctpEvent"]>;
        "limit": 200;
        "request_id": string;
    };
    "CctpControlInput": {
        "expected_revision": number;
        "paused": boolean;
    };
    "CctpControlResult": {
        "control": {
            "paused": boolean;
            "revision": number;
            "production_enabled": false;
        };
        "request_id": string;
    };
    "CctpCreateInput": {
        "quote_id": string;
        "merchant_reference": string;
        "scenario": ("success" | "source_commit_then_timeout" | "source_pending" | "source_failed" | "attestation_delayed" | "attestation_missing" | "attestation_malformed" | "attestation_wrong_context" | "mint_pending" | "mint_failed" | "mint_commit_then_timeout" | "mint_unavailable_before_submit" | "crash_after_mint_dispatch");
    };
    "CctpMintApproveInput": {
        "expected_revision": number;
        "ttl_seconds": number;
    };
    "CctpMintApproveResult": {
        "template": Models["CctpMintTemplate"];
        "transfer": Models["CctpTransfer"];
        "request_id": string;
    };
    "CctpLookupResult": {
        "transfer_id": string;
        "lookup": "original identities only; never a source reburn";
        "request_id": string;
    };
    "CctpCapabilities": {
        "protocol": "azums-cctp-v2-fixture-v1";
        "reference_register": "circle-cctp-v2-reference-2026-11-16";
        "routes": [[5, 6], [6, 5]];
        "asset": "USDC";
        "mode": "standard_fixture_only";
        "physical_network": "none";
        "fast_transfer": false;
        "forwarder": false;
        "source_sponsorship": false;
        "destination_customer_approval_required": true;
        "circle_connected": false;
        "native_transaction_encoding": false;
        "native_burn_verified": false;
        "native_mint_verified": false;
        "production_enabled": false;
        "request_id": string;
    };
    "OutcomeCreate": {
        "merchant_reference": string;
        "kind": ("order" | "invoice" | "payout_obligation");
        "direction": ("incoming" | "outgoing");
        "asset_id": ("USDC_SOL" | "USDT_SOL" | "USDC_BASE");
        "asset_version": string;
        "destination_reference": string;
        "amount_raw": string;
        "deadline_epoch": number;
        "partial_policy": ("require_full" | "accept_partial");
        "overpayment_policy": ("review" | "accept");
        "late_policy": ("review" | "accept");
        "require_ledger_ack": boolean;
        "checkout_order_id"?: (string | null);
    };
    "OutcomeAllocationInput": {
        "source_kind": ("collection_movement" | "payout");
        "source_id": string;
        "amount_raw": string;
    };
    "OutcomeAllocate": {
        "allocations": ReadonlyArray<Models["OutcomeAllocationInput"]>;
    };
    "OutcomeAcknowledge": {
        "expected_assertion_revision": number;
        "assessment_revision": number;
        "assessment_sha256": string;
        "status": ("accepted" | "rejected");
        "ledger_reference": string;
        "statement": string;
    };
    "OutcomeDisputeInput": {
        "expected_revision": number;
        "reason": string;
    };
    "OutcomeResolveInput": {
        "expected_revision": number;
        "resolution": string;
    };
    "OutcomeSummary": {
        "chain_state": ("UNKNOWN_OR_CONFLICT_FIXTURE" | "PENDING_FINALITY_FIXTURE" | "FINALIZED_FIXTURE" | "FAILED_FIXTURE" | "NO_FINALIZED_EVIDENCE");
        "matching_state": ("MISMATCH_REVIEW" | "LATE_PAYMENT_REVIEW" | "OVERPAID" | "EXACT" | "PARTIAL" | "UNMATCHED");
        "ledger_state": ("MISSING" | "STALE_CUSTOMER_ASSERTION" | "ACKNOWLEDGED_CUSTOMER_ASSERTION" | "REJECTED_CUSTOMER_ASSERTION");
        "business_state": ("DISPUTED" | "REVIEW_REQUIRED" | "DEADLINE_PASSED_UNFULFILLED" | "PENDING_CHAIN_OR_AMOUNT" | "PENDING_LEDGER_ACK" | "PARTIALLY_FULFILLED_FIXTURE" | "FULFILLED_FIXTURE");
        "finalized_raw": string;
        "pending_raw": string;
        "late_raw": string;
        "remaining_raw": string;
        "overpaid_raw": string;
        "mismatches": number;
        "source_holds": number;
        "disputed": boolean;
        "native_chain_verified": false;
        "independent_chain_proof": false;
        "actual_invoice_settled": false;
        "financial_credit_created": false;
        "customer_assertion_id": (string | null);
        "assertion_revision": number;
    };
    "OutcomeSource": {
        "kind": ("collection_movement" | "payout");
        "id": string;
        "network_id": string;
        "asset_id": string;
        "asset_version": string;
        "destination_reference": string;
        "amount_raw": string;
        "state": ("finalized" | "hold" | "failed" | "pending");
        "first_retained_epoch": number;
        "source_revision": string;
        "reference": {
            [key: string]: unknown;
        };
        "provenance": ("azums_elapsed_clock_payout_fixture" | "azums_rpc_shaped_collection_fixture");
        "native_chain_verified": false;
        "independent_chain_proof": false;
    };
    "OutcomeFact": {
        "allocation_id": string;
        "amount_raw": string;
        "classification": ("wrong_direction" | "wrong_asset_or_network" | "wrong_recipient" | "wrong_checkout_collection" | "source_hold" | "failed" | "pending" | "late" | "finalized" | "source_capacity_conflict");
        "source": Models["OutcomeSource"];
    };
    "OutcomeAssessment": {
        "facts": ReadonlyArray<Models["OutcomeFact"]>;
        "provenance": "retained_internal_fixtures";
        "native_chain_verified": false;
        "independent_chain_proof": false;
        "deadline_epoch": number;
    };
    "OutcomeObligation": {
        "merchant_reference": string;
        "kind": ("order" | "invoice" | "payout_obligation");
        "direction": ("incoming" | "outgoing");
        "asset_id": ("USDC_SOL" | "USDT_SOL" | "USDC_BASE");
        "asset_version": string;
        "destination_reference": string;
        "amount_raw": string;
        "deadline_epoch": number;
        "partial_policy": ("require_full" | "accept_partial");
        "overpayment_policy": ("review" | "accept");
        "late_policy": ("review" | "accept");
        "require_ledger_ack": boolean;
        "checkout_order_id": (string | null);
        "id": string;
        "organization_id": string;
        "environment": ("local" | "sandbox");
        "network_id": string;
        "created_by": string;
        "actor_key_id": (string | null);
        "request_id": string;
        "created_at": string;
        "revision": number;
        "assessment_revision": number;
        "assessment_sha256": string;
        "assessment": Models["OutcomeAssessment"];
        "summary": Models["OutcomeSummary"];
        "fixture_only": true;
        "production_enabled": false;
    };
    "OutcomeObligationResult": {
        "request_id": string;
        "obligation": Models["OutcomeObligation"];
        "replayed"?: boolean;
        "dispute_id"?: string;
    };
    "OutcomeListItem": {
        "id": string;
        "merchant_reference": string;
        "kind": string;
        "asset_id": string;
        "amount_raw": string;
        "requires_current_evaluation": true;
    };
    "OutcomeListResult": {
        "request_id": string;
        "obligations": ReadonlyArray<Models["OutcomeListItem"]>;
        "limit": 100;
    };
    "OutcomeAllocation": {
        "id": string;
        "organization_id": string;
        "obligation_id": string;
        "source_kind": ("collection_movement" | "payout");
        "source_id": string;
        "amount_raw": string;
        "source_snapshot": string;
        "source_snapshot_sha256": string;
        "created_by": string;
        "actor_key_id": (string | null);
        "request_id": string;
        "created_at": string;
    };
    "OutcomeAssertion": {
        "id": string;
        "organization_id": string;
        "obligation_id": string;
        "assertion_revision": number;
        "assessment_revision": number;
        "assessment_sha256": string;
        "status": ("accepted" | "rejected");
        "ledger_reference": string;
        "statement": string;
        "created_by": string;
        "request_id": string;
        "created_at": string;
        "provenance": "authenticated_customer_assertion";
        "independent_chain_proof": false;
        "verified_erp_delivery": false;
    };
    "OutcomeDispute": {
        "id": string;
        "organization_id": string;
        "obligation_id": string;
        "reason": string;
        "opened_by": string;
        "request_id": string;
        "opened_at": string;
        "revision": number;
        "status": ("open" | "resolved");
        "resolution": (string | null);
        "resolved_by": (string | null);
        "resolved_at": (string | null);
    };
    "OutcomeEvent": {
        "id": string;
        "organization_id": string;
        "obligation_id": string;
        "revision": number;
        "event_type": string;
        "payload": string;
        "payload_sha256": string;
        "created_at": string;
    };
    "OutcomeAllocationsResult": {
        "request_id": string;
        "allocations": ReadonlyArray<Models["OutcomeAllocation"]>;
        "limit": 1000;
    };
    "OutcomeAcknowledgementsResult": {
        "request_id": string;
        "acknowledgements": ReadonlyArray<Models["OutcomeAssertion"]>;
        "limit": 1000;
    };
    "OutcomeDisputesResult": {
        "request_id": string;
        "disputes": ReadonlyArray<Models["OutcomeDispute"]>;
        "limit": 1000;
    };
    "OutcomeEventsResult": {
        "request_id": string;
        "events": ReadonlyArray<Models["OutcomeEvent"]>;
        "limit": 1000;
    };
    "OutcomeCapabilities": {
        "request_id": string;
        "mode": "retained_fixture_outcomes";
        "source_kinds": ReadonlyArray<string>;
        "allocation_limit": 200;
        "allocation_batch_limit": 20;
        "customer_assertions_are_chain_proof": false;
        "native_chain_verified": false;
        "actual_invoice_settled": false;
        "receipt_signing_enabled": true;
        "billing_enabled": false;
        "production_enabled": false;
    };
    "Empty": {};
    "EvidenceCreate": {
        "expected_revision": number;
        "scenario"?: ("success" | "issuer_unavailable" | "commit_then_timeout" | "crash_after_dispatch");
    };
    "EvidenceStatement": {
        "protocol": "azums-outcome-receipt-v1";
        "receipt_id": string;
        "organization_id": string;
        "environment": ("local" | "sandbox");
        "obligation_id": string;
        "outcome_revision": number;
        "assessment_revision": number;
        "assessment_sha256": string;
        "summary_sha256": string;
        "bundle_sha256": string;
        "reconciliation_sha256": string;
        "issued_at_epoch": number;
        "issuer_key_id": string;
        "as_of_only": true;
        "native_chain_verified": false;
        "actual_erp_delivery_verified": false;
        "actual_invoice_settled": false;
        "financial_credit_created": false;
    };
    "EvidenceSigned": {
        "statement": Models["EvidenceStatement"];
        "statement_document": string;
        "issuer_public_key": string;
        "signature_algorithm": "Ed25519";
        "signature": string;
    };
    "EvidenceFact": {
        "ordinal": number;
        "source": ("customer_ledger" | "azums_outcome_projection" | "azums_payout_fixture" | "azums_rpc_fixture" | "azums_treasury_fixture" | "azums_risk_fixture");
        "source_reference": string;
        "claim_type": string;
        "trust_level": ("AUTHENTICATED_CUSTOMER_ASSERTION" | "AZUMS_LOCAL_PROJECTION" | "INTERNAL_SIMULATION");
        "verifier_version": "azums-evidence-fixture-v1";
        "observed_at_epoch": number;
        "observed_at_kind": "azums_snapshot_capture";
        "document": string;
        "document_sha256": string;
        "independent_verification": false;
    };
    "EvidenceBundle": {
        "protocol": "azums-evidence-bundle-v1";
        "environment": ("local" | "sandbox");
        "organization_id": string;
        "obligation": Models["OutcomeObligation"];
        "facts": ReadonlyArray<Models["EvidenceFact"]>;
    };
    "EvidenceReceipt": {
        "id": string;
        "environment": ("local" | "sandbox");
        "obligation_id": string;
        "state": ("PENDING" | "DISPATCHING" | "ISSUED" | "UNKNOWN" | "BLOCKED_AUTHORITY");
        "result_code": string;
        "revision": number;
        "dispatches": number;
        "statement": Models["EvidenceStatement"];
        "issuer_public_key": string;
        "signed_receipt": (Models["EvidenceSigned"] | null);
        "currentness": ("CURRENT_OUTCOME_PROJECTION" | "STALE_OUTCOME_PROJECTION");
        "current_outcome_revision": number;
        "currentness_scope": "M26 projection comparison only; not native/ERP verification";
        "as_of_only": true;
        "native_chain_verified": false;
        "actual_invoice_settled": false;
    };
    "EvidenceExport": {
        "id": string;
        "environment": ("local" | "sandbox");
        "obligation_id": string;
        "state": ("PENDING" | "DISPATCHING" | "ISSUED" | "UNKNOWN" | "BLOCKED_AUTHORITY");
        "result_code": string;
        "revision": number;
        "dispatches": number;
        "statement": Models["EvidenceStatement"];
        "issuer_public_key": string;
        "signed_receipt": (Models["EvidenceSigned"] | null);
        "currentness": ("CURRENT_OUTCOME_PROJECTION" | "STALE_OUTCOME_PROJECTION");
        "current_outcome_revision": number;
        "currentness_scope": "M26 projection comparison only; not native/ERP verification";
        "as_of_only": true;
        "native_chain_verified": false;
        "actual_invoice_settled": false;
        "bundle_document": string;
        "reconciliation_document": string;
        "csv_format": string;
    };
    "EvidenceCreateResult": {
        "request_id": string;
        "receipt": Models["EvidenceReceipt"];
        "replayed": boolean;
    };
    "EvidenceReceiptResult": {
        "request_id": string;
        "receipt": (Models["EvidenceReceipt"] | Models["EvidenceExport"]);
    };
    "EvidenceCapabilities": {
        "request_id": string;
        "protocol": "azums-outcome-receipt-v1";
        "algorithm": "Ed25519";
        "max_bundle_bytes": 1048576;
        "issuer_signature_means": "Azums issued this as-of statement";
        "external_trust_anchor_required": true;
        "native_chain_verified": false;
        "actual_erp_delivery_verified": false;
        "financial_credit_created": false;
        "billing_enabled": false;
        "production_enabled": false;
    };
    "EvidenceIssuerKey": {
        "request_id": string;
        "issuer_public_key": string;
        "issuer_key_id": string;
        "environment": ("local" | "sandbox");
        "purpose": "azums-outcome-receipt-v1";
        "source": "configured_local_Azums_receipt_issuer";
        "production_key_certified": false;
    };
    "EvidenceReceiptMetadata": {
        "id": string;
        "obligation_id": string;
        "state": ("PENDING" | "DISPATCHING" | "ISSUED" | "UNKNOWN" | "BLOCKED_AUTHORITY");
        "outcome_revision": number;
        "issuer_key_id": string;
        "created_at": string;
    };
    "EvidenceReceiptList": {
        "request_id": string;
        "receipts": ReadonlyArray<Models["EvidenceReceiptMetadata"]>;
        "limit": (200 | 201);
    };
    "EvidenceFactRow": {
        "ordinal": number;
        "source": ("customer_ledger" | "azums_outcome_projection" | "azums_payout_fixture" | "azums_rpc_fixture" | "azums_treasury_fixture" | "azums_risk_fixture");
        "source_reference": string;
        "claim_type": string;
        "trust_level": ("AUTHENTICATED_CUSTOMER_ASSERTION" | "AZUMS_LOCAL_PROJECTION" | "INTERNAL_SIMULATION");
        "verifier_version": "azums-evidence-fixture-v1";
        "observed_at_epoch": number;
        "observed_at_kind": "azums_snapshot_capture";
        "document": string;
        "document_sha256": string;
        "independent_verification": false;
        "organization_id": string;
        "receipt_id": string;
    };
    "EvidenceEventRow": {
        "id": string;
        "organization_id": string;
        "receipt_id": string;
        "revision": number;
        "payload": string;
        "payload_sha256": string;
        "created_at": string;
    };
    "EvidenceFactsResult": {
        "request_id": string;
        "facts": ReadonlyArray<Models["EvidenceFactRow"]>;
        "events": ReadonlyArray<Models["EvidenceEventRow"]>;
        "immutable": true;
    };
    "EvidenceUnsignedResult": {
        "request_id": string;
        "bundle_document": string;
        "bundle_sha256": string;
        "signed": false;
        "native_chain_verified": false;
    };
    "EvidenceReconcileResult": {
        "request_id": string;
        "receipt_id": string;
        "lookup_only": true;
    };
    "RecoveryCreate": {
        "subject_kind": ("payout" | "sweep" | "cctp" | "receipt" | "webhook" | "solana_stream" | "base_stream" | "obligation");
        "subject_id": string;
        "reason": string;
    };
    "RecoveryAction": {
        "expected_revision": number;
        "action": ("refresh" | "note" | "assign" | "escalate" | "resolve" | "lookup" | "replay");
        "note": string;
        "assigned_to"?: (string | null);
    };
    "RecoveryObservation": {
        "subject_kind": ("payout" | "sweep" | "cctp" | "receipt" | "webhook" | "solana_stream" | "base_stream" | "obligation");
        "subject_id": string;
        "environment": ("local" | "sandbox");
        "state": string;
        "classification": ("AUTHORITATIVE_LOCAL_FIXTURE_RESULT" | "UNKNOWN_OR_IN_TRANSIT" | "ACTION_REQUIRED_OR_PENDING");
        "can_resolve": boolean;
        "lookup_allowed": boolean;
        "replay_allowed": boolean;
        "evidence_links": ReadonlyArray<string>;
        "source": {
            [key: string]: unknown;
        };
        "trust_level": "INTERNAL_SIMULATION_OR_CUSTOMER_ASSERTION";
        "case_changes_financial_truth": false;
        "native_chain_verified": false;
        "actual_erp_delivery_verified": false;
        "actual_invoice_settled": false;
        "production_enabled": false;
    };
    "RecoveryCase": {
        "id": string;
        "environment": ("local" | "sandbox");
        "subject_kind": ("payout" | "sweep" | "cctp" | "receipt" | "webhook" | "solana_stream" | "base_stream" | "obligation");
        "subject_id": string;
        "reason": string;
        "created_by": string;
        "assigned_to": string;
        "state": ("OPEN" | "ESCALATED" | "RESOLVED_FIXTURE");
        "revision": number;
        "initial_snapshot": Models["RecoveryObservation"];
        "initial_sha256": string;
        "latest_snapshot": Models["RecoveryObservation"];
        "latest_sha256": string;
        "resolution": (string | null);
        "requires_current_observation": true;
        "case_changes_financial_truth": false;
    };
    "RecoveryDetail": {
        "id": string;
        "environment": ("local" | "sandbox");
        "subject_kind": ("payout" | "sweep" | "cctp" | "receipt" | "webhook" | "solana_stream" | "base_stream" | "obligation");
        "subject_id": string;
        "reason": string;
        "created_by": string;
        "assigned_to": string;
        "state": ("OPEN" | "ESCALATED" | "RESOLVED_FIXTURE");
        "revision": number;
        "initial_snapshot": Models["RecoveryObservation"];
        "initial_sha256": string;
        "latest_snapshot": Models["RecoveryObservation"];
        "latest_sha256": string;
        "resolution": (string | null);
        "requires_current_observation": true;
        "case_changes_financial_truth": false;
        "current_observation": Models["RecoveryObservation"];
        "snapshot_changed": boolean;
        "resolution_currentness": ("SOURCE_CHANGED_NEW_CASE_REQUIRED" | "RECORDED_SNAPSHOT_ONLY");
    };
    "RecoveryCaseMetadata": {
        "id": string;
        "subject_kind": ("payout" | "sweep" | "cctp" | "receipt" | "webhook" | "solana_stream" | "base_stream" | "obligation");
        "subject_id": string;
        "state": ("OPEN" | "ESCALATED" | "RESOLVED_FIXTURE");
        "revision": number;
        "assigned_to": string;
        "reason": string;
    };
    "RecoveryCreateResult": {
        "request_id": string;
        "case": Models["RecoveryCase"];
        "replayed": boolean;
    };
    "RecoveryDetailResult": {
        "request_id": string;
        "case": Models["RecoveryDetail"];
    };
    "RecoveryActionResult": {
        "request_id": string;
        "case": Models["RecoveryCase"];
        "source_action": ("refresh" | "note" | "assign" | "escalate" | "resolve" | "lookup" | "replay");
        "case_changes_financial_truth": false;
    };
    "RecoveryListResult": {
        "request_id": string;
        "cases": ReadonlyArray<Models["RecoveryCaseMetadata"]>;
        "limit": 200;
        "requires_current_observation": true;
    };
    "RecoveryEvent": {
        "revision": number;
        "event_type": ("opened" | "refresh" | "note" | "assign" | "escalate" | "resolve" | "lookup" | "replay");
        "actor_id": string;
        "payload": string;
        "payload_sha256": string;
    };
    "RecoveryEventsResult": {
        "request_id": string;
        "events": ReadonlyArray<Models["RecoveryEvent"]>;
        "immutable": true;
    };
    "RecoveryCapabilities": {
        "request_id": string;
        "mode": "local_recovery_cases";
        "subject_kinds": ReadonlyArray<("payout" | "sweep" | "cctp" | "receipt" | "webhook" | "solana_stream" | "base_stream" | "obligation")>;
        "human_changes_only": true;
        "original_identity_lookup_only": true;
        "case_changes_financial_truth": false;
        "automatic_resubmission": false;
        "native_chain_verified": false;
        "actual_erp_delivery_verified": false;
        "production_enabled": false;
    };
    "BillingPolicy": {
        "price_version": ("sandbox_free_v1" | "fixture_standard_v1" | "fixture_standard_v2");
        "tax_version": ("fixture_tax_zero_v1" | "fixture_tax_750_v1");
        "base_minor": string;
        "quota": number;
        "allowance": number;
        "discount_bps": number;
        "tax_bps": number;
        "rates": {
            "wallet": string;
            "destination": string;
            "deposit": string;
            "checkout": string;
            "payout": string;
            "sweep": string;
            "sponsorship": string;
            "crosschain": string;
            "evidence": string;
        };
        "currency": "USD";
        "commercial_approval": false;
    };
    "BillingCapabilities": {
        "mode": "fixture_infrastructure_billing";
        "currency": "USD";
        "currency_exponent": 2;
        "canonical_product_meters": ReadonlyArray<("wallet" | "destination" | "deposit" | "checkout" | "payout" | "sweep" | "sponsorship" | "crosschain" | "evidence")>;
        "authenticated_fixture_psp": true;
        "production_invoices": false;
        "actual_provider_connected": false;
        "customer_principal_used": false;
        "finance_approved": false;
        "recovery_and_exports_during_delinquency": true;
        "request_id": string;
    };
    "BillingCatalog": {
        "catalog_version": "fixture-billing-v1";
        "plans": ReadonlyArray<Models["BillingPolicy"]>;
        "tax_versions": ReadonlyArray<("fixture_tax_zero_v1" | "fixture_tax_750_v1")>;
        "commercial_prices_approved": false;
        "allowance_policy": string;
        "pass_through_policy": string;
        "request_id": string;
    };
    "BillingSubscription": {
        "subscription_id": string;
        "revision": number;
        "policy": Models["BillingPolicy"];
        "month_start_ms": number;
        "admitted_new_intents": number;
        "dunning_state": ("ACTIVE" | "GRACE" | "OVERDUE");
        "production_eligible": false;
        "request_id": string;
    };
    "BillingChange": {
        "expected_revision": number;
        "price_version": ("sandbox_free_v1" | "fixture_standard_v1" | "fixture_standard_v2");
        "tax_version": ("fixture_tax_zero_v1" | "fixture_tax_750_v1");
    };
    "BillingClose": {
        "expected_revision": number;
        "month_start_ms"?: (number | null);
    };
    "BillingCredit": {
        "expected_revision": number;
        "amount_minor": string;
        "tax_minor": string;
        "reason": string;
    };
    "BillingDispute": {
        "expected_revision": number;
        "reason": string;
        "resolved": boolean;
    };
    "BillingCollection": {
        "expected_revision": number;
        "scenario": ("success" | "declined" | "commit_then_timeout" | "absent" | "callback_lost" | "pending" | "crash_after_dispatch");
    };
    "BillingEmpty": {};
    "BillingReplay": {
        "usage_event_id": string;
        "replay_count": number;
    };
    "BillingProration": {
        "start_ms": number;
        "end_ms": number;
        "month_duration_ms": number;
        "duration_ms": number;
        "segments": ReadonlyArray<{
            "subscription_id": string;
            "start_ms": number;
            "end_ms": number;
        }>;
    };
    "BillingSubscriptionLine": {
        "subscription_id": string;
        "source_kind": string;
        "source_id": string;
        "price_version": ("sandbox_free_v1" | "fixture_standard_v1" | "fixture_standard_v2");
        "tax_version": ("fixture_tax_zero_v1" | "fixture_tax_750_v1");
        "quantity": "1";
        "unit_minor": string;
        "gross_minor": string;
        "discount_minor": string;
        "tax_minor": string;
        "total_minor": string;
        "policy": Models["BillingPolicy"];
        "kind": "subscription";
        "proration": Models["BillingProration"];
    };
    "BillingUsageLine": {
        "subscription_id": string;
        "source_kind": string;
        "source_id": string;
        "price_version": ("sandbox_free_v1" | "fixture_standard_v1" | "fixture_standard_v2");
        "tax_version": ("fixture_tax_zero_v1" | "fixture_tax_750_v1");
        "quantity": "1";
        "unit_minor": string;
        "gross_minor": string;
        "discount_minor": string;
        "tax_minor": string;
        "total_minor": string;
        "policy": Models["BillingPolicy"];
        "kind": "usage";
        "usage_event_id": string;
        "usage_sha256": string;
        "meter": ("wallet" | "destination" | "deposit" | "checkout" | "payout" | "sweep" | "sponsorship" | "crosschain" | "evidence");
        "source": {
            [key: string]: unknown;
        };
        "included_quantity": (0 | 1);
    };
    "BillingPreviewDocument": {
        "protocol": "azums-fixture-invoice-v1";
        "environment": ("local" | "sandbox");
        "organization_id": string;
        "currency": "USD";
        "currency_exponent": 2;
        "month_start_ms": number;
        "month_end_ms": number;
        "as_of_ms": number;
        "lines": ReadonlyArray<(Models["BillingSubscriptionLine"] | Models["BillingUsageLine"])>;
        "gross_minor": string;
        "discount_minor": string;
        "tax_minor": string;
        "total_minor": string;
        "pass_through_minor": "0";
        "network_cost_conversion": "NOT_APPROVED";
        "pricing_status": "ILLUSTRATIVE_FIXTURE_ONLY";
        "production_invoice": false;
        "customer_principal_used": false;
        "finance_approved": false;
    };
    "BillingInvoiceDocument": {
        "protocol": "azums-fixture-invoice-v1";
        "environment": ("local" | "sandbox");
        "organization_id": string;
        "currency": "USD";
        "currency_exponent": 2;
        "month_start_ms": number;
        "month_end_ms": number;
        "as_of_ms": number;
        "lines": ReadonlyArray<(Models["BillingSubscriptionLine"] | Models["BillingUsageLine"])>;
        "gross_minor": string;
        "discount_minor": string;
        "tax_minor": string;
        "total_minor": string;
        "pass_through_minor": "0";
        "network_cost_conversion": "NOT_APPROVED";
        "pricing_status": "ILLUSTRATIVE_FIXTURE_ONLY";
        "production_invoice": false;
        "customer_principal_used": false;
        "finance_approved": false;
        "invoice_id": string;
    };
    "BillingPreviewResult": {
        "preview": Models["BillingPreviewDocument"];
        "request_id": string;
    };
    "BillingUsageDocument": {
        "meter": ("wallet" | "destination" | "deposit" | "checkout" | "payout" | "sweep" | "sponsorship" | "crosschain" | "evidence");
        "source_kind": string;
        "source_id": string;
        "source_at_ms": number;
        "month_start_ms": number;
        "subscription_id": string;
        "quantity": 1;
        "included_quantity": (0 | 1);
        "unit_minor": string;
        "policy": Models["BillingPolicy"];
        "source": {
            [key: string]: unknown;
        };
        "source_provenance": "INTERNAL_SIMULATION";
        "actual_operation_verified": false;
        "customer_principal_used": false;
    };
    "BillingCostDocument": {
        "source_kind": string;
        "source_id": string;
        "payout_id": string;
        "unit": ("lamports" | "wei");
        "modeled_cost_raw": string;
        "actual_native_cost_verified": false;
        "invoice_pass_through_minor": "0";
        "conversion_approved": false;
    };
    "BillingCreditDocument": {
        "id": string;
        "invoice_id": string;
        "invoice_sha256": string;
        "amount_minor": string;
        "tax_minor": string;
        "currency": "USD";
        "reason": string;
        "actor_id": string;
        "customer_principal_refunded": false;
        "production_credit": false;
    };
    "BillingInvoice": {
        "id": string;
        "state": ("OPEN_FIXTURE" | "NO_PAYMENT_DUE" | "PAID_FIXTURE" | "CREDITED_FIXTURE");
        "revision": number;
        "document": string;
        "document_sha256": string;
        "outstanding_minor": string;
        "credit_notes": ReadonlyArray<{
            "id": string;
            "document": string;
            "document_sha256": string;
        }>;
        "collection_attempts": ReadonlyArray<{
            "id": string;
            "state": ("QUEUED" | "DISPATCHING" | "UNKNOWN" | "DECLINED_FIXTURE" | "CONFIRMED_FIXTURE" | "BLOCKED_AUTHORITY");
            "dispatches": (0 | 1);
            "request_sha256": string;
            "request_document": string;
        }>;
        "provider_events": ReadonlyArray<{
            "id": string;
            "document": string;
            "document_sha256": string;
            "signature": string;
        }>;
        "due_at_ms": number;
        "grace_until_ms": number;
        "actual_provider_payment_verified": false;
        "production_invoice": false;
        "customer_principal_used": false;
    };
    "BillingInvoiceResult": {
        "invoice": Models["BillingInvoice"];
        "request_id": string;
    };
    "BillingInvoiceCreateResult": {
        "invoice": Models["BillingInvoice"];
        "replayed": boolean;
        "request_id": string;
    };
    "BillingCreditResult": {
        "credit_note": Models["BillingCreditDocument"];
        "replayed": boolean;
        "request_id": string;
    };
    "BillingCollectionResult": {
        "attempt_id": string;
        "replayed": boolean;
        "actual_provider_payment_verified": false;
        "request_id": string;
    };
    "BillingLookupResult": {
        "attempt_id": string;
        "lookup_requested": true;
        "new_collection_authorized": false;
        "request_id": string;
    };
    "BillingReplayResult": {
        "replayed": number;
        "inserted": 0;
        "original_identity_retained": true;
        "request_id": string;
    };
    "BillingReconcileResult": {
        "new_usage_events": number;
        "dunning_state": ("ACTIVE" | "GRACE" | "OVERDUE");
        "request_id": string;
    };
    "BillingExports": {
        "usage_sha256": string;
        "ledger_sha256": string;
        "usage_csv": string;
        "ledger_csv": string;
        "complete": true;
        "production_billing": false;
        "request_id": string;
    };
    "BillingProviderEvent": {
        "protocol": "azums-fixture-psp-event-v1";
        "environment": ("local" | "sandbox");
        "organization_id": string;
        "invoice_id": string;
        "attempt_id": string;
        "event_id": string;
        "request_sha256": string;
        "amount_minor": string;
        "currency": "USD";
        "result": ("succeeded_fixture" | "declined_fixture" | "pending_fixture");
        "occurred_at_epoch": number;
        "actual_provider_connected": false;
    };
    "BillingCallbackResult": {
        "accepted": true;
        "replayed": boolean;
        "terminal_history_retained"?: boolean;
        "actual_provider_payment_verified": false;
        "request_id": string;
    };
    "BillingInvoicesResult": {
        "invoices": ReadonlyArray<{
            "id": string;
            "state": ("OPEN_FIXTURE" | "NO_PAYMENT_DUE" | "PAID_FIXTURE" | "CREDITED_FIXTURE");
            "revision": number;
            "total_minor": string;
            "document_sha256": string;
        }>;
        "complete": true;
        "production_billing": false;
        "request_id": string;
    };
    "BillingUsageResult": {
        "usage": ReadonlyArray<{
            "id": string;
            "ordinal": number;
            "document": string;
            "document_sha256": string;
        }>;
        "complete": true;
        "production_billing": false;
        "request_id": string;
    };
    "BillingCostsResult": {
        "costs": ReadonlyArray<{
            "id": string;
            "document": string;
            "document_sha256": string;
        }>;
        "complete": true;
        "production_billing": false;
        "request_id": string;
    };
    "BillingLedgerResult": {
        "entries": ReadonlyArray<{
            "id": string;
            "journal_id": string;
            "invoice_id": string;
            "source_kind": string;
            "source_id": string;
            "currency": "USD";
            "account": ("accounts_receivable" | "product_revenue" | "tax_payable" | "fixture_cash");
            "direction": ("DEBIT" | "CREDIT");
            "amount_minor": string;
        }>;
        "complete": true;
        "production_billing": false;
        "request_id": string;
    };
    "BillingEventsResult": {
        "events": ReadonlyArray<{
            "id": string;
            "subject_id": string;
            "event_type": string;
            "document": string;
            "document_sha256": string;
        }>;
        "complete": true;
        "production_billing": false;
        "request_id": string;
    };
    "SupportRequest": {
        "id": string;
        "subject_kind": ("wallet" | "order" | "payout" | "sweep" | "invoice" | "recovery");
        "subject_id": string;
        "category": ("integration" | "unknown_status" | "billing_question" | "evidence_mismatch" | "other");
        "description": string;
        "created_at_ms": number;
        "state": ("OPEN" | "WAITING_CUSTOMER" | "CLOSED");
        "revision": number;
        "original_snapshot": string;
        "original_sha256": string;
        "source_snapshot_is_as_of": true;
        "financial_resolution": false;
    };
    "SupportCreate": {
        "subject_kind": ("wallet" | "order" | "payout" | "sweep" | "invoice" | "recovery");
        "subject_id": string;
        "category": ("integration" | "unknown_status" | "billing_question" | "evidence_mismatch" | "other");
        "description": string;
    };
    "SupportEmpty": {};
    "SupportAction": {
        "expected_revision": number;
        "state": ("OPEN" | "WAITING_CUSTOMER" | "CLOSED");
        "note": string;
    };
    "SupportGrantInput": {
        "expected_revision": number;
        "expires_in_seconds": number;
    };
    "SupportRequestResult": {
        "support_request": Models["SupportRequest"];
        "request_id": string;
    };
    "SupportCreatedResult": {
        "support_request": Models["SupportRequest"];
        "replayed": boolean;
        "request_id": string;
    };
    "SupportList": {
        "requests": ReadonlyArray<Models["SupportRequest"]>;
        "complete": true;
        "request_id": string;
    };
    "SupportGrantResult": {
        "grant_id": string;
        "package_sha256": string;
        "staff_access_enabled": false;
        "request_id": string;
    };
    "SupportExport": {
        "document": string;
        "document_sha256": string;
        "staff_access_enabled": false;
        "request_id": string;
    };
    "SupportCapabilities": {
        "tenant_owned_requests": true;
        "export_consent_max_seconds": 3600;
        "staff_sessions_enabled": false;
        "impersonation_enabled": false;
        "email_delivery_enabled": false;
        "financial_actions_enabled": false;
        "subject_kinds": ReadonlyArray<("wallet" | "order" | "payout" | "sweep" | "invoice" | "recovery")>;
        "request_id": string;
    };
    "SupportGrantList": {
        "grants": ReadonlyArray<{
            "id": string;
            "grantor_authorized": boolean;
            "expired": boolean;
            "revoked": boolean;
            "expires_at_ms": number;
            "package_sha256": string;
        }>;
        "complete": true;
        "request_id": string;
    };
    "SupportEvents": {
        "events": ReadonlyArray<{
            "event_type": string;
            "actor_id": string;
            "request_id": string;
            "document": string;
            "document_sha256": string;
        }>;
        "complete": true;
        "request_id": string;
    };
    "DeveloperOverview": {
        "organization_id": string;
        "environment": ("local" | "sandbox");
        "counts": {
            "wallets": number;
            "orders": number;
            "deposits": number;
            "payouts": number;
            "sweeps": number;
            "invoices": number;
            "unknown_payouts": number;
        };
        "docs_url": "/developers";
        "openapi_url": "/openapi.json";
        "sdk_url": "/sdk/index.js";
        "capability_status": "LOCAL_FIXTURE_ONLY";
        "production_enabled": false;
        "independent_developer_study_complete": false;
        "request_id": string;
    };
    "DeveloperTransaction": {
        "organization_id": string;
        "environment": ("local" | "sandbox");
        "payout": {
            "id": string;
            "state": ("received_fixture" | "fee_required_fixture" | "awaiting_customer_approval" | "queued_fixture" | "dispatching_fixture" | "submitted_fixture" | "chain_confirmed_fixture" | "chain_finalized_fixture" | "unknown_outcome" | "expired_fixture" | "failed_confirmed_fixture" | "action_required_fixture");
            "asset_id": ("USDC_SOL" | "USDT_SOL" | "USDC_BASE");
            "amount_raw": string;
            "wallet_id": string;
            "dispatch_attempts": (0 | 1);
            "reservation_held": boolean;
        };
        "native_costs": ReadonlyArray<Models["BillingCostDocument"]>;
        "treasury_proposal_ids": ReadonlyArray<string>;
        "recovery_case_ids": ReadonlyArray<string>;
        "cost_source": "M29_RETAINED_MODELED_COST_EVENTS";
        "costs_may_await_reconciliation": true;
        "actual_native_cost_verified": false;
        "actual_treasury_movement_verified": false;
        "read_only": true;
        "complete": true;
        "request_id": string;
    };
}
export interface Operations {
    "get_v1_organizations_org_members": {
        input: {
            params?: {};
        };
        output: Models["Envelope"];
    };
    "get_v1_organizations_org_audit": {
        input: {
            params?: {};
        };
        output: Models["Envelope"];
    };
    "get_v1_organizations_org_sandbox_jobs": {
        input: {
            params?: {};
        };
        output: Models["Envelope"];
    };
    "get_v1_organizations_org_sandbox_jobs_job": {
        input: {
            params: {
                "job": string;
            };
        };
        output: Models["Envelope"];
    };
    "get_v1_organizations_org_onboarding": {
        input: {
            params?: {};
        };
        output: Models["Envelope"];
    };
    "get_v1_organizations_org_onboarding_kyb": {
        input: {
            params?: {};
        };
        output: Models["Envelope"];
    };
    "get_v1_organizations_org_onboarding_kyb_submission": {
        input: {
            params: {
                "submission": string;
            };
        };
        output: Models["Envelope"];
    };
    "get__v1_organizations_org_registry": {
        input: {
            params?: {};
        };
        output: unknown;
    };
    "get__v1_organizations_org_registry_source_checks": {
        input: {
            params?: {};
        };
        output: unknown;
    };
    "get__v1_organizations_org_registry_source_checks_check": {
        input: {
            params: {
                "check": string;
            };
        };
        output: unknown;
    };
    "get__v1_organizations_org_signers_catalog": {
        input: {
            params?: {};
        };
        output: unknown;
    };
    "get__v1_organizations_org_signers_bindings": {
        input: {
            params?: {};
        };
        output: unknown;
    };
    "get__v1_organizations_org_signers_bindings_binding": {
        input: {
            params: {
                "binding": string;
            };
        };
        output: unknown;
    };
    "get__v1_organizations_org_signers_operations": {
        input: {
            params?: {};
        };
        output: unknown;
    };
    "get__v1_organizations_org_signers_operations_operation": {
        input: {
            params: {
                "operation": string;
            };
        };
        output: unknown;
    };
    "get_v1_organizations_org_wallets_capabilities": {
        input: {
            params?: {};
        };
        output: unknown;
    };
    "get_v1_organizations_org_wallets": {
        input: {
            params?: {};
        };
        output: Models["FixtureWalletList"];
    };
    "post_v1_organizations_org_wallets": {
        input: {
            params?: {};
            body: {
                "customer_reference": string;
                "network_id": ("solana-mainnet" | "base-mainnet");
                "binding_id": string;
                "fixture_scenario"?: ("success" | "commit_then_timeout" | "unavailable_before_create" | "crash_after_dispatch");
            };
            idempotencyKey: string;
        };
        output: (Models["Envelope"] & {
            "wallet_id": string;
            "state": "queued";
            "fixture_only": true;
            "live_deposits_enabled": false;
            [key: string]: unknown;
        }) | (Models["Envelope"] & {
            "wallet_id": string;
            "replayed": true;
            "fixture_only": true;
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_wallets_wallet": {
        input: {
            params: {
                "wallet": string;
            };
        };
        output: Models["FixtureWalletList"];
    };
    "get_v1_organizations_org_deposit-destinations_capabilities": {
        input: {
            params?: {};
        };
        output: (Models["Envelope"] & {
            "supported_models": ["fixture_wallet_asset"];
            "address_derivation": false;
            "receiving_address": null;
            "token_accounts_created": false;
            "rent_lamports": null;
            "base_account_model": "unverified";
            "live_deposits_enabled": false;
            "key_control_certified": false;
            "source_mode": "synthetic_fixture";
            "ledger_credits": false;
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_deposit-destinations": {
        input: {
            params?: {};
        };
        output: (Models["Envelope"] & {
            "destinations": ReadonlyArray<Models["FixtureDepositDestination"]>;
            "limit": 200;
            "source_mode": "synthetic_fixture";
            "live_deposits_enabled": false;
            [key: string]: unknown;
        });
    };
    "post_v1_organizations_org_deposit-destinations": {
        input: {
            params?: {};
            body: {
                "wallet_id": string;
                "asset_id": ("USDC_SOL" | "USDT_SOL" | "USDC_BASE");
                "asset_version": string;
                "model": "fixture_wallet_asset";
            };
            idempotencyKey: string;
        };
        output: (Models["Envelope"] & {
            "destination_id": string;
            "replayed": true;
            "receiving_address": null;
            "live_deposits_enabled": false;
            [key: string]: unknown;
        }) | (Models["Envelope"] & {
            "destination_id": string;
            "provider_wallet_reference": string;
            "receiving_address": null;
            "token_accounts_created": false;
            "rent_lamports": null;
            "live_deposits_enabled": false;
            "mode": "fixture_wallet_asset";
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_deposit-destinations_destination": {
        input: {
            params: {
                "destination": string;
            };
        };
        output: (Models["Envelope"] & {
            "destinations": ReadonlyArray<Models["FixtureDepositDestination"]>;
            "limit": 200;
            "source_mode": "synthetic_fixture";
            "live_deposits_enabled": false;
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_deposit-destinations_observations": {
        input: {
            params?: {};
        };
        output: (Models["Envelope"] & {
            "observations": ReadonlyArray<Models["FixtureDepositObservation"]>;
            "limit": 200;
            "live_deposits_enabled": false;
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_deposit-destinations_observations_observation": {
        input: {
            params: {
                "observation": string;
            };
        };
        output: (Models["Envelope"] & {
            "observations": ReadonlyArray<Models["FixtureDepositObservation"]>;
            "limit": 200;
            "live_deposits_enabled": false;
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_solana-indexer_capabilities": {
        input: {
            params?: {};
        };
        output: (Models["Envelope"] & {
            "source_mode": "rpc_shaped_fixture";
            "assets": ["USDC_SOL", "USDT_SOL"];
            "formats": ReadonlyArray<string>;
            "transaction_signature_verified": false;
            "independent_rpc_providers": false;
            "live_ingestion": false;
            "customer_address_ownership_verified": false;
            "deposit_credited": false;
            "live_deposits_enabled": false;
            "fixture_body_limit": 1048576;
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_solana-indexer_examples": {
        input: {
            params?: {};
        };
        output: {
            [key: string]: unknown;
        };
    };
    "get_v1_organizations_org_solana-indexer_streams": {
        input: {
            params?: {};
        };
        output: (Models["Envelope"] & {
            "streams": ReadonlyArray<Models["SolanaFixtureStream"]>;
            "limit": 50;
            "live_deposits_enabled": false;
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_solana-indexer_streams_stream": {
        input: {
            params: {
                "stream": string;
            };
        };
        output: (Models["Envelope"] & {
            "streams": ReadonlyArray<Models["SolanaFixtureStream"]>;
            "limit": 50;
            "live_deposits_enabled": false;
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_solana-indexer_streams_stream_events": {
        input: {
            params: {
                "stream": string;
            };
        };
        output: (Models["Envelope"] & {
            "events": ReadonlyArray<Models["SolanaFixtureTransfer"]>;
            "limit": 200;
            "customer_attribution_verified": false;
            "live_deposits_enabled": false;
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_solana-indexer_streams_stream_pages": {
        input: {
            params: {
                "stream": string;
            };
        };
        output: (Models["Envelope"] & {
            "pages": ReadonlyArray<Models["SolanaFixturePage"]>;
            "limit": 100;
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_solana-indexer_pages_page": {
        input: {
            params: {
                "page": string;
            };
        };
        output: (Models["Envelope"] & {
            "id": string;
            "stream_id": string;
            "state": ("queued" | "applied" | "rejected");
            "error_code": (string | null);
            "result": ({
                [key: string]: unknown;
            } | null);
            "input_digest": string;
            "source_mode": "rpc_shaped_fixture";
            "deposit_credited": false;
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_base-indexer_capabilities": {
        input: {
            params?: {};
        };
        output: (Models["Envelope"] & {
            "source_mode": "rpc_shaped_fixture";
            "assets": ["USDC_BASE"];
            "formats": ["erc20_transfer_logs", "positive_receipts", "sender_nonce_history"];
            "transaction_signature_verified": false;
            "receipt_proof_verified": false;
            "l1_derivation_verified": false;
            "live_mempool_observation": false;
            "independent_rpc_providers": false;
            "live_ingestion": false;
            "customer_address_ownership_verified": false;
            "deposit_credited": false;
            "live_deposits_enabled": false;
            "fixture_body_limit": 1048576;
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_base-indexer_examples": {
        input: {
            params?: {};
        };
        output: {
            [key: string]: unknown;
        };
    };
    "get_v1_organizations_org_base-indexer_streams": {
        input: {
            params?: {};
        };
        output: (Models["Envelope"] & {
            "streams": ReadonlyArray<Models["BaseFixtureStream"]>;
            "limit": 50;
            "live_deposits_enabled": false;
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_base-indexer_streams_stream": {
        input: {
            params: {
                "stream": string;
            };
        };
        output: (Models["Envelope"] & {
            "streams": ReadonlyArray<Models["BaseFixtureStream"]>;
            "limit": 50;
            "live_deposits_enabled": false;
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_base-indexer_streams_stream_events": {
        input: {
            params: {
                "stream": string;
            };
        };
        output: (Models["Envelope"] & {
            "events": ReadonlyArray<Models["BaseFixtureTransfer"]>;
            "limit": 200;
            "customer_attribution_verified": false;
            "live_deposits_enabled": false;
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_base-indexer_streams_stream_pages": {
        input: {
            params: {
                "stream": string;
            };
        };
        output: (Models["Envelope"] & {
            "pages": ReadonlyArray<Models["BaseFixturePage"]>;
            "limit": 100;
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_base-indexer_pages_page": {
        input: {
            params: {
                "page": string;
            };
        };
        output: (Models["Envelope"] & {
            "id": string;
            "stream_id": string;
            "state": ("queued" | "applied" | "rejected");
            "error_code": (string | null);
            "result": ({
                [key: string]: unknown;
            } | null);
            "input_digest": string;
            "source_mode": "rpc_shaped_fixture";
            "deposit_credited": false;
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_base_indexer_streams_stream_transactions": {
        input: {
            params: {
                "stream": string;
            };
        };
        output: (Models["Envelope"] & {
            "transactions": ReadonlyArray<Models["BaseFixtureTransaction"]>;
            "limit": 200;
            "live_mempool_observation": false;
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_collections_capabilities": {
        input: {
            params?: {};
        };
        output: Models["Envelope"];
    };
    "get_v1_organizations_org_collections": {
        input: {
            params?: {};
        };
        output: (Models["Envelope"] & {
            "collections": ReadonlyArray<Models["CollectionRegistration"]>;
            "limit": 200;
            "source_mode": "rpc_shaped_fixture";
            [key: string]: unknown;
        });
    };
    "post_v1_organizations_org_collections": {
        input: {
            params?: {};
            body: Models["CollectionRegistrationInput"];
            idempotencyKey: string;
        };
        output: (Models["Envelope"] & {
            "collection_id": string;
            "replayed": true;
            "customer_address_ownership_verified": false;
            "live_deposits_enabled": false;
            [key: string]: unknown;
        }) | (Models["Envelope"] & {
            "collection_id": string;
            "customer_address_ownership_verified": false;
            "live_deposits_enabled": false;
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_collections_control": {
        input: {
            params?: {};
        };
        output: (Models["Envelope"] & {
            "active": boolean;
            "paused": boolean;
            "revision": number;
            "last_error": (string | null);
            "fingerprint": (string | null);
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_collections_movements": {
        input: {
            params?: {};
        };
        output: (Models["Envelope"] & {
            "movements": ReadonlyArray<Models["CollectionMovement"]>;
            "limit": 200;
            "live_deposits_enabled": false;
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_collections_unmatched": {
        input: {
            params?: {};
        };
        output: (Models["Envelope"] & {
            "movements": ReadonlyArray<Models["CollectionMovement"]>;
            "limit": 200;
            "live_deposits_enabled": false;
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_collections_events": {
        input: {
            params?: {};
        };
        output: (Models["Envelope"] & {
            "events": ReadonlyArray<Models["CollectionRawEvent"]>;
            "limit": 200;
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_collections_events_event": {
        input: {
            params: {
                "event": string;
            };
        };
        output: (Models["Envelope"] & {
            "events": ReadonlyArray<Models["CollectionRawEvent"]>;
            "limit": 200;
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_webhooks": {
        input: {
            params?: {};
        };
        output: (Models["Envelope"] & {
            "endpoints": ReadonlyArray<Models["WebhookEndpoint"]>;
            "limit": 100;
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_webhooks_deliveries": {
        input: {
            params?: {};
        };
        output: (Models["Envelope"] & {
            "deliveries": ReadonlyArray<Models["WebhookDelivery"]>;
            "limit": 200;
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_webhooks_deliveries_delivery": {
        input: {
            params: {
                "delivery": string;
            };
        };
        output: (Models["Envelope"] & {
            "deliveries": ReadonlyArray<Models["WebhookDelivery"]>;
            "limit": 200;
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_webhooks_receipts": {
        input: {
            params?: {};
        };
        output: (Models["Envelope"] & {
            "receipts": ReadonlyArray<Models["WebhookReceipt"]>;
            "limit": 200;
            "consumer_trust": "same_host_fixture";
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_checkout_capabilities": {
        input: {
            params?: {};
        };
        output: Models["Envelope"];
    };
    "get_v1_organizations_org_checkout_settings": {
        input: {
            params?: {};
        };
        output: (Models["Envelope"] & {
            "api_version": "v1";
            "merchant": Models["CheckoutBrand"];
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_payment-orders": {
        input: {
            params?: {};
        };
        output: (Models["Envelope"] & {
            "api_version": "v1";
            "orders": ReadonlyArray<Models["PaymentOrder"]>;
            "limit": 200;
            [key: string]: unknown;
        });
    };
    "post_v1_organizations_org_payment-orders": {
        input: {
            params?: {};
            body: Models["PaymentOrderInput"];
            idempotencyKey: string;
        };
        output: (Models["Envelope"] & {
            "api_version": "v1";
            "order": Models["PaymentOrder"];
            "replayed": true;
            [key: string]: unknown;
        }) | (Models["Envelope"] & {
            "api_version": "v1";
            "order": Models["PaymentOrder"];
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_payment-orders_order": {
        input: {
            params: {
                "order": string;
            };
        };
        output: (Models["Envelope"] & {
            "api_version": "v1";
            "orders": ReadonlyArray<Models["PaymentOrder"]>;
            "limit": 200;
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_payment-orders_order_allocations": {
        input: {
            params: {
                "order": string;
            };
        };
        output: (Models["Envelope"] & {
            "api_version": "v1";
            "allocations": ReadonlyArray<Models["OrderAllocation"]>;
            "limit": 200;
            "total": number;
            "financial_credit_created": false;
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_payment-orders_order_events": {
        input: {
            params: {
                "order": string;
            };
        };
        output: (Models["Envelope"] & {
            "api_version": "v1";
            "events": ReadonlyArray<Models["CheckoutEvent"]>;
            "limit": 200;
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_payment-orders_order_events_event": {
        input: {
            params: {
                "order": string;
                "event": string;
            };
        };
        output: (Models["Envelope"] & {
            "api_version": "v1";
            "events": ReadonlyArray<Models["CheckoutEventDetail"]>;
            "limit": 200;
            [key: string]: unknown;
        });
    };
    "get_v1_organizations_org_payouts_capabilities": {
        input: {
            params?: {};
        };
        output: Models["PayoutCapabilities"];
    };
    "get_v1_organizations_org_payouts_control": {
        input: {
            params?: {};
        };
        output: Models["PayoutControlResult"];
    };
    "get_v1_organizations_org_payouts": {
        input: {
            params?: {};
        };
        output: Models["PayoutList"];
    };
    "post_v1_organizations_org_payouts": {
        input: {
            params?: {};
            body: Models["PayoutInput"];
            idempotencyKey: string;
        };
        output: Models["PayoutResult"] | Models["PayoutResult"];
    };
    "get_v1_organizations_org_payouts_payout": {
        input: {
            params: {
                "payout": string;
            };
        };
        output: Models["PayoutList"];
    };
    "get_v1_organizations_org_payouts_payout_events": {
        input: {
            params: {
                "payout": string;
            };
        };
        output: Models["PayoutEvents"];
    };
    "get_v1_organizations_org_payout-batches_capabilities": {
        input: {
            params?: {};
        };
        output: Models["BatchCapabilities"];
    };
    "get_v1_organizations_org_payout-batches": {
        input: {
            params?: {};
        };
        output: Models["BatchListResult"];
    };
    "get_v1_organizations_org_payout-batches_batch": {
        input: {
            params: {
                "batch": string;
            };
        };
        output: Models["BatchReadResult"];
    };
    "get_v1_organizations_org_payout-batches_batch_events": {
        input: {
            params: {
                "batch": string;
            };
        };
        output: Models["BatchEventsResult"];
    };
    "get_v1_organizations_org_payout-batches_batch_events_event": {
        input: {
            params: {
                "batch": string;
                "event": string;
            };
        };
        output: Models["BatchEventsResult"];
    };
    "get_v1_organizations_org_financial_capabilities": {
        input: {
            params?: {};
        };
        output: Models["FinancialCapabilities"];
    };
    "get_v1_organizations_org_financial_control": {
        input: {
            params?: {};
        };
        output: Models["FinancialControlResult"];
    };
    "get_v1_organizations_org_financial_policies": {
        input: {
            params?: {};
        };
        output: Models["FinancialPoliciesResult"];
    };
    "get_v1_organizations_org_financial_budgets": {
        input: {
            params?: {};
        };
        output: Models["FinancialBudgetsResult"];
    };
    "get_v1_organizations_org_financial_authorizations": {
        input: {
            params?: {};
        };
        output: Models["FinancialAuthorizationsResult"];
    };
    "get_v1_organizations_org_financial_authorizations_authorization": {
        input: {
            params: {
                "authorization": string;
            };
        };
        output: Models["FinancialAuthorizationsResult"];
    };
    "get_v1_organizations_org_financial_authorizations_authorization_events": {
        input: {
            params: {
                "authorization": string;
            };
        };
        output: Models["FinancialEventsResult"];
    };
    "get_v1_organizations_org_solana-sponsorship_capabilities": {
        input: {
            params?: {};
        };
        output: Models["SponsorCapabilities"];
    };
    "get_v1_organizations_org_solana-sponsorship_control": {
        input: {
            params?: {};
        };
        output: Models["SponsorControlResult"];
    };
    "get_v1_organizations_org_solana-sponsorship_policies": {
        input: {
            params?: {};
        };
        output: Models["SponsorPoliciesResult"];
    };
    "get_v1_organizations_org_solana-sponsorship_requests": {
        input: {
            params?: {};
        };
        output: Models["SponsorRequestsResult"];
    };
    "get_v1_organizations_org_solana-sponsorship_reservations": {
        input: {
            params?: {};
        };
        output: Models["SponsorReservationsResult"];
    };
    "get_v1_organizations_org_solana-sponsorship_reservations_reservation": {
        input: {
            params: {
                "reservation": string;
            };
        };
        output: Models["SponsorReservationsResult"];
    };
    "get_v1_organizations_org_solana-sponsorship_reservations_reservation_events": {
        input: {
            params: {
                "reservation": string;
            };
        };
        output: Models["SponsorEventsResult"];
    };
    "get_v1_organizations_org_solana-sponsorship_usage": {
        input: {
            params?: {};
        };
        output: Models["SponsorUsageResult"];
    };
    "get_v1_organizations_org_base-sponsorship_capabilities": {
        input: {
            params?: {};
        };
        output: Models["BaseSponsorCapabilities"];
    };
    "get_v1_organizations_org_base-sponsorship_control": {
        input: {
            params?: {};
        };
        output: Models["BaseSponsorControlResult"];
    };
    "get_v1_organizations_org_base-sponsorship_policies": {
        input: {
            params?: {};
        };
        output: Models["BaseSponsorPoliciesResult"];
    };
    "get_v1_organizations_org_base-sponsorship_requests": {
        input: {
            params?: {};
        };
        output: Models["BaseSponsorRequestsResult"];
    };
    "get_v1_organizations_org_base-sponsorship_reservations": {
        input: {
            params?: {};
        };
        output: Models["BaseSponsorReservationsResult"];
    };
    "get_v1_organizations_org_base-sponsorship_reservations_reservation": {
        input: {
            params: {
                "reservation": string;
            };
        };
        output: Models["BaseSponsorReservationsResult"];
    };
    "get_v1_organizations_org_base-sponsorship_reservations_reservation_events": {
        input: {
            params: {
                "reservation": string;
            };
        };
        output: Models["BaseSponsorEventsResult"];
    };
    "get_v1_organizations_org_base-sponsorship_usage": {
        input: {
            params?: {};
        };
        output: Models["BaseSponsorUsageResult"];
    };
    "get_v1_organizations_org_base-sponsorship_accounts": {
        input: {
            params?: {};
        };
        output: Models["BaseSponsorAccountsResult"];
    };
    "get_v1_organizations_org_treasury": {
        input: {
            params?: {};
        };
        output: Models["TreasuriesResult"];
    };
    "get_v1_organizations_org_treasury_capabilities": {
        input: {
            params?: {};
        };
        output: Models["TreasuryCapabilities"];
    };
    "get_v1_organizations_org_treasury_rules": {
        input: {
            params?: {};
        };
        output: Models["SweepRulesResult"];
    };
    "get_v1_organizations_org_treasury_proposals": {
        input: {
            params?: {};
        };
        output: Models["SweepProposalsResult"];
    };
    "get_v1_organizations_org_treasury_events": {
        input: {
            params?: {};
        };
        output: Models["SweepEventsResult"];
    };
    "get_v1_organizations_org_risk_capabilities": {
        input: {
            params?: {};
        };
        output: Models["RiskCapabilities"];
    };
    "get_v1_organizations_org_risk_control": {
        input: {
            params?: {};
        };
        output: Models["RiskControlResult"];
    };
    "get_v1_organizations_org_risk_cases": {
        input: {
            params?: {};
        };
        output: Models["RiskCases"];
    };
    "get_v1_organizations_org_risk_reviews": {
        input: {
            params?: {};
        };
        output: Models["RiskReviews"];
    };
    "get_v1_organizations_org_risk_authorizations": {
        input: {
            params?: {};
        };
        output: Models["RiskAuthorizations"];
    };
    "get_v1_organizations_org_crosschain_capabilities": {
        input: {
            params?: {};
        };
        output: Models["CctpCapabilities"];
    };
    "get_v1_organizations_org_crosschain_control": {
        input: {
            params?: {};
        };
        output: Models["CctpControlResult"];
    };
    "get_v1_organizations_org_crosschain_": {
        input: {
            params?: {};
        };
        output: Models["CctpTransfersResult"];
    };
    "get_v1_organizations_org_crosschain_intent": {
        input: {
            params: {
                "intent": string;
            };
        };
        output: Models["CctpTransferResult"];
    };
    "get_v1_organizations_org_crosschain_intent_events": {
        input: {
            params: {
                "intent": string;
            };
        };
        output: Models["CctpEventsResult"];
    };
    "m26_get__obligations": {
        input: {
            params?: {};
        };
        output: Models["OutcomeListResult"];
    };
    "m26_get__capabilities_obligations": {
        input: {
            params?: {};
        };
        output: Models["OutcomeCapabilities"];
    };
    "m26_get__obligation_obligations": {
        input: {
            params: {
                "obligation": string;
            };
        };
        output: Models["OutcomeObligationResult"];
    };
    "m26_get__obligation_allocations_obligations": {
        input: {
            params: {
                "obligation": string;
            };
        };
        output: Models["OutcomeAllocationsResult"];
    };
    "m26_get__obligation_acknowledgements_obligations": {
        input: {
            params: {
                "obligation": string;
            };
        };
        output: Models["OutcomeAcknowledgementsResult"];
    };
    "m26_get__obligation_disputes_obligations": {
        input: {
            params: {
                "obligation": string;
            };
        };
        output: Models["OutcomeDisputesResult"];
    };
    "m26_get__obligation_events_obligations": {
        input: {
            params: {
                "obligation": string;
            };
        };
        output: Models["OutcomeEventsResult"];
    };
    "evidenceCapabilities": {
        input: {
            params?: {};
        };
        output: Models["EvidenceCapabilities"];
    };
    "evidenceIssuerKey": {
        input: {
            params?: {};
        };
        output: Models["EvidenceIssuerKey"];
    };
    "evidenceListReceipts": {
        input: {
            params?: {};
        };
        output: Models["EvidenceReceiptList"];
    };
    "evidenceGetReceipt": {
        input: {
            params: {
                "receipt": string;
            };
        };
        output: Models["EvidenceReceiptResult"];
    };
    "evidenceExportReceipt": {
        input: {
            params: {
                "receipt": string;
            };
        };
        output: Models["EvidenceReceiptResult"];
    };
    "evidenceReceiptFacts": {
        input: {
            params: {
                "receipt": string;
            };
        };
        output: Models["EvidenceFactsResult"];
    };
    "evidenceUnsignedEvidence": {
        input: {
            params: {
                "obligation": string;
            };
        };
        output: Models["EvidenceUnsignedResult"];
    };
    "evidenceObligationReceipts": {
        input: {
            params: {
                "obligation": string;
            };
        };
        output: Models["EvidenceReceiptList"];
    };
    "recoveryCapabilities": {
        input: {
            params?: {};
        };
        output: Models["RecoveryCapabilities"];
    };
    "recoveryListCases": {
        input: {
            params?: {};
        };
        output: Models["RecoveryListResult"];
    };
    "recoveryInspectCase": {
        input: {
            params: {
                "case": string;
            };
        };
        output: Models["RecoveryDetailResult"];
    };
    "recoveryCaseEvents": {
        input: {
            params: {
                "case": string;
            };
        };
        output: Models["RecoveryEventsResult"];
    };
    "billingCapabilities": {
        input: {
            params?: {};
        };
        output: Models["BillingCapabilities"];
    };
    "billingCatalog": {
        input: {
            params?: {};
        };
        output: Models["BillingCatalog"];
    };
    "billingSubscription": {
        input: {
            params?: {};
        };
        output: Models["BillingSubscription"];
    };
    "billingPreview": {
        input: {
            params?: {};
        };
        output: Models["BillingPreviewResult"];
    };
    "billingHistoricalPreview": {
        input: {
            params: {
                "month": string;
            };
        };
        output: Models["BillingPreviewResult"];
    };
    "billingInvoices": {
        input: {
            params?: {};
        };
        output: Models["BillingInvoicesResult"];
    };
    "billingInvoice": {
        input: {
            params: {
                "invoice": string;
            };
        };
        output: Models["BillingInvoiceResult"];
    };
    "billingUsage": {
        input: {
            params?: {};
        };
        output: Models["BillingUsageResult"];
    };
    "billingCosts": {
        input: {
            params?: {};
        };
        output: Models["BillingCostsResult"];
    };
    "billingLedger": {
        input: {
            params?: {};
        };
        output: Models["BillingLedgerResult"];
    };
    "billingEvents": {
        input: {
            params?: {};
        };
        output: Models["BillingEventsResult"];
    };
    "billingExports": {
        input: {
            params?: {};
        };
        output: Models["BillingExports"];
    };
    "get_v1_organizations_org_developer_overview": {
        input: {
            params?: {};
        };
        output: Models["DeveloperOverview"];
    };
    "get_v1_organizations_org_developer_transactions_id": {
        input: {
            params: {
                "id": string;
            };
        };
        output: Models["DeveloperTransaction"];
    };
    "get_v1_organizations_org_support_capabilities": {
        input: {
            params?: {};
        };
        output: Models["SupportCapabilities"];
    };
    "get_v1_organizations_org_support_requests": {
        input: {
            params?: {};
        };
        output: Models["SupportList"];
    };
    "get_v1_organizations_org_support_requests_id": {
        input: {
            params: {
                "id": string;
            };
        };
        output: Models["SupportRequestResult"];
    };
    "get_v1_organizations_org_support_requests_id_events": {
        input: {
            params: {
                "id": string;
            };
        };
        output: Models["SupportEvents"];
    };
    "get_v1_organizations_org_support_requests_id_grants": {
        input: {
            params: {
                "id": string;
            };
        };
        output: Models["SupportGrantList"];
    };
}
export type OperationName = keyof Operations;
