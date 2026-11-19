//! TLS-only submission of the existing encrypted identity outbox.
//! SMTP acceptance is not inbox delivery. Uncertain submissions never auto-retry.
use super::*;
use lettre::message::header::ContentType;
use lettre::transport::smtp::{
    authentication::Credentials,
    client::{Certificate, Tls, TlsParameters},
};
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use std::{collections::BTreeSet, time::Duration};

struct Settings {
    username: String,
    password: String,
    from: String,
    recipients: BTreeSet<String>,
    host: String,
    port: u16,
    fixture_ca: Option<String>,
}

impl Settings {
    fn load(config: &Config) -> std::result::Result<Self, &'static str> {
        if !config.smtp_delivery {
            return Err("SMTP delivery is not enabled");
        }
        let host = std::env::var("AZUMS_SMTP_HOST").map_err(|_| "SMTP host required")?;
        let port = std::env::var("AZUMS_SMTP_PORT")
            .unwrap_or_else(|_| "465".into())
            .parse()
            .map_err(|_| "invalid SMTP port")?;
        let fixture_ca = std::env::var("AZUMS_SMTP_FIXTURE_CA_FILE").ok();
        if fixture_ca.is_some() {
            if config.environment != "local"
                || config.browser_boundary.hosted
                || !matches!(host.as_str(), "localhost" | "127.0.0.1" | "smtp-fixture")
                || port < 1024
            {
                return Err("custom SMTP trust is restricted to the isolated local TLS fixture");
            }
        } else if host != "smtppro.zoho.com" || port != 465 {
            return Err("use the confirmed Zoho SSL endpoint");
        }
        let username =
            std::env::var("AZUMS_SMTP_USERNAME").map_err(|_| "SMTP username required")?;
        let from = std::env::var("AZUMS_SMTP_FROM").map_err(|_| "SMTP sender required")?;
        for address in [&username, &from] {
            if email(address).is_err() || !address.ends_with("@getazums.com") {
                return Err("an owned authorized SMTP identity is required");
            }
        }
        let path = std::env::var("AZUMS_SMTP_PASSWORD_FILE")
            .map_err(|_| "SMTP credential file required")?;
        let password = std::fs::read_to_string(path)
            .map_err(|_| "SMTP credential file unavailable")?
            .trim_end_matches(['\r', '\n'])
            .to_owned();
        if password.len() < 12
            || password.len() > 128
            || !password.is_ascii()
            || password
                .bytes()
                .any(|b| b.is_ascii_whitespace() || b.is_ascii_control())
        {
            return Err("invalid SMTP app credential");
        }
        let allowed = std::env::var("AZUMS_MAIL_RECIPIENTS").unwrap_or_default();
        let recipients: BTreeSet<String> = if config.environment == "production" {
            if !allowed.is_empty() {
                return Err(
                    "production uses verified identity mail, not a pilot recipient allowlist",
                );
            }
            BTreeSet::new()
        } else {
            allowed
                .split(',')
                .map(str::trim)
                .map(email)
                .collect::<Result<_>>()
                .map_err(|_| "invalid configured mail recipient")?
        };
        if config.environment != "production" && (recipients.is_empty() || recipients.len() > 20) {
            return Err("one to twenty explicit sandbox mail recipients required");
        }
        if config.browser_boundary.hosted
            && recipients != config.pilot_emails.iter().cloned().collect()
        {
            return Err("mail recipients must match the hosted pilot allowlist");
        }
        Ok(Self {
            username,
            password,
            from,
            recipients,
            host,
            port,
            fixture_ca,
        })
    }

    fn transport(&self) -> std::result::Result<AsyncSmtpTransport<Tokio1Executor>, &'static str> {
        let mut builder = AsyncSmtpTransport::<Tokio1Executor>::relay(&self.host)
            .map_err(|_| "invalid SMTP endpoint")?
            .port(self.port)
            .timeout(Some(Duration::from_secs(15)));
        if let Some(path) = &self.fixture_ca {
            let pem = std::fs::read(path).map_err(|_| "SMTP fixture CA unavailable")?;
            let root = Certificate::from_pem(&pem).map_err(|_| "invalid SMTP fixture CA")?;
            let tls = TlsParameters::builder(self.host.clone())
                .add_root_certificate(root)
                .build()
                .map_err(|_| "invalid SMTP fixture trust")?;
            builder = builder.tls(Tls::Wrapper(tls));
        }
        Ok(builder
            .credentials(Credentials::new(
                self.username.clone(),
                self.password.clone(),
            ))
            .build())
    }
}

#[derive(Clone, Copy)]
pub(super) enum Submission {
    Accepted,
    Transient,
    Rejected,
    Unknown,
}

