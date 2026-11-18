//! Public beta enquiries, durably encrypted before genuine SMTP submission.
//! The fixed owned inbox is not a user-controlled relay. No customer is created.
use super::*;
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor, message::header::ContentType,
};
use serde::{Deserialize, Serialize};
use std::time::Duration;

pub(super) const PATH: &str = "/v1/public/beta-requests";
const INBOX: &str = "support@getazums.com";
pub(super) fn enabled(config: &Config) -> bool {
    matches!(
        config.environment.as_str(),
        "staging" | "local" | "production"
    ) && config.smtp_delivery
        && std::env::var("AZUMS_WEBSITE_LEADS_ENABLED").as_deref() == Ok("true")
}

// The website gets an exact, route-specific origin. It never authorizes customer
// authentication, staff access or tenant writes from the public website host.
pub(super) fn origin_allowed(environment: &str, browser_origin: &str, origin: &str) -> bool {
    match environment {
        "production" => origin == "https://getazums.com",
        "staging" => origin == browser_origin,
        "local" => {
            origin == browser_origin || origin == browser_origin.replace("127.0.0.1", "localhost")
        }
        _ => false,
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Enquiry {
    business_name: String,
    work_email: String,
    website: String,
    use_case: String,
    monthly_volume: String,
    message: String,
    consent: bool,
    #[serde(default)]
    company_fax: String,
}
fn text(value: &str, min: usize, max: usize, multiline: bool) -> Result<String> {
    let value = value.trim();
    if !(min..=max).contains(&value.chars().count())
        || value
            .chars()
            .any(|c| c.is_control() && !(multiline && matches!(c, '\n' | '\r' | '\t')))
    {
        return Err(bad("invalid or oversized enquiry field"));
    }
    Ok(value.to_owned())
}
impl Enquiry {
    fn validate(self) -> Result<Self> {
        let business_name = text(&self.business_name, 1, 120, false)?;
        let work_email = email(&text(&self.work_email, 3, 255, false)?)?;
        let website = text(&self.website, 0, 255, false)?;
        if !website.is_empty() {
            let url = reqwest::Url::parse(&website).map_err(|_| bad("invalid company website"))?;
            if !matches!(url.scheme(), "http" | "https")
                || !url.username().is_empty()
                || url.password().is_some()
                || url.host_str().is_none_or(|h| !h.contains('.'))
            {
                return Err(bad("invalid company website"));
            }
        }
        if ![
            "Wallets",
            "Collections",
            "Checkout",
            "Payouts",
            "Treasury",
            "Cross-chain",
            "Gas sponsorship",
            "Other",
        ]
        .contains(&self.use_case.as_str())
            || ![
                "Under $100k",
                "$100k–$1M",
                "$1M–$10M",
                "$10M–$50M",
                "Over $50M",
                "Not sure yet",
            ]
            .contains(&self.monthly_volume.as_str())
            || !self.consent
            || !self.company_fax.is_empty()
        {
            return Err(bad("valid use case, volume and privacy consent required"));
        }
        let message = text(&self.message, 20, 2000, true)?;
        Ok(Self {
            business_name,
            work_email,
            website,
            message,
            ..self
        })
    }
}
pub(super) async fn submit(
    state: &IdentityState,
    headers: &HeaderMap,
    body: Value,
) -> Result<Reply> {
    if !enabled(&state.config) {
        return Err(Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Website requests are temporarily unavailable. Email support@getazums.com.",
        ));
    }
    if headers.contains_key("authorization") {
        return Err(denied("public website request requires no API credential"));
    }
    let key = headers
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| Uuid::parse_str(v).ok())
        .filter(|id| !id.is_nil())
        .ok_or_else(|| bad("request identifier required"))?;
    let enquiry: Enquiry = parse(body)?;
    let enquiry = enquiry.validate()?;
    let document = serde_json::to_string(&enquiry).map_err(|_| internal())?;
    let sha = crypto::hash(&document);
    let key = crypto::hash(&key.to_string());
    let mut tx = state.pool.begin().await?;
    // Serialize bounded public admission, including idempotent concurrent retries.
    db::query("SELECT pg_advisory_xact_lock(90483301)")
        .execute(&mut *tx)
        .await?;
    if let Some(row) = db::query(
        "SELECT id,payload_sha256 FROM website_beta_requests WHERE key_hash=$1 AND environment=$2",
    )
    .bind(&key)
    .bind(&state.config.environment)
    .fetch_optional(&mut *tx)
    .await?
    {
        if row.try_get::<String, _>("payload_sha256")? != sha {
            return Err(conflict(
                "Retry the original request without changing its details.",
            ));
        }
        return Ok(ok(
            json!({"id":row.try_get::<Uuid,_>("id")?,"status":"received"}),
        ));
    }
    let queued: i64 = db::query_scalar(
        "SELECT (SELECT count(*) FROM website_beta_requests WHERE state IN ('queued','dispatching')) + (SELECT count(*) FROM website_beta_confirmations WHERE state IN ('queued','dispatching'))",
    )
    .fetch_one(&mut *tx)
    .await?;
    if queued > 98 {
        return Err(Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Requests are temporarily busy. Please email support@getazums.com.",
        ));
    }
    let id = Uuid::new_v4();
    let cipher = crypto::seal(
        &state.config.identity_key,
        &format!("website-beta:{id}"),
        document.as_bytes(),
    )
    .map_err(|_| internal())?;
    db::query("INSERT INTO website_beta_requests(id,environment,key_hash,payload_sha256,payload_cipher) VALUES($1,$2,$3,$4,$5)").bind(id).bind(&state.config.environment).bind(key).bind(sha).bind(cipher).execute(&mut *tx).await?;
    db::query("INSERT INTO website_beta_confirmations(id) VALUES($1)")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Reply {
        status: StatusCode::ACCEPTED,
        body: json!({"id":id,"status":"received"}),
        cookie: None,
    })
}

