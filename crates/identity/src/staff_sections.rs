//! Staff-only, bounded, allowlisted projections. Never select secret payloads,
//! fixture financial tables, authorization URLs, customer keys or MFA material.
use super::*;

pub(super) const SECTIONS: &[&str] = &[
    "organizations",
    "payments",
    "outcomes",
    "support",
    "risk",
    "compliance",
    "enforcement",
    "audit",
    "infrastructure",
    "wallets",
    "billing",
];
pub(super) fn section(path: &str) -> Option<&str> {
    path.strip_prefix("/v1/internal/sections/")
        .filter(|s| SECTIONS.contains(s))
}
type Column = (&'static str, &'static str, &'static str);
struct View {
    title: &'static str,
    description: &'static str,
    columns: &'static [Column],
    query: Option<&'static str>,
    count: Option<&'static str>,
    note: &'static str,
}
pub(super) async fn read(conn: &mut PgConnection, config: &Config, id: &str) -> Result<Value> {
    let view = match id {
        "organizations" => View {
            title: "Organizations",
            description: "Registered workspaces and their current account status.",
            columns: &[
                ("name", "Organization", "text"),
                ("id", "Reference", "text"),
                ("status", "Status", "text"),
                ("members", "Active members", "text"),
                ("created", "Created", "text"),
            ],
            query: Some(
                "SELECT jsonb_build_object('id',o.id::text,'name',o.name,'status',o.status,'members',(SELECT count(*)::text FROM iam_memberships m WHERE m.organization_id=o.id AND m.active),'created',o.created_at::text)::text FROM organizations o ORDER BY o.created_at DESC,o.id LIMIT 50",
            ),
            count: Some("SELECT count(*) FROM organizations"),
            note: "Workspace access and memberships remain controlled by Azums. This directory does not impersonate a customer.",
        },
        "enforcement" => View {
            title: "Account Enforcement",
            description: "Inspect current workspace restrictions and account status.",
            columns: &[
                ("name", "Organization", "text"),
                ("id", "Reference", "text"),
                ("status", "Current status", "text"),
                ("created", "Created", "text"),
            ],
            query: Some(
                "SELECT jsonb_build_object('id',id::text,'name',name,'status',status,'created',created_at::text)::text FROM organizations ORDER BY created_at DESC,id LIMIT 50",
            ),
            count: Some("SELECT count(*) FROM organizations"),
            note: "Account changes require a separate authorized enforcement workflow. Viewing this page grants no account suspension or financial authority.",
        },
        "payments" => View {
            title: "Payments Monitoring",
            description: "Genuine subscription purchases and native testnet payment requests.",
            columns: &[
                ("id", "Purchase", "text"),
                ("organization", "Organization", "text"),
                ("amount", "Amount", "text"),
                ("currency", "Currency", "text"),
                ("state", "Status", "text"),
                ("created", "Created", "text"),
            ],
            query: Some(
                "WITH items AS(SELECT c.id,c.organization_id,(c.amount_minor::numeric/100)::text AS amount,c.currency,'Subscription: '||c.state AS state,c.created_at FROM commercial_checkouts c UNION ALL SELECT t.id,t.organization_id,(t.amount_raw/1000000)::text,'USDC ('||t.network||')',t.kind||': '||t.state,t.created_at FROM native_transfers t UNION ALL SELECT p.id,p.organization_id,(p.amount_raw/1000000)::text,'USDC ('||r.network||')','Checkout order',p.created_at FROM native_payment_orders p JOIN native_receiving_accounts r ON r.id=p.receiving_id AND r.organization_id=p.organization_id) SELECT jsonb_build_object('id',i.id::text,'organization',o.name,'amount',i.amount,'currency',i.currency,'state',i.state,'created',i.created_at::text)::text FROM items i JOIN organizations o ON o.id=i.organization_id ORDER BY i.created_at DESC,i.id LIMIT 50",
            ),
            count: Some(
                "SELECT (SELECT count(*) FROM commercial_checkouts)+(SELECT count(*) FROM native_transfers)+(SELECT count(*) FROM native_payment_orders)",
            ),
            note: "Subscription charges and native USDC requests remain distinct. A checkout order is not payment evidence; its customer payment view retains partial, late and overpayment states. No customer signing authority is granted by this view.",
        },
        "billing" => View {
            title: "Billing & Revenue",
            description: "Verified subscription payment receipts, with exact original currencies.",
            columns: &[
                ("id", "Receipt", "text"),
                ("organization", "Organization", "text"),
                ("amount", "Verified amount", "money"),
                ("currency", "Currency", "text"),
                ("state", "Purchase status", "text"),
                ("verified", "Verified", "text"),
            ],
            query: Some(
                "SELECT jsonb_build_object('id',r.id::text,'organization',o.name,'amount',r.amount_minor::text,'currency',r.currency,'state',c.state,'verified',r.verified_at::text)::text FROM commercial_payment_receipts r JOIN commercial_checkouts c ON c.id=r.checkout_id JOIN organizations o ON o.id=r.organization_id ORDER BY r.verified_at DESC,r.id LIMIT 50",
            ),
            count: Some("SELECT count(*) FROM commercial_payment_receipts"),
            note: "Receipts are payment evidence, not recognized revenue or settlement balances. A paid initial term does not establish a verified recurring subscription.",
        },
        "outcomes" => View {
            title: "Outcomes & Recovery",
            description: "Unaccepted provider setups and uncertain wallet enrollments requiring reconciliation.",
            columns: &[
                ("id", "Original request", "text"),
                ("organization", "Organization", "text"),
                ("kind", "Workflow", "text"),
                ("state", "State", "text"),
                ("created", "Recorded", "text"),
            ],
            query: Some(
                "WITH items AS (SELECT d.checkout_id AS id,d.organization_id,'Subscription renewal setup'::text AS kind,d.state,d.dispatch_at AS created FROM commercial_subscription_dispatches d WHERE d.state IN ('dispatching','unknown') UNION ALL SELECT n.id,n.organization_id,'Wallet enrollment',n.state,n.created_at FROM native_wallet_enrollments n WHERE n.state IN ('awaiting_manual_approval','unknown_outcome','quarantined','dispatching') UNION ALL SELECT t.id,t.organization_id,'Native USDC transfer',t.state,t.created_at FROM native_transfers t WHERE t.state IN ('signing','signing_unknown','dispatching','unknown_outcome')) SELECT jsonb_build_object('id',i.id::text,'organization',o.name,'kind',i.kind,'state',i.state,'created',i.created::text)::text FROM items i JOIN organizations o ON o.id=i.organization_id ORDER BY i.created DESC,i.id LIMIT 50",
            ),
            count: Some(
                "SELECT (SELECT count(*) FROM commercial_subscription_dispatches WHERE state IN ('dispatching','unknown'))+(SELECT count(*) FROM native_wallet_enrollments WHERE state IN ('awaiting_manual_approval','unknown_outcome','quarantined','dispatching'))+(SELECT count(*) FROM native_transfers WHERE state IN ('signing','signing_unknown','dispatching','unknown_outcome'))",
            ),
            note: "Original outcomes are retained. An uncertain or rejected provider result never authorizes another creation or movement of funds. Recovery execution is a separate capability.",
        },
        "support" => View {
            title: "Support & Incidents",
            description: "Website request delivery and follow-up queue metadata.",
            columns: &[
                ("id", "Request", "text"),
                ("state", "Delivery state", "text"),
                ("result", "Last delivery result", "text"),
                ("attempts", "Attempts", "text"),
                ("created", "Received", "text"),
            ],
            query: Some(
                "SELECT jsonb_build_object('id',id::text,'state',state,'result',last_code,'attempts',attempts::text,'created',created_at::text)::text FROM website_beta_requests ORDER BY created_at DESC,id LIMIT 50",
            ),
            count: Some("SELECT count(*) FROM website_beta_requests"),
            note: "Request contents are delivered through the existing email workflow. Incident management and support-ticket actions are not connected; no incident status is inferred from delivery metadata.",
        },
        "audit" => View {
            title: "Audit & Security",
            description: "Retained identity and administrative audit events.",
            columns: &[
                ("id", "Sequence", "text"),
                ("action", "Event", "text"),
                ("actor", "Actor", "text"),
                ("organization", "Workspace", "text"),
                ("created", "Recorded", "text"),
            ],
            query: Some(
                "SELECT jsonb_build_object('id',sequence::text,'action',action,'actor',actor_id::text,'organization',coalesce(organization_id::text,'Platform'),'created',created_at::text)::text FROM iam_audit ORDER BY sequence DESC LIMIT 50",
            ),
            count: Some("SELECT count(*) FROM iam_audit"),
            note: "Events are append-only. Secret payloads, MFA material, browser sessions and provider credentials are never included in this projection.",
        },
        "wallets" => View {
            title: "Wallets & Signing",
            description: "Customer-bound native testnet wallet accounts.",
            columns: &[
                ("id", "Wallet", "text"),
                ("organization", "Organization", "text"),
                ("network", "Network", "text"),
                ("address", "Public address", "text"),
                ("state", "Status", "text"),
                ("observation", "Balance check", "text"),
                ("last_attempt", "Last checked", "text"),
                ("created", "Created", "text"),
            ],
            query: Some(
                "SELECT jsonb_build_object('id',w.id::text,'organization',o.name,'network',w.network,'address',w.address,'state',CASE e.state WHEN 'connected' THEN 'Connected' ELSE 'Needs review' END,'observation',CASE p.last_result WHEN 'observed' THEN 'Observed' WHEN 'provider_deferred' THEN 'Retry scheduled' WHEN 'control_changed' THEN 'Control review required' WHEN 'binding_changed' THEN 'Control review required' ELSE 'Not checked' END,'last_attempt',coalesce(p.last_attempt_at::text,'Not checked'),'created',w.created_at::text)::text FROM native_wallet_accounts w JOIN organizations o ON o.id=w.organization_id JOIN native_wallet_enrollments e ON e.id=w.enrollment_id AND e.organization_id=w.organization_id LEFT JOIN native_wallet_polling p ON p.wallet_id=w.id AND p.organization_id=w.organization_id ORDER BY w.created_at DESC,w.id LIMIT 50",
            ),
            count: Some("SELECT count(*) FROM native_wallet_accounts"),
            note: "Only genuine native accounts appear. Signing keys, customer passkeys and provider authorization credentials are excluded. Viewing a wallet grants no signing authority.",
        },
        "infrastructure" => View {
            title: "Infrastructure",
            description: "Database reachability and retained application queue measurements.",
            columns: &[
                ("id", "Component", "text"),
                ("state", "Observation", "text"),
                ("value", "Value", "text"),
            ],
            query: Some(
                "SELECT jsonb_build_object('id','Database','state','Reachable','value','Query completed')::text UNION ALL SELECT jsonb_build_object('id','Applied migrations','state','Measured','value',count(*)::text)::text FROM _sqlx_migrations WHERE success UNION ALL SELECT jsonb_build_object('id','Email delivery queue','state','Queued requests','value',count(*)::text)::text FROM iam_mail_outbox WHERE delivered_at IS NULL UNION ALL SELECT jsonb_build_object('id',v.label,'state',CASE WHEN h.observed_at IS NULL THEN 'Not observed' WHEN h.observed_at<clock_timestamp()-interval '90 seconds' THEN 'Stale' WHEN NOT h.last_check_success THEN 'Degraded' ELSE 'Healthy' END,'value',coalesce(h.detail_code||' at '||to_char(h.observed_at AT TIME ZONE 'UTC','YYYY-MM-DD HH24:MI:SS')||' UTC','No heartbeat received'))::text FROM (VALUES ('payment-worker','Payment worker'),('mail-worker','Mail worker'),('native-observer','Native observer')) v(service,label) LEFT JOIN service_heartbeats h ON h.service=v.service AND h.environment='staging' UNION ALL SELECT jsonb_build_object('id','Wallet approvals','state','Measured','value',count(*)::text)::text FROM native_wallet_enrollments WHERE state='awaiting_manual_approval' UNION ALL SELECT jsonb_build_object('id','Uncertain provider requests','state','Measured','value',((SELECT count(*) FROM commercial_subscription_dispatches WHERE state IN ('dispatching','unknown'))+(SELECT count(*) FROM native_wallet_enrollments WHERE state IN ('dispatching','unknown_outcome'))+(SELECT count(*) FROM turnkey_oneoff_creations g WHERE state='unknown' AND NOT EXISTS(SELECT 1 FROM turnkey_oneoff_resolutions r WHERE r.attempt_id=g.id)))::text)::text UNION ALL SELECT jsonb_build_object('id','Approval watchdog','state',CASE WHEN max(observed_at)>clock_timestamp()-interval '30 seconds' THEN 'Healthy' WHEN max(observed_at) IS NULL THEN 'Not observed' ELSE 'Stale' END,'value',coalesce(to_char(max(observed_at) AT TIME ZONE 'UTC','YYYY-MM-DD HH24:MI:SS')||' UTC','No heartbeat received'))::text FROM turnkey_oneoff_watchdog_ticks",
            ),
            count: Some("SELECT 9::bigint"),
            note: "Worker status uses actual poll heartbeats and becomes stale after 90 seconds. Provider checks remain separate. CPU, memory, indexer lag and backup success are not inferred.",
        },
        "risk" => View {
            title: "Risk Intelligence",
            description: "Customer screening signals and investigation cases.",
            columns: &[
                ("id", "Case", "text"),
                ("organization", "Organization", "text"),
                ("severity", "Severity", "text"),
                ("state", "Disposition", "text"),
            ],
            query: None,
            count: None,
            note: "A provider connection alone does not establish customer screening. Genuine customer risk-case processing is not connected; no scores, clearances or synthetic cases are displayed.",
        },
        "compliance" => View {
            title: "Compliance & KYB",
            description: "Customer verification and screening review records.",
            columns: &[
                ("id", "Review", "text"),
                ("organization", "Organization", "text"),
                ("stage", "Stage", "text"),
                ("state", "Status", "text"),
            ],
            query: None,
            count: None,
            note: "Genuine screening and KYB review processing is not connected. Prototype cases and synthetic onboarding records are excluded. No customer is shown as approved without verified evidence.",
        },
        _ => return Err(missing()),
    };
    let mut rows = Vec::new();
    if let Some(query) = view.query {
        let raw: Vec<String> = db::query_scalar(query).fetch_all(&mut *conn).await?;
        for item in raw {
            rows.push(serde_json::from_str::<Value>(&item).map_err(|_| internal())?);
        }
    }
    let total = match view.count {
        Some(query) => Some(
            db::query_scalar::<_, i64>(query)
                .fetch_one(&mut *conn)
                .await?,
        ),
        None => None,
    };
    let columns: Vec<Value> = view
        .columns
        .iter()
        .map(|(key, label, kind)| json!({"key":key,"label":label,"kind":kind}))
        .collect();
    Ok(
        json!({"section":id,"title":view.title,"description":view.description,"environment":config.environment,"data_state":if view.query.is_some(){"available"}else{"not_connected"},"columns":columns,"rows":rows,"total_count":total,"limit":50,"note":view.note,"administrative_writes_enabled":false,"financial_execution_enabled":false}),
    )
}