pub(super) fn disposition(outcome: Submission, attempts: i32) -> (&'static str, &'static str) {
    match outcome {
        Submission::Accepted => ("accepted", "smtp_accepted"),
        Submission::Transient if attempts < 5 => ("queued", "smtp_transient"),
        Submission::Transient => ("rejected", "smtp_transient"),
        Submission::Rejected => ("rejected", "smtp_rejected"),
        Submission::Unknown => ("unknown", "transport_unknown"),
    }
}

fn message(
    id: Uuid,
    kind: &str,
    recipient: &str,
    token: &str,
    from: &str,
    origin: &str,
    environment: &str,
) -> std::result::Result<Message, &'static str> {
    if kind == "mfa_enrolled" {
        if token != "mfa-enrolled-notice-v1" {
            return Err("invalid authenticator notification");
        }
        return Message::builder().from(from.parse().map_err(|_|"invalid sender")?).reply_to("support@getazums.com".parse().map_err(|_|"invalid reply address")?).to(recipient.parse().map_err(|_|"invalid recipient")?).subject("Your Azums authenticator is enabled").message_id(Some(format!("<azums.{id}@getazums.com>"))).header(ContentType::TEXT_PLAIN).body(format!("Your Azums authenticator setup is complete. Your password and an authenticator code are required to sign in. If you lose your device, an unused recovery code can replace the authenticator code after password sign-in. Recovery codes work once. Keep your authenticator setup key and recovery-code download private. We never email either secret. Sign in only at {origin}/app. If you did not enable this authenticator, contact security@getazums.com immediately.\n")).map_err(|_|"message construction failed");
    }
    if kind == "billing_payment_failed" {
        if token != "billing-failure-notice-v1" {
            return Err("invalid billing notice");
        }
        return Message::builder().from(from.parse().map_err(|_|"invalid sender")?).reply_to("support@getazums.com".parse().map_err(|_|"invalid reply address")?).to(recipient.parse().map_err(|_|"invalid recipient")?).subject("Your Azums subscription renewal needs attention").message_id(Some(format!("<azums.{id}@getazums.com>"))).header(ContentType::TEXT_PLAIN).body(format!("We could not verify a successful fixed subscription renewal. Your seven-day grace period starts at the unpaid billing period's start, not when this message arrives. Review the exact deadline and payment status at {origin}/app/billing. After grace, new chargeable operations pause; transaction monitoring, recovery, records and exports remain accessible. Variable usage is not automatically collected. Contact support@getazums.com for help.\n")).map_err(|_|"message construction failed");
    }
    if token.len() != 64
        || !token
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err("invalid message token");
    }
    let (subject, introduction) = match kind {
        "verify_email" => (
            "Verify your Azums sandbox email",
            "Use this code to verify your email. It expires 30 minutes after your request.",
        ),
        "invitation" => (
            "Your Azums sandbox invitation",
            "Use this invitation code after signing in and completing MFA. It expires 48 hours after the invitation.",
        ),
        _ => return Err("invalid message kind"),
    };
    let real = azums_platform::runtime::real_service(environment);
    let subject = if real {
        match (environment, kind) {
            ("staging", "verify_email") => "Verify your Azums staging email",
            ("staging", _) => "Your Azums staging invitation",
            (_, "verify_email") => "Verify your Azums email",
            _ => "Your Azums invitation",
        }
    } else {
        subject
    };
    let deployment_notice = if real {
        ""
    } else {
        "This is the Azums sandbox. Live transfers are disabled. "
    };
    let body = format!(
        "{introduction}\n\n{token}\n\nOpen {origin}/app and paste the code in the matching verification or invitation form.\n\n{deployment_notice}Azums will never ask you to email private keys or recovery phrases.\n\nIf you did not request this message, you can ignore it.\n"
    );
    Message::builder()
        .from(from.parse().map_err(|_| "invalid sender")?)
        .reply_to(
            "support@getazums.com"
                .parse()
                .map_err(|_| "invalid reply address")?,
        )
        .to(recipient.parse().map_err(|_| "invalid recipient")?)
        .subject(subject)
        .message_id(Some(format!("<azums.{id}@getazums.com>")))
        .header(ContentType::TEXT_PLAIN)
        .body(body)
        .map_err(|_| "message construction failed")
}