fn mail(
    id: Uuid,
    enquiry: Enquiry,
    from: &str,
    environment: &str,
) -> std::result::Result<Message, &'static str> {
    let enquiry = enquiry.validate().map_err(|_| "invalid website enquiry")?;
    let body = format!(
        "New Azums beta access request\n\nReference: {id}\nWebsite environment: {environment}\nBusiness or project: {}\nWork email: {}\nWebsite: {}\nUse case: {}\nExpected monthly volume: {}\nPrivacy acknowledgement: accepted\n\nMessage:\n{}\n\nReply to this email to contact the applicant. This request does not create an account, approve access or authorize a payment.\n",
        enquiry.business_name,
        enquiry.work_email,
        enquiry.website,
        enquiry.use_case,
        enquiry.monthly_volume,
        enquiry.message
    );
    Message::builder()
        .from(from.parse().map_err(|_| "invalid sender")?)
        .to(INBOX.parse().map_err(|_| "invalid owned inbox")?)
        .reply_to(
            enquiry
                .work_email
                .parse()
                .map_err(|_| "invalid reply address")?,
        )
        .subject(format!("Azums beta request: {}", enquiry.business_name))
        .message_id(Some(format!("<azums.beta.{id}@getazums.com>")))
        .header(ContentType::TEXT_PLAIN)
        .body(body)
        .map_err(|_| "website message unavailable")
}
fn confirmation(
    id: Uuid,
    enquiry: Enquiry,
    from: &str,
) -> std::result::Result<Message, &'static str> {
    let enquiry = enquiry.validate().map_err(|_| "invalid website enquiry")?;
    // Only the supplied name and reference are repeated. Never reflect the free-text
    // message, URL or payment information to an arbitrary applicant address.
    let body = format!(
        "Hello {},\n\nThank you for requesting beta access to Azums. We have received your application and will review your business and workflow. Our team will follow up by email with next steps.\n\nBusiness or project: {}\nReference ID: {id}\n\nThis confirms receipt only; it does not create an account or guarantee beta access. No payment is required for this request.\n\nIf you did not submit this request, no action is needed. You can contact support@getazums.com with the reference above.\n\nThank you,\nThe Azums team\nsupport@getazums.com\n",
        enquiry.business_name, enquiry.business_name
    );
    Message::builder()
        .from(from.parse().map_err(|_| "invalid sender")?)
        .to(enquiry
            .work_email
            .parse()
            .map_err(|_| "invalid applicant address")?)
        .reply_to(INBOX.parse().map_err(|_| "invalid owned inbox")?)
        .subject("Thank you for your Azums beta request")
        .message_id(Some(format!("<azums.beta.confirmation.{id}@getazums.com>")))
        .header(ContentType::TEXT_PLAIN)
        .body(body)
        .map_err(|_| "confirmation unavailable")
}

