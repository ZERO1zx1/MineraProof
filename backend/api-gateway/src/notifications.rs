use std::time::Duration;

use serde_json::json;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::ApiConfig;

struct Notification {
    id: Uuid,
    channel: String,
    recipient: String,
    subject: String,
    body: String,
    attempts: i32,
}

pub async fn run(pool: PgPool, config: ApiConfig) {
    loop {
        match claim(&pool).await {
            Ok(Some(notification)) => {
                let result = deliver(&config, &notification).await;
                if let Err(error) = complete(&pool, &notification, result.as_deref()).await {
                    tracing::error!(%error, "notification outbox completion failed");
                }
            }
            Ok(None) => tokio::time::sleep(Duration::from_secs(5)).await,
            Err(error) => {
                tracing::error!(%error, "notification outbox claim failed");
                tokio::time::sleep(Duration::from_secs(10)).await;
            }
        }
    }
}

async fn claim(pool: &PgPool) -> Result<Option<Notification>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let row = sqlx::query(
        r#"select id,channel,recipient,subject,body,attempts
           from public.notification_outbox
           where status in ('PENDING','FAILED','PROCESSING')
             and available_at<=now() and attempts<20
           order by available_at,created_at
           for update skip locked limit 1"#,
    )
    .fetch_optional(&mut *tx)
    .await?;
    let Some(row) = row else {
        tx.commit().await?;
        return Ok(None);
    };
    let notification = Notification {
        id: row.try_get("id")?,
        channel: row.try_get("channel")?,
        recipient: row.try_get("recipient")?,
        subject: row.try_get("subject")?,
        body: row.try_get("body")?,
        attempts: row.try_get("attempts")?,
    };
    sqlx::query(
        r#"update public.notification_outbox
           set status='PROCESSING',attempts=attempts+1,
               available_at=now()+interval '5 minutes'
           where id=$1"#,
    )
    .bind(notification.id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Some(notification))
}

/// Returns `None` on success or a redacted retry reason on failure.
async fn deliver(config: &ApiConfig, notification: &Notification) -> Option<String> {
    let client = match reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(15))
        .build()
    {
        Ok(client) => client,
        Err(_) => return Some("HTTP_CLIENT_INIT_ERROR".to_owned()),
    };
    let result = if notification.channel == "RESEND_EMAIL" {
        let Some(api_key) = config.resend_api_key.as_deref() else {
            return Some("RESEND_NOT_CONFIGURED".to_owned());
        };
        client
            .post("https://api.resend.com/emails")
            .bearer_auth(api_key)
            .json(&json!({
                "from":config.resend_from.as_deref().unwrap_or("MineraProof <alerts@localhost>"),
                "to":[notification.recipient],
                "subject":notification.subject,
                "text":notification.body,
            }))
            .send()
            .await
    } else if notification.channel == "SENDSMS_MN" {
        let (Some(api_key), Some(api_token)) = (
            config.sendsms_api_key.as_deref(),
            config.sendsms_token.as_deref(),
        ) else {
            return Some("SENDSMS_NOT_CONFIGURED".to_owned());
        };
        client
            .post("https://api.sendsms.mn/api/user/send")
            .json(&json!({
                "apiKey":api_key,
                "apiToken":api_token,
                "phone":notification.recipient.trim_start_matches("+976"),
                "message":notification.body.chars().take(70).collect::<String>(),
                "type":"standard",
            }))
            .send()
            .await
    } else {
        return Some("UNSUPPORTED_NOTIFICATION_CHANNEL".to_owned());
    };
    match result {
        Ok(response) if response.status().is_success() => None,
        Ok(response) => Some(format!("PROVIDER_HTTP_{}", response.status().as_u16())),
        Err(error) if error.is_timeout() => Some("PROVIDER_TIMEOUT".to_owned()),
        Err(_) => Some("PROVIDER_NETWORK_ERROR".to_owned()),
    }
}

async fn complete(
    pool: &PgPool,
    notification: &Notification,
    error: Option<&str>,
) -> Result<(), sqlx::Error> {
    if let Some(error) = error {
        let delay_seconds = 30_i64 * 2_i64.pow(notification.attempts.clamp(0, 10) as u32);
        sqlx::query(
            r#"update public.notification_outbox
               set status='FAILED',last_error=$2,
                   available_at=now()+make_interval(secs=>$3)
               where id=$1"#,
        )
        .bind(notification.id)
        .bind(error)
        .bind(delay_seconds.min(21_600))
        .execute(pool)
        .await?;
    } else {
        sqlx::query(
            "update public.notification_outbox set status='SENT',sent_at=now(),last_error=null where id=$1",
        )
        .bind(notification.id)
        .execute(pool)
        .await?;
    }
    Ok(())
}
