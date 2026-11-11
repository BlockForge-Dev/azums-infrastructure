use super::*;

pub(super) async fn route(
    conn: &mut PgConnection,
    actor: onboarding::Actor<'_>,
    key: Option<Uuid>,
    method: &Method,
    rest: &[&str],
    body: Value,
    environment: &str,
) -> Result<Reply> {
    match rest {
        ["registry"] if method == Method::GET => Ok(ok(
            json!({"registry":azums_registry::manifest().map_err(|_|internal())?,"manifest_sha256":azums_registry::SHA256,"physical_environment":environment}),
        )),
        ["registry", "resolve"] if method == Method::POST => {
            let input: azums_registry::Identity = parse(body)?;
            Ok(ok(
                json!({"asset":azums_registry::resolve(input).map_err(bad)?,"manifest_sha256":azums_registry::SHA256}),
            ))
        }
        ["registry", "convert"] if method == Method::POST => {
            let input: azums_registry::Conversion = parse(body)?;
            Ok(ok(azums_registry::convert(input).map_err(bad)?))
        }
        ["registry", "source-checks"] if method == Method::POST => {
            let input: azums_registry::sources::Check = parse(body)?;
            let report = azums_registry::sources::check(input, environment)
                .await
                .map_err(bad)?;
            let id = Uuid::new_v4();
            let version = azums_registry::manifest().map_err(|_| internal())?["manifest_version"]
                .as_str()
                .ok_or_else(internal)?
                .to_owned();
            db::query("INSERT INTO registry_source_checks(id,organization_id,registry_version,manifest_sha256,asset_id,asset_version,actor_id,actor_key_id,request_id,report) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10::jsonb)")
                .bind(id).bind(actor.org).bind(version).bind(azums_registry::SHA256).bind(report["asset_id"].as_str()).bind(report["asset_version"].as_str()).bind(actor.user).bind(key).bind(actor.request).bind(report.to_string()).execute(&mut *conn).await?;
            audit(conn,Some(actor.org),actor.user,"registry.source_checked",id,actor.request,json!({"actor_key_id":key,"status":report["status"],"source_mode":"local_fixture","manifest_sha256":azums_registry::SHA256})).await?;
            Ok(created(json!({"source_check":{"id":id,"report":report}})))
        }
        ["registry", "source-checks"] | ["registry", "source-checks", _]
            if method == Method::GET =>
        {
            let id = rest.get(2).map(|v| uid(v)).transpose()?;
            let rows=db::query("SELECT id,asset_id,asset_version,report::text,to_json(created_at)#>>'{}' AS created_at FROM registry_source_checks WHERE organization_id=$1 AND ($2::uuid IS NULL OR id=$2) ORDER BY created_at DESC,id DESC LIMIT 20").bind(actor.org).bind(id).fetch_all(conn).await?;
            if id.is_some() && rows.is_empty() {
                return Err(missing());
            }
            let mut checks = vec![];
            for row in rows {
                let report: String = row.try_get("report")?;
                checks.push(json!({"id":row.try_get::<Uuid,_>("id")?,"asset_id":row.try_get::<String,_>("asset_id")?,"asset_version":row.try_get::<String,_>("asset_version")?,"created_at":row.try_get::<String,_>("created_at")?,"report":serde_json::from_str::<Value>(&report).map_err(|_|internal())?}));
            }
            Ok(ok(json!({"source_checks":checks,"limit":20})))
        }
        _ => Err(missing()),
    }
}