pub(super) async fn tick(
    pool: &PgPool,
    config: &Config,
    smtp: &AsyncSmtpTransport<Tokio1Executor>,
    from: &str,
    owner: Uuid,
) -> std::result::Result<(), &'static str> {
    if !enabled(config) {
        return Ok(());
    }
    // Independent queues: a failed or uncertain support notification cannot suppress
    // the acknowledgement, and retrying either delivery cannot resend the other.
    let (support, applicant) = tokio::join!(
        deliver(pool, config, smtp, from, owner, false),
        deliver(pool, config, smtp, from, owner, true)
    );
    support.and(applicant)
}

async fn deliver(
    pool: &PgPool,
    config: &Config,
    smtp: &AsyncSmtpTransport<Tokio1Executor>,
    from: &str,
    owner: Uuid,
    applicant: bool,
) -> std::result::Result<(), &'static str> {
    if !enabled(config) {
        return Ok(());
    }
    let table = if applicant {
        "website_beta_confirmations"
    } else {
        "website_beta_requests"
    };
    let result:Result<()> = async {
        db::query(&format!("UPDATE {table} SET state='unknown',lease_owner=NULL,lease_until=NULL,last_code='lease_expired',updated_at=now() WHERE state='dispatching' AND lease_until<=now()")).execute(pool).await?;
        db::query(&format!("UPDATE {table} SET state='rejected',last_code='expired',updated_at=now() WHERE state='queued' AND created_at<now()-interval '7 days'")).execute(pool).await?;
        db::query("UPDATE website_beta_requests SET payload_cipher=NULL WHERE payload_cipher IS NOT NULL AND created_at<now()-interval '30 days' AND state NOT IN ('queued','dispatching')").execute(pool).await?;
        let mut tx=pool.begin().await?;
        let row=db::query(&format!("SELECT q.id,r.payload_cipher,q.attempts FROM {table} q JOIN website_beta_requests r ON r.id=q.id WHERE q.state='queued' AND q.attempts<5 AND q.next_attempt_at<=now() AND r.environment=$1 ORDER BY q.created_at,q.id FOR UPDATE OF q SKIP LOCKED LIMIT 1")).bind(&config.environment).fetch_optional(&mut *tx).await?;
        let Some(row)=row else{return Ok(())};
        let id:Uuid=row.try_get("id")?;
        let attempts:i32=row.try_get::<i32,_>("attempts")?+1;
        let raw:Option<Vec<u8>>=row.try_get("payload_cipher")?;
        let message=raw.and_then(|cipher|crypto::unseal(&config.identity_key,&format!("website-beta:{id}"),&cipher).ok()).and_then(|bytes|serde_json::from_slice::<Enquiry>(&bytes).ok()).and_then(|value| if applicant { confirmation(id,value,from).ok() } else { mail(id,value,from,&config.environment).ok() });
        let Some(message)=message else {
            db::query(&format!("UPDATE {table} SET state='rejected',last_code='invalid_message',updated_at=now() WHERE id=$1")).bind(id).execute(&mut *tx).await?;tx.commit().await?;return Ok(());
        };
        db::query(&format!("UPDATE {table} SET state='dispatching',attempts=$2,lease_owner=$3,lease_until=now()+interval '60 seconds',updated_at=now() WHERE id=$1")).bind(id).bind(attempts).bind(owner).execute(&mut *tx).await?;
        tx.commit().await?;
        use super::mail_delivery::{Submission,disposition};
        let outcome=match tokio::time::timeout(Duration::from_secs(20),smtp.send(message)).await {
            Ok(Ok(_))=>Submission::Accepted,
            Ok(Err(e)) if e.is_transient()=>Submission::Transient,
            Ok(Err(e)) if e.is_permanent()=>Submission::Rejected,
            _=>Submission::Unknown,
        };
        let (state,code)=disposition(outcome,attempts);
        db::query(&format!("UPDATE {table} SET state=$4,last_code=$5,lease_owner=NULL,lease_until=NULL,next_attempt_at=now()+make_interval(secs=>20*$3),updated_at=now() WHERE id=$1 AND state='dispatching' AND lease_owner=$2 AND attempts=$3 AND lease_until>now()")).bind(id).bind(owner).bind(attempts).bind(state).bind(code).execute(pool).await?;
        tracing::info!(event="website_beta_mail_submission",request_id=%id,submission_state=state,applicant_confirmation=applicant);
        Ok(())
    }.await;
    result.map_err(|_| "website mail processing unavailable")
}