async fn tick(
    pool: &PgPool,
    config: &Config,
    settings: &Settings,
    smtp: &AsyncSmtpTransport<Tokio1Executor>,
    owner: Uuid,
) -> std::result::Result<(), &'static str> {
    // A crash after durable dispatch can have sent a message. Do not requeue it.
    db::query("UPDATE iam_mail_delivery SET state='unknown',lease_owner=NULL,lease_until=NULL,last_code='lease_expired',updated_at=now() WHERE state='dispatching' AND lease_until<=now()")
        .execute(pool).await.map_err(|_| "mail lease recovery failed")?;
    let mut tx = pool.begin().await.map_err(|_| "mail transaction failed")?;
    let row = db::query("SELECT d.outbox_id,d.attempts,o.recipient,o.kind,o.token_cipher FROM iam_mail_delivery d JOIN iam_mail_outbox o ON o.id=d.outbox_id WHERE d.state='queued' AND d.attempts<5 AND d.next_attempt_at<=now() AND o.delivered_at IS NULL ORDER BY o.created_at,d.outbox_id FOR UPDATE OF d SKIP LOCKED LIMIT 1")
        .fetch_optional(&mut *tx).await.map_err(|_| "mail claim failed")?;
    let Some(row) = row else { return Ok(()) };
    let id: Uuid = row.try_get("outbox_id").map_err(|_| "mail claim invalid")?;
    let attempts: i32 = row
        .try_get::<i32, _>("attempts")
        .map_err(|_| "mail claim invalid")?
        + 1;
    let recipient: String = row.try_get("recipient").map_err(|_| "mail claim invalid")?;
    let kind: String = row.try_get("kind").map_err(|_| "mail claim invalid")?;
    let cipher: Vec<u8> = row
        .try_get("token_cipher")
        .map_err(|_| "mail claim invalid")?;
    let token = crypto::unseal(&config.identity_key, &format!("mail:{id}"), &cipher)
        .ok()
        .and_then(|v| String::from_utf8(v).ok());
    let mut invalid =
        if config.environment == "production" || settings.recipients.contains(&recipient) {
            None
        } else {
            Some("recipient_not_allowed")
        };
    let mut mail = None;
    if let Some(token) = &token {
        let valid: bool = match kind.as_str() {
            "verify_email" => db::query_scalar("SELECT EXISTS(SELECT 1 FROM iam_email_challenges c JOIN iam_users u ON u.id=c.user_id WHERE u.email=$1 AND c.token_hash=$2 AND c.consumed_at IS NULL AND c.expires_at>now())")
                .bind(&recipient).bind(crypto::hash(token)).fetch_one(&mut *tx).await.map_err(|_| "mail expiry lookup failed")?,
            "invitation" => db::query_scalar("SELECT EXISTS(SELECT 1 FROM iam_invitations WHERE email=$1 AND token_hash=$2 AND accepted_at IS NULL AND expires_at>now())")
                .bind(&recipient).bind(crypto::hash(token)).fetch_one(&mut *tx).await.map_err(|_| "mail expiry lookup failed")?,
            "mfa_enrolled" if token=="mfa-enrolled-notice-v1" => db::query_scalar("SELECT EXISTS(SELECT 1 FROM iam_mfa_setup_notices n JOIN iam_users u ON u.id=n.user_id WHERE n.outbox_id=$1 AND u.email=$2 AND u.email_verified AND u.mfa_cipher IS NOT NULL)").bind(id).bind(&recipient).fetch_one(&mut *tx).await.map_err(|_|"authenticator notification lookup failed")?,
            "billing_payment_failed" if token=="billing-failure-notice-v1" => db::query_scalar("SELECT EXISTS(SELECT 1 FROM commercial_billing_notifications WHERE mail_outbox_id=$1)").bind(id).fetch_one(&mut *tx).await.map_err(|_|"billing notification lookup failed")?,
            _ => false,
        };
        if !valid {
            invalid = Some("superseded");
        }
        mail = message(
            id,
            &kind,
            &recipient,
            token,
            &settings.from,
            &config.browser_origin,
            &config.environment,
        )
        .ok();
    }
    if mail.is_none() {
        invalid = Some("invalid_message");
    }
    if let Some(code) = invalid {
        db::query("UPDATE iam_mail_delivery SET state='expired',last_code=$2,updated_at=now() WHERE outbox_id=$1")
            .bind(id).bind(code).execute(&mut *tx).await.map_err(|_| "mail expiry update failed")?;
        tx.commit().await.map_err(|_| "mail expiry commit failed")?;
        return Ok(());
    }
    let mail = mail.ok_or("mail construction unavailable")?;
    db::query("UPDATE iam_mail_delivery SET state='dispatching',attempts=$2,lease_owner=$3,lease_until=now()+interval '60 seconds',updated_at=now() WHERE outbox_id=$1")
        .bind(id).bind(attempts).bind(owner).execute(&mut *tx).await.map_err(|_| "mail dispatch fence failed")?;
    tx.commit()
        .await
        .map_err(|_| "mail dispatch commit failed")?;
    let outcome = match tokio::time::timeout(Duration::from_secs(20), smtp.send(mail)).await {
        Ok(Ok(_)) => Submission::Accepted,
        Ok(Err(error)) if error.is_transient() => Submission::Transient,
        Ok(Err(error)) if error.is_permanent() => Submission::Rejected,
        _ => Submission::Unknown,
    };
    let (state, code) = disposition(outcome, attempts);
    let mut tx = pool
        .begin()
        .await
        .map_err(|_| "mail completion transaction failed")?;
    let changed = db::query("UPDATE iam_mail_delivery SET state=$4,last_code=$5,lease_owner=NULL,lease_until=NULL,next_attempt_at=now()+make_interval(secs=>20*$3),updated_at=now() WHERE outbox_id=$1 AND state='dispatching' AND lease_owner=$2 AND attempts=$3 AND lease_until>now()")
        .bind(id).bind(owner).bind(attempts).bind(state).bind(code).execute(&mut *tx).await.map_err(|_| "mail completion fence failed")?;
    if changed.rows_affected() == 1 && state == "accepted" {
        db::query(
            "UPDATE iam_mail_outbox SET delivered_at=now() WHERE id=$1 AND delivered_at IS NULL",
        )
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(|_| "mail acceptance update failed")?;
    }
    tx.commit()
        .await
        .map_err(|_| "mail completion commit failed")?;
    tracing::info!(event="identity_mail_submission",outbox_id=%id,submission_state=state);
    Ok(())
}

