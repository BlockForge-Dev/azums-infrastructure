//! Immutable batch membership; each child has an original independent fence.
use super::*;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Create {
    items: Vec<transfers::Create>,
}
pub(super) async fn list(state: &IdentityState, org: Uuid, target: Option<Uuid>) -> Result<Value> {
    let rows:Vec<String>=db::query_scalar("SELECT json_build_object('id',b.id,'created_at',b.created_at,'items',(SELECT json_agg(json_build_object('ordinal',i.ordinal,'intent',i.input_document::json,'transfer_id',t.id,'state',coalesce(t.state,'not_prepared')) ORDER BY i.ordinal) FROM native_batch_items i LEFT JOIN native_transfers t ON t.organization_id=i.organization_id AND t.idempotency_hash=i.idempotency_hash WHERE i.batch_id=b.id),'testnet',true)::text FROM native_transfer_batches b WHERE b.organization_id=$1 AND ($2::uuid IS NULL OR b.id=$2) ORDER BY b.created_at DESC,b.id DESC LIMIT 100").bind(org).bind(target).fetch_all(&state.pool).await?;
    if target.is_some() && rows.is_empty() {
        return Err(missing());
    }
    Ok(
        json!({"organization_id":org,"environment":state.config.environment,"batches":rows.iter().map(|v|decode(v)).collect::<Result<Vec<_>>>()?,"limit":100,"real_money_enabled":false}),
    )
}
pub(super) async fn create(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    h: &HeaderMap,
    body: Value,
) -> Result<Value> {
    let input: Create = parse(body)?;
    if input.items.is_empty() || input.items.len() > 20 {
        return Err(bad("batch must contain 1 to 20 original intents"));
    }
    let mut refs = std::collections::BTreeSet::new();
    for item in &input.items {
        canonical_amount(&item.amount_raw)?;
        text(&item.merchant_reference, 80)?;
        if !refs.insert(&item.merchant_reference) {
            return Err(bad("batch references must be unique"));
        }
    }
    let document = serde_json::to_string(&input.items).map_err(|_| internal())?;
    let sha = crypto::hash(&document);
    let k = key(h)?;
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    if let Some((id,original))=db::query_as::<_,(Uuid,String)>("SELECT id,request_sha256 FROM native_transfer_batches WHERE organization_id=$1 AND idempotency_hash=$2").bind(org).bind(&k).fetch_optional(&mut *tx).await?{if original!=sha{return Err(conflict("original batch membership differs"))}tx.commit().await?;return list(state,org,Some(id)).await}
    new_work(&mut tx, state, org).await?;
    let id = Uuid::new_v4();
    db::query("INSERT INTO native_transfer_batches(id,organization_id,created_by,idempotency_hash,request_sha256,request_document) VALUES($1,$2,$3,$4,$5,$6)").bind(id).bind(org).bind(user).bind(k).bind(sha).bind(document).execute(&mut *tx).await?;
    for (index, item) in input.items.iter().enumerate() {
        let item_sha = crypto::hash(&json!({"kind":"batch_item","intent":item}).to_string());
        let original = crypto::hash(&format!("native-batch:{id}:{index}"));
        db::query("INSERT INTO native_batch_items(id,organization_id,batch_id,ordinal,input_document,request_sha256,idempotency_hash) VALUES($1,$2,$3,$4,$5,$6,$7)").bind(Uuid::new_v4()).bind(org).bind(id).bind(index as i32).bind(serde_json::to_string(item).map_err(|_|internal())?).bind(item_sha).bind(crypto::hash(&original)).execute(&mut *tx).await?;
    }
    event(&mut tx,org,"batch",id,"batch.registered",json!({"items":input.items.len(),"each_child_requires_customer_approval":true,"testnet":true})).await?;
    tx.commit().await?;
    list(state, org, Some(id)).await
}
pub(super) async fn prepare(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    id: Uuid,
    index: &str,
) -> Result<Value> {
    let index: i32 = index.parse().map_err(|_| bad("batch ordinal required"))?;
    if !(0..20).contains(&index) {
        return Err(missing());
    }
    let doc:String=db::query_scalar("SELECT input_document FROM native_batch_items WHERE organization_id=$1 AND batch_id=$2 AND ordinal=$3").bind(org).bind(id).bind(index).fetch_optional(&state.pool).await?.ok_or_else(missing)?;
    let mut h = HeaderMap::new();
    h.insert(
        "idempotency-key",
        crypto::hash(&format!("native-batch:{id}:{index}"))
            .parse()
            .map_err(|_| internal())?,
    );
    transfers::create(state, org, user, &h, decode(&doc)?, "batch_item").await?;
    list(state, org, Some(id)).await
}