#[cfg(test)]
mod tests {
    use super::*;
    fn input() -> Value {
        json!({"businessName":"A real applicant","workEmail":"applicant@example.test","website":"https://example.test","useCase":"Wallets","monthlyVolume":"Not sure yet","message":"We need customer-controlled wallets for our business.","consent":true,"companyFax":""})
    }
    #[test]
    fn website_origins_are_exact_and_isolated_between_deployments() {
        assert!(origin_allowed(
            "production",
            "https://app.getazums.com",
            "https://getazums.com"
        ));
        for origin in [
            "https://app.getazums.com",
            "https://staging.getazums.com",
            "https://getazums.com.evil.test",
            "http://getazums.com",
            "https://getazums.com/",
        ] {
            assert!(!origin_allowed(
                "production",
                "https://app.getazums.com",
                origin
            ));
        }
        assert!(origin_allowed(
            "staging",
            "https://staging.getazums.com",
            "https://staging.getazums.com"
        ));
        assert!(!origin_allowed(
            "staging",
            "https://staging.getazums.com",
            "https://getazums.com"
        ));
        assert!(!origin_allowed(
            "sandbox",
            "https://getazums.com",
            "https://getazums.com"
        ));
        assert!(origin_allowed(
            "local",
            "http://127.0.0.1:18000",
            "http://localhost:18000"
        ));
    }
    #[test]
    fn validates_consent_injection_bounds_and_honeypot_before_storage() {
        assert!(serde_json::from_value::<Enquiry>(input()).is_ok_and(|v| v.validate().is_ok()));
        for (field, value) in [
            ("consent", json!(false)),
            ("businessName", json!("Acme\r\nBcc: attacker@example.test")),
            ("website", json!("javascript:alert(1)")),
            ("website", json!("https://user:secret@example.test")),
            ("workEmail", json!("bad\nmail@example.test")),
            ("companyFax", json!("robot")),
            ("useCase", json!("invented")),
            ("monthlyVolume", json!("invented")),
            ("message", json!("short")),
        ] {
            let mut v = input();
            v[field] = value;
            assert!(serde_json::from_value::<Enquiry>(v).is_ok_and(|v| v.validate().is_err()));
        }
        let mut v = input();
        v["recipient"] = json!("attacker@example.test");
        assert!(serde_json::from_value::<Enquiry>(v).is_err());
    }
    #[test]
    fn confirmation_targets_applicant_with_name_reference_and_support_reply() {
        let input: Enquiry = serde_json::from_value(input()).unwrap_or_else(|_| panic!("input"));
        let id = Uuid::new_v4();
        let message =
            confirmation(id, input, "founder@getazums.com").unwrap_or_else(|_| panic!("mail"));
        let wire = String::from_utf8_lossy(&message.formatted()).into_owned();
        assert!(wire.contains("To: applicant@example.test"));
        assert!(wire.contains("Reply-To: support@getazums.com"));
        assert!(wire.contains("Hello A real applicant"));
        assert!(wire.contains(&format!("Reference ID: {id}")));
        assert!(wire.contains(&format!("<azums.beta.confirmation.{id}@getazums.com>")));
        assert!(!wire.contains("We need customer-controlled wallets for our business."));
        assert!(!wire.contains("Bcc:"));
    }
    #[test]
    fn mail_targets_owned_inbox_with_safe_reply_to_and_original_reference() {
        let Ok(input) = serde_json::from_value::<Enquiry>(input()) else {
            panic!("test input")
        };
        let id = Uuid::new_v4();
        let Ok(message) = mail(id, input, "founder@getazums.com", "staging") else {
            panic!("valid enquiry")
        };
        let wire = String::from_utf8_lossy(&message.formatted()).into_owned();
        assert!(wire.contains("To: support@getazums.com"));
        assert!(wire.contains("From: founder@getazums.com"));
        assert!(wire.contains("Reply-To: applicant@example.test"));
        assert!(wire.contains(&format!("<azums.beta.{id}@getazums.com>")));
        assert!(!wire.contains("Bcc:"));
    }
}
