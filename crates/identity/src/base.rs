use super::*;
use azums_base::{self as codec, Page};
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Create {
    name: String,
    anchor_block: u64,
    anchor_hash: String,
    watch_addresses: Vec<String>,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Control {
    expected_control_revision: i64,
    paused: bool,
}

pub(super) async fn route(
    conn: &mut PgConnection,
    a: signers::Actor<'_>,
    method: &Method,
    rest: &[&str],
    headers: &HeaderMap,
    body: Value,
) -> Result<Reply> {
    if !matches!(a.environment, "local" | "sandbox") {
        return Err(denied("RPC fixtures restricted to development"));
    }
    if rest == ["base-indexer", "examples"] && method == Method::GET {
        return Ok(ok(codec::examples().map_err(bad)?));
    }
    if rest == ["base-indexer", "capabilities"] && method == Method::GET {
        return Ok(ok(
            json!({"source_mode":"rpc_shaped_fixture","assets":["USDC_BASE"],"formats":["erc20_transfer_logs","positive_receipts","sender_nonce_history"],"transaction_signature_verified":false,"receipt_proof_verified":false,"l1_derivation_verified":false,"live_mempool_observation":false,"independent_rpc_providers":false,"live_ingestion":false,"customer_address_ownership_verified":false,"deposit_credited":false,"live_deposits_enabled":false,"fixture_body_limit":1048576}),
        ));
    }
    if rest == ["base-indexer", "streams"] && method == Method::POST {
        let input: Create = parse(body)?;
        let label = name(&input.name)?;
        codec::hex(&input.anchor_hash, 32).map_err(bad)?;
        if input.anchor_block > i64::MAX as u64
            || input.watch_addresses.is_empty()
            || input.watch_addresses.len() > 16
        {
            return Err(bad(
                "bounded anchor and 1-16 public fixture token accounts required",
            ));
        }
        let mut seen = std::collections::BTreeSet::new();
        for key in &input.watch_addresses {
            codec::address(key).map_err(bad)?;
            if !seen.insert(key.to_ascii_lowercase()) {
                return Err(bad("duplicate watched token account"));
            }
        }
        let watch_addresses: Vec<_> = input
            .watch_addresses
            .iter()
            .map(|s| s.to_ascii_lowercase())
            .collect();
        let id = Uuid::new_v4();
        db::query("INSERT INTO base_fixture_streams(id,organization_id,environment,name,watch_accounts,anchor_block,anchor_hash,current_block,current_hash,created_by,request_id) VALUES($1,$2,$3,$4,$5::jsonb,$6,$7,$6,$7,$8,$9)").bind(id).bind(a.org).bind(a.environment).bind(label).bind(serde_json::to_string(&watch_addresses).map_err(|_|internal())?).bind(input.anchor_block as i64).bind(input.anchor_hash.to_ascii_lowercase()).bind(a.user).bind(a.request).execute(&mut *conn).await?;
        audit(
            conn,
            Some(a.org),
            a.user,
            "base.fixture_stream_created",
            id,
            a.request,
            json!({"source_mode":"rpc_shaped_fixture","ownership_verified":false}),
        )
        .await?;
        return Ok(created(
            json!({"stream_id":id,"revision":0,"source_mode":"rpc_shaped_fixture","live_ingestion":false,"deposit_credited":false}),
        ));
    }
    if method == Method::GET
        && (rest == ["base-indexer", "streams"] || rest.len() == 3 && rest[1] == "streams")
    {
        let target = rest.get(2).map(|v| uid(v)).transpose()?;
        let rows=db::query("SELECT s.id,s.name,s.watch_accounts::text,s.anchor_block,s.anchor_hash,s.current_block,s.current_hash,s.finalized_block,s.safe_block,s.revision,s.paused,s.control_revision,s.last_error,(SELECT count(*) FROM base_fixture_inclusions i JOIN base_fixture_blocks b USING(organization_id,stream_id,blockhash) WHERE i.organization_id=s.organization_id AND i.stream_id=s.id AND b.active) AS canonical_events FROM base_fixture_streams s WHERE s.organization_id=$1 AND ($2::uuid IS NULL OR s.id=$2) ORDER BY s.created_at DESC,s.id DESC LIMIT 50").bind(a.org).bind(target).fetch_all(conn).await?;
        if target.is_some() && rows.is_empty() {
            return Err(missing());
        }
        let mut streams = vec![];
        for r in rows {
            streams.push(json!({"id":r.try_get::<Uuid,_>("id")?,"name":r.try_get::<String,_>("name")?,"watch_addresses":serde_json::from_str::<Value>(&r.try_get::<String,_>("watch_accounts")?).map_err(|_|internal())?,"anchor_block":r.try_get::<i64,_>("anchor_block")?,"anchor_hash":r.try_get::<String,_>("anchor_hash")?,"current_block":r.try_get::<i64,_>("current_block")?,"current_hash":r.try_get::<String,_>("current_hash")?,"finalized_block":r.try_get::<Option<i64>,_>("finalized_block")?,"safe_block":r.try_get::<Option<i64>,_>("safe_block")?,"revision":r.try_get::<i64,_>("revision")?,"paused":r.try_get::<bool,_>("paused")?,"control_revision":r.try_get::<i64,_>("control_revision")?,"last_error":r.try_get::<Option<String>,_>("last_error")?,"canonical_events":r.try_get::<i64,_>("canonical_events")?,"source_mode":"rpc_shaped_fixture","transaction_signature_verified":false,"deposit_credited":false,"live_ingestion":false}));
        }
        return Ok(ok(
            json!({"streams":streams,"limit":50,"live_deposits_enabled":false}),
        ));
    }
    if rest.len() == 3 && rest[1] == "pages" && method == Method::GET {
        let id = uid(rest[2])?;
        let row=db::query("SELECT id,stream_id,state,error_code,result::text,input_digest FROM base_fixture_pages WHERE organization_id=$1 AND id=$2").bind(a.org).bind(id).fetch_optional(conn).await?.ok_or_else(missing)?;
        return Ok(ok(page_view(&row)?));
    }
    if rest.len() == 4 && rest[1] == "streams" {
        let stream = uid(rest[2])?;
        let row=db::query("SELECT revision,paused,control_revision FROM base_fixture_streams WHERE organization_id=$1 AND id=$2 FOR UPDATE").bind(a.org).bind(stream).fetch_optional(&mut *conn).await?.ok_or_else(missing)?;
        match (rest[3], method) {
            ("control", m) if m == Method::POST => {
                let input: Control = parse(body)?;
                if row.try_get::<i64, _>("control_revision")? != input.expected_control_revision {
                    return Err(conflict("stream control revision changed"));
                }
                db::query("UPDATE base_fixture_streams SET paused=$1,control_revision=control_revision+1,updated_at=now() WHERE organization_id=$2 AND id=$3").bind(input.paused).bind(a.org).bind(stream).execute(&mut *conn).await?;
                audit(
                    conn,
                    Some(a.org),
                    a.user,
                    "base.fixture_control",
                    stream,
                    a.request,
                    json!({"paused":input.paused}),
                )
                .await?;
                return Ok(ok(
                    json!({"paused":input.paused,"control_revision":input.expected_control_revision+1}),
                ));
            }
            ("pages", m) if m == Method::POST => {
                let page: Page = parse(body)?;
                let encoded = serde_json::to_string(&page).map_err(|_| internal())?;
                let input_digest = codec::digest(&page).map_err(bad)?;
                let key = headers
                    .get("idempotency-key")
                    .and_then(|v| v.to_str().ok())
                    .filter(|v| {
                        (8..=80).contains(&v.len())
                            && v.bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
                    })
                    .ok_or_else(|| bad("safe Idempotency-Key required"))?;
                let key_hash = crypto::hash(key);
                let prior=db::query("SELECT id,input_digest FROM base_fixture_pages WHERE organization_id=$1 AND stream_id=$2 AND idempotency_hash=$3").bind(a.org).bind(stream).bind(&key_hash).fetch_optional(&mut *conn).await?;
                if let Some(prior) = prior {
                    if prior.try_get::<String, _>("input_digest")? != input_digest {
                        return Err(conflict("page key binds different source evidence"));
                    }
                    return Ok(ok(
                        json!({"page_id":prior.try_get::<Uuid,_>("id")?,"replayed":true}),
                    ));
                }
                page.validate().map_err(bad)?;
                if row.try_get::<i64, _>("revision")? != page.expected_revision {
                    return Err(conflict("stream data revision changed"));
                }
                let pending:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM base_fixture_pages WHERE organization_id=$1 AND stream_id=$2 AND state='queued')").bind(a.org).bind(stream).fetch_one(&mut *conn).await?;
                if pending {
                    return Err(conflict("one pending page per stream; inspect its outcome"));
                }
                let id = Uuid::new_v4();
                db::query("INSERT INTO base_fixture_pages(id,organization_id,stream_id,idempotency_hash,input_digest,payload,created_by,actor_key_id,request_id) VALUES($1,$2,$3,$4,$5,$6::jsonb,$7,$8,$9)").bind(id).bind(a.org).bind(stream).bind(key_hash).bind(input_digest).bind(encoded).bind(a.user).bind(a.key).bind(a.request).execute(&mut *conn).await?;
                audit(
                    conn,
                    Some(a.org),
                    a.user,
                    "base.fixture_page_queued",
                    id,
                    a.request,
                    json!({"stream_id":stream,"mode":page.mode,"actor_key_id":a.key}),
                )
                .await?;
                return Ok(Reply {
                    status: StatusCode::ACCEPTED,
                    body: json!({"page_id":id,"state":"queued","source_mode":"rpc_shaped_fixture"}),
                    cookie: None,
                });
            }
            ("pages", m) if m == Method::GET => {
                let rows=db::query("SELECT id,stream_id,state,error_code,result::text,input_digest FROM base_fixture_pages WHERE organization_id=$1 AND stream_id=$2 ORDER BY created_at DESC,id DESC LIMIT 100").bind(a.org).bind(stream).fetch_all(conn).await?;
                return Ok(ok(
                    json!({"pages":rows.iter().map(page_view).collect::<Result<Vec<_>>>()?,"limit":100}),
                ));
            }
            ("transactions", m) if m == Method::GET => {
                let rows=db::query("SELECT t.observation::text,t.blockhash,b.block_number,b.active,b.finality,COALESCE((SELECT jsonb_agg(x.transaction_hash ORDER BY x.transaction_hash) FROM base_fixture_transactions x JOIN base_fixture_blocks c USING(organization_id,stream_id,blockhash) WHERE x.organization_id=t.organization_id AND x.stream_id=t.stream_id AND x.sender=t.sender AND x.nonce=t.nonce AND c.active AND x.transaction_hash<>t.transaction_hash),'[]'::jsonb)::text AS replaced_by FROM base_fixture_transactions t JOIN base_fixture_blocks b USING(organization_id,stream_id,blockhash) WHERE t.organization_id=$1 AND t.stream_id=$2 ORDER BY b.block_number DESC,t.transaction_hash LIMIT 200").bind(a.org).bind(stream).fetch_all(conn).await?;
                let mut values = vec![];
                for r in rows {
                    let mut v: Value =
                        serde_json::from_str(&r.try_get::<String, _>("observation")?)
                            .map_err(|_| internal())?;
                    v["blockhash"] = json!(r.try_get::<String, _>("blockhash")?);
                    v["block_number"] = json!(r.try_get::<i64, _>("block_number")?);
                    v["canonical"] = json!(r.try_get::<bool, _>("active")?);
                    v["state"] = json!(if r.try_get::<bool, _>("active")? {
                        r.try_get::<String, _>("finality")?
                    } else {
                        "orphaned_fixture".into()
                    });
                    v["replaced_by"] =
                        serde_json::from_str(&r.try_get::<String, _>("replaced_by")?)
                            .map_err(|_| internal())?;
                    v["transaction_signature_verified"] = json!(false);
                    v["replacement_scope"] = json!("same_sender_nonce_in_fixture_branch_history");
                    values.push(v);
                }
                return Ok(ok(
                    json!({"transactions":values,"limit":200,"live_mempool_observation":false}),
                ));
            }
            ("events", m) if m == Method::GET => {
                let watch: String=db::query_scalar("SELECT watch_accounts::text FROM base_fixture_streams WHERE organization_id=$1 AND id=$2").bind(a.org).bind(stream).fetch_one(&mut *conn).await?;
                let watch: Vec<String> = serde_json::from_str(&watch).map_err(|_| internal())?;
                let rows=db::query("SELECT i.event::text,b.block_number,b.blockhash,b.active,b.finality FROM base_fixture_inclusions i JOIN base_fixture_blocks b USING(organization_id,stream_id,blockhash) WHERE i.organization_id=$1 AND i.stream_id=$2 ORDER BY b.block_number DESC,i.event_key LIMIT 200").bind(a.org).bind(stream).fetch_all(conn).await?;
                let mut events = vec![];
                for r in rows {
                    let mut event: Value = serde_json::from_str(&r.try_get::<String, _>("event")?)
                        .map_err(|_| internal())?;
                    let incoming = watch.iter().any(|v| event["recipient"] == *v);
                    event["direction"] = json!(if incoming { "incoming" } else { "outgoing" });
                    event["block_number"] = json!(r.try_get::<i64, _>("block_number")?);
                    event["blockhash"] = json!(r.try_get::<String, _>("blockhash")?);
                    event["canonical"] = json!(r.try_get::<bool, _>("active")?);
                    event["state"] = json!(if r.try_get::<bool, _>("active")? {
                        r.try_get::<String, _>("finality")?
                    } else {
                        "orphaned_fixture".into()
                    });
                    event["source_mode"] = json!("rpc_shaped_fixture");
                    event["transaction_signature_verified"] = json!(false);
                    event["deposit_credited"] = json!(false);
                    events.push(event);
                }
                return Ok(ok(
                    json!({"events":events,"limit":200,"customer_attribution_verified":false,"live_deposits_enabled":false}),
                ));
            }
            _ => {}
        }
    }
    Err(missing())
}
fn page_view(r: &db::postgres::PgRow) -> Result<Value> {
    let result: Option<String> = r.try_get("result")?;
    Ok(
        json!({"id":r.try_get::<Uuid,_>("id")?,"stream_id":r.try_get::<Uuid,_>("stream_id")?,"state":r.try_get::<String,_>("state")?,"error_code":r.try_get::<Option<String>,_>("error_code")?,"result":result.map(|v|serde_json::from_str::<Value>(&v)).transpose().map_err(|_|internal())?,"input_digest":r.try_get::<String,_>("input_digest")?,"source_mode":"rpc_shaped_fixture","deposit_credited":false}),
    )
}