pub async fn run(pool: &PgPool, config: &Config) -> std::result::Result<(), &'static str> {
    let settings = Settings::load(config)?;
    let smtp = settings.transport()?;
    match tokio::time::timeout(Duration::from_secs(20), smtp.test_connection()).await {
        Ok(Ok(true)) => {}
        _ => return Err("SMTP TLS/authentication check failed"),
    }
    tracing::info!(event = "identity_mail_worker_ready");
    let owner = Uuid::new_v4();
    let mut interval = tokio::time::interval(Duration::from_secs(2));
    let shutdown = azums_platform::shutdown();
    tokio::pin!(shutdown);
    loop {
        tokio::select! {
            _=&mut shutdown => break,
            _=interval.tick()=> {
                let (identity,website)=tokio::join!(tick(pool,config,&settings,&smtp,owner),website_leads::tick(pool,config,&smtp,&settings.from,owner));
                if identity.is_err(){tracing::warn!(event="identity_mail_worker_degraded",alert=true);}
                if website.is_err(){tracing::warn!(event="website_mail_worker_degraded",alert=true);}
                let healthy=identity.is_ok()&&website.is_ok();
                if super::worker_health::record(pool,config,"mail-worker",owner,healthy,if healthy{"poll_complete"}else{"delivery_deferred"}).await.is_err(){tracing::warn!(event="mail_worker_heartbeat_unavailable");}
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn uncertain_submission_never_retries_and_transient_retries_are_bounded() {
        for attempts in 1..=5 {
            assert_eq!(
                disposition(Submission::Unknown, attempts),
                ("unknown", "transport_unknown")
            );
        }
        assert_eq!(disposition(Submission::Transient, 4).0, "queued");
        assert_eq!(disposition(Submission::Transient, 5).0, "rejected");
        assert_eq!(disposition(Submission::Accepted, 1).0, "accepted");
        assert_eq!(disposition(Submission::Rejected, 1).0, "rejected");
    }
    #[test]
    fn verification_and_invitation_keep_original_message_identity_and_no_token_url() {
        let id = Uuid::nil();
        let token = "a".repeat(64);
        for kind in ["verify_email", "invitation"] {
            let Ok(mail) = message(
                id,
                kind,
                "founder@getazums.com",
                &token,
                "support@getazums.com",
                "https://app.getazums.com",
                "sandbox",
            ) else {
                panic!("valid message rejected")
            };
            let wire = String::from_utf8_lossy(&mail.formatted()).into_owned();
            assert!(wire.contains(&format!("Message-ID: <azums.{id}@getazums.com>")));
            assert!(wire.contains("Live transfers are disabled"));
            assert!(!wire.contains(&format!("?token={token}")));
        }
        assert!(
            message(
                id,
                "unknown",
                "founder@getazums.com",
                &token,
                "support@getazums.com",
                "https://app.getazums.com",
                "sandbox"
            )
            .is_err()
        );
        assert!(
            message(
                id,
                "verify_email",
                "founder@getazums.com",
                "bad\r\nheader",
                "support@getazums.com",
                "https://app.getazums.com",
                "sandbox"
            )
            .is_err()
        );
    }
}