async fn promote(
    conn: &mut PgConnection,
    org: Uuid,
    stream: Uuid,
    height: i64,
    level: &str,
) -> Result<()> {
    let current:Option<String>=db::query_scalar("SELECT finality FROM base_fixture_blocks WHERE organization_id=$1 AND stream_id=$2 AND block_number=$3 AND active").bind(org).bind(stream).bind(height).fetch_optional(&mut *conn).await?;
    if current
        .as_deref()
        .is_some_and(|v| codec::rank(v) > codec::rank(level))
    {
        return Err(conflict("fixture_finality_downgrade"));
    }
    db::query("UPDATE base_fixture_blocks SET finality=$4 WHERE organization_id=$1 AND stream_id=$2 AND active AND block_number<=$3 AND (finality='unsafe_fixture' OR ($4='finalized_fixture' AND finality='safe_fixture'))").bind(org).bind(stream).bind(height).bind(level).execute(conn).await?;
    Ok(())
}
async fn apply(conn: &mut PgConnection, org: Uuid, stream: Uuid, page: &Page) -> Result<Value> {
    let state=db::query("SELECT revision,anchor_block,anchor_hash,current_block,current_hash,finalized_block,safe_block,watch_accounts::text FROM base_fixture_streams WHERE organization_id=$1 AND id=$2").bind(org).bind(stream).fetch_one(&mut *conn).await?;
    let revision: i64 = state.try_get("revision")?;
    if revision != page.expected_revision {
        return Err(conflict("page_revision_changed"));
    }
    let mut head: i64 = state.try_get("current_block")?;
    let mut hash: String = state.try_get("current_hash")?;
    let mut finalized: Option<i64> = state.try_get("finalized_block")?;
    let mut safe: Option<i64> = state.try_get("safe_block")?;
    let watch: Vec<String> = serde_json::from_str(&state.try_get::<String, _>("watch_accounts")?)
        .map_err(|_| internal())?;
    let blocks = page.parse().map_err(bad)?;
    if page.mode == "reorg" {
        if (page.anchor_block as i64) < finalized.unwrap_or(state.try_get("anchor_block")?) {
            return Err(conflict("cannot_rewind_finalized_ancestry"));
        }
        let initial = page.anchor_block as i64 == state.try_get::<i64, _>("anchor_block")?
            && page.anchor_hash == state.try_get::<String, _>("anchor_hash")?;
        let existing:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM base_fixture_blocks WHERE organization_id=$1 AND stream_id=$2 AND block_number=$3 AND blockhash=$4 AND active)").bind(org).bind(stream).bind(page.anchor_block as i64).bind(&page.anchor_hash).fetch_one(&mut *conn).await?;
        if !initial && !existing {
            return Err(conflict("rewind_anchor_not_canonical"));
        }
        db::query("UPDATE base_fixture_blocks SET active=false WHERE organization_id=$1 AND stream_id=$2 AND active AND block_number>$3").bind(org).bind(stream).bind(page.anchor_block as i64).execute(&mut *conn).await?;
        safe = if !initial && safe.is_some_and(|s| s > page.anchor_block as i64) {
            Some(page.anchor_block as i64)
        } else {
            safe.filter(|s| *s <= page.anchor_block as i64)
        };
        head = page.anchor_block as i64;
        hash = page.anchor_hash.clone();
    } else if page.anchor_block as i64 != head || page.anchor_hash != hash {
        return Err(conflict("checkpoint_anchor_mismatch"));
    }
    let mut inserted = 0_i64;
    for block in blocks {
        if page.mode == "promote" {
            if codec::rank(&block.finality) == 0 || block.number as i64 > head {
                return Err(bad("finalization_requires_matching_rooted_fixture"));
            }
            let digest:Option<String>=db::query_scalar("SELECT content_digest FROM base_fixture_blocks WHERE organization_id=$1 AND stream_id=$2 AND blockhash=$3 AND block_number=$4 AND active").bind(org).bind(stream).bind(&block.blockhash).bind(block.number as i64).fetch_optional(&mut *conn).await?;
            if digest.as_deref() != Some(&block.content_digest) {
                return Err(conflict("finalization_content_changed"));
            }
            promote(conn, org, stream, block.number as i64, &block.finality).await?;
            safe = Some(safe.unwrap_or(0).max(block.number as i64));
            if block.finality == "finalized_fixture" {
                finalized = Some(finalized.unwrap_or(0).max(block.number as i64));
            }
            continue;
        }
        if block.parent_number as i64 != head || block.parent_hash != hash {
            return Err(conflict("source_gap_or_parent_mismatch"));
        }
        let prior:Option<String>=db::query_scalar("SELECT content_digest FROM base_fixture_blocks WHERE organization_id=$1 AND stream_id=$2 AND blockhash=$3").bind(org).bind(stream).bind(&block.blockhash).fetch_optional(&mut *conn).await?;
        if prior.as_ref().is_some_and(|v| v != &block.content_digest) {
            return Err(conflict("block_hash_reused_with_changed_content"));
        }
        let page_id:Uuid=db::query_scalar("SELECT id FROM base_fixture_pages WHERE organization_id=$1 AND stream_id=$2 AND state='queued'").bind(org).bind(stream).fetch_one(&mut *conn).await?;
        db::query("INSERT INTO base_fixture_blocks(organization_id,stream_id,blockhash,block_number,parent_number,parent_hash,content_digest,decoded_block,finality,first_page_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8::jsonb,$9,$10) ON CONFLICT(organization_id,stream_id,blockhash) DO UPDATE SET active=true,finality=excluded.finality").bind(org).bind(stream).bind(&block.blockhash).bind(block.number as i64).bind(block.parent_number as i64).bind(&block.parent_hash).bind(&block.content_digest).bind(serde_json::to_string(&block).map_err(|_|internal())?).bind(&block.finality).bind(page_id).execute(&mut *conn).await?;
        for observation in &block.transactions {
            let has_conflict:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM base_fixture_transactions t JOIN base_fixture_blocks b USING(organization_id,stream_id,blockhash) WHERE t.organization_id=$1 AND t.stream_id=$2 AND b.active AND t.blockhash<>$3 AND (t.transaction_hash=$4 OR (t.sender=$5 AND t.nonce=$6)))").bind(org).bind(stream).bind(&block.blockhash).bind(&observation.transaction_hash).bind(&observation.sender).bind(&observation.nonce).fetch_one(&mut *conn).await?;
            if has_conflict {
                return Err(conflict("canonical_sender_nonce_conflict"));
            }
            db::query("INSERT INTO base_fixture_transactions(organization_id,stream_id,blockhash,transaction_hash,sender,nonce,observation) VALUES($1,$2,$3,$4,$5,$6,$7::jsonb) ON CONFLICT DO NOTHING").bind(org).bind(stream).bind(&block.blockhash).bind(&observation.transaction_hash).bind(&observation.sender).bind(&observation.nonce).bind(serde_json::to_string(observation).map_err(|_|internal())?).execute(&mut *conn).await?;
        }
        for event in &block.transfers {
            if !watch.contains(&event.sender) && !watch.contains(&event.recipient) {
                continue;
            }
            let existing=db::query("SELECT i.event::text,i.blockhash,b.active FROM base_fixture_inclusions i JOIN base_fixture_blocks b USING(organization_id,stream_id,blockhash) WHERE i.organization_id=$1 AND i.stream_id=$2 AND i.event_key=$3").bind(org).bind(stream).bind(&event.event_key).fetch_all(&mut *conn).await?;
            for row in existing {
                if row.try_get::<bool, _>("active")?
                    && row.try_get::<String, _>("blockhash")? != block.blockhash
                {
                    return Err(conflict("instruction_already_in_canonical_branch"));
                }
            }
            let changed=db::query("INSERT INTO base_fixture_inclusions(organization_id,stream_id,blockhash,event_key,event) VALUES($1,$2,$3,$4,$5::jsonb) ON CONFLICT DO NOTHING").bind(org).bind(stream).bind(&block.blockhash).bind(&event.event_key).bind(serde_json::to_string(event).map_err(|_|internal())?).execute(&mut *conn).await?;
            inserted += changed.rows_affected() as i64;
        }
        head = block.number as i64;
        hash = block.blockhash;
        if codec::rank(&block.finality) > 0 {
            promote(conn, org, stream, head, &block.finality).await?;
            safe = Some(safe.unwrap_or(0).max(head));
            if block.finality == "finalized_fixture" {
                finalized = Some(finalized.unwrap_or(0).max(head));
            }
        }
    }
    db::query("UPDATE base_fixture_streams SET current_block=$1,current_hash=$2,finalized_block=$3,safe_block=$6,revision=revision+1,last_error=NULL,updated_at=now() WHERE organization_id=$4 AND id=$5").bind(head).bind(hash).bind(finalized).bind(org).bind(stream).bind(safe).execute(conn).await?;
    Ok(
        json!({"inserted_inclusions":inserted,"current_block":head,"finalized_block":finalized,"safe_block":safe,"revision":revision+1,"deposit_credited":false,"source_mode":"rpc_shaped_fixture"}),
    )
}
pub async fn tick(pool: &PgPool, environment: &str) -> std::result::Result<(), &'static str> {
    let candidate:Option<Uuid>=db::query_scalar("SELECT p.organization_id FROM base_fixture_pages p JOIN base_fixture_streams s ON s.id=p.stream_id AND s.organization_id=p.organization_id WHERE s.environment=$1 AND NOT s.paused AND p.state='queued' ORDER BY p.created_at LIMIT 1").bind(environment).fetch_optional(pool).await.map_err(|_|"base_candidate")?;
    let Some(org) = candidate else { return Ok(()) };
    let mut tx = pool.begin().await.map_err(|_| "base_begin")?;
    let active: bool =
        db::query_scalar("SELECT status='active' FROM organizations WHERE id=$1 FOR UPDATE")
            .bind(org)
            .fetch_one(&mut *tx)
            .await
            .map_err(|_| "base_org_lock")?;
    let row=db::query("SELECT p.id,p.stream_id,p.payload::text,p.created_by,p.actor_key_id,p.request_id,EXISTS(SELECT 1 FROM iam_memberships m JOIN iam_users u ON u.id=m.user_id WHERE m.organization_id=p.organization_id AND m.user_id=p.created_by AND m.active AND m.role IN ('owner','admin','developer','operator') AND u.email_verified AND u.mfa_cipher IS NOT NULL) AND (p.actor_key_id IS NULL OR EXISTS(SELECT 1 FROM iam_api_keys k WHERE k.id=p.actor_key_id AND k.created_by=p.created_by AND k.organization_id=p.organization_id AND k.revoked_at IS NULL AND k.expires_at>now() AND k.scopes @> ARRAY['organization:read','base:read','base:write'])) AS authorized FROM base_fixture_pages p JOIN base_fixture_streams s ON s.organization_id=p.organization_id AND s.id=p.stream_id WHERE p.organization_id=$1 AND p.state='queued' AND NOT s.paused ORDER BY p.created_at FOR UPDATE OF p,s SKIP LOCKED LIMIT 1").bind(org).fetch_optional(&mut *tx).await.map_err(|_|"base_page_lock")?;
    let Some(row) = row else {
        tx.commit().await.map_err(|_| "base_empty")?;
        return Ok(());
    };
    let id: Uuid = row.try_get("id").map_err(|_| "base_page_id")?;
    let stream: Uuid = row.try_get("stream_id").map_err(|_| "base_stream_id")?;
    db::query("SAVEPOINT base_apply")
        .execute(&mut *tx)
        .await
        .map_err(|_| "base_savepoint")?;
    let outcome = if !active
        || !row
            .try_get::<bool, _>("authorized")
            .map_err(|_| "base_auth")?
    {
        Err(denied("page_authorization_changed"))
    } else {
        match serde_json::from_str::<Page>(
            &row.try_get::<String, _>("payload")
                .map_err(|_| "base_payload")?,
        ) {
            Ok(page) => apply(&mut tx, org, stream, &page).await,
            Err(_) => Err(bad("persisted_page_invalid")),
        }
    };
    let (state, reason, result) = match outcome {
        Ok(value) => ("applied", None, Some(value)),
        Err(error) => {
            db::query("ROLLBACK TO SAVEPOINT base_apply")
                .execute(&mut *tx)
                .await
                .map_err(|_| "base_rollback")?;
            db::query("UPDATE base_fixture_streams SET last_error=$1,updated_at=now() WHERE organization_id=$2 AND id=$3").bind(error.1).bind(org).bind(stream).execute(&mut *tx).await.map_err(|_|"base_rejection")?;
            ("rejected", Some(error.1), None)
        }
    };
    db::query("UPDATE base_fixture_pages SET state=$1,error_code=$2,result=$3::jsonb,processed_at=now() WHERE organization_id=$4 AND id=$5").bind(state).bind(reason).bind(result.map(|v|v.to_string())).bind(org).bind(id).execute(&mut *tx).await.map_err(|_|"base_result")?;
    audit(&mut tx,Some(org),row.try_get("created_by").map_err(|_|"base_actor")?,"base.fixture_page_processed",id,row.try_get("request_id").map_err(|_|"base_request")?,json!({"stream_id":stream,"state":state,"actor_key_id":row.try_get::<Option<Uuid>,_>("actor_key_id").map_err(|_|"base_actor_key")?,"deposit_credited":false})).await.map_err(|_|"base_audit")?;
    tx.commit().await.map_err(|_| "base_commit")?;
    Ok(())
}
