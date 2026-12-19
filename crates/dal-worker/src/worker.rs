use crate::{email::MailjetClient, jobs};
use dal_db::PgPool;
use std::path::Path;
use std::time::Duration;
use tokio::sync::watch;
use tracing::{error, warn};

/// Long-running SQS poll loop.
pub async fn run(
    sqs: aws_sdk_sqs::Client,
    queue_url: String,
    db: PgPool,
    mail: MailjetClient,
    progress_file: &Path,
    mut shutdown: watch::Receiver<bool>,
) -> anyhow::Result<()> {
    loop {
        if *shutdown.borrow() {
            tracing::info!("dal-worker shutdown requested before poll — exiting");
            return Ok(());
        }

        let receive = sqs
            .receive_message()
            .queue_url(&queue_url)
            .max_number_of_messages(1)
            .visibility_timeout(120)
            .wait_time_seconds(20) // long-polling
            .send();

        let resp = match tokio::select! {
            _ = shutdown.changed() => {
                tracing::info!("dal-worker shutdown requested during poll — exiting");
                return Ok(());
            }
            resp = receive => resp,
        } {
            Ok(r) => r,
            Err(e) => {
                error!(error = %e, "SQS receive_message failed — retrying in 5s");
                tokio::time::sleep(Duration::from_secs(5)).await;
                continue;
            }
        };

        record_progress(progress_file);
        let messages = resp.messages();
        if messages.is_empty() {
            continue;
        }

        for msg in messages {
            let body = msg.body().unwrap_or_default();
            let receipt = msg.receipt_handle().unwrap_or_default().to_string();

            match serde_json::from_str::<serde_json::Value>(body) {
                Ok(payload) => {
                    match dispatch_with_lease(
                        &sqs,
                        &queue_url,
                        &receipt,
                        &payload,
                        &db,
                        &mail,
                        progress_file,
                    )
                    .await
                    {
                        Ok(()) => {
                            // Delete the message — job succeeded
                            if let Err(e) = sqs
                                .delete_message()
                                .queue_url(&queue_url)
                                .receipt_handle(&receipt)
                                .send()
                                .await
                            {
                                warn!(error = %e, "failed to delete SQS message");
                            }
                        }
                        Err(e) => {
                            error!(error = %e, "job failed — leaving in queue for retry");
                            // Message will become visible again after visibility timeout
                        }
                    }
                }
                Err(e) => {
                    error!(error = %e, "malformed job payload — deleting to prevent poison pill");
                    let _ = sqs
                        .delete_message()
                        .queue_url(&queue_url)
                        .receipt_handle(&receipt)
                        .send()
                        .await;
                }
            }
        }

        if *shutdown.borrow() {
            tracing::info!("dal-worker completed current batch after shutdown request — exiting");
            return Ok(());
        }
    }
}

// Renew while user-visible delivery is in flight. SQS remains at-least-once:
// a crash after provider acceptance but before delete can still duplicate email.
async fn dispatch_with_lease(
    sqs: &aws_sdk_sqs::Client,
    queue: &str,
    receipt: &str,
    payload: &serde_json::Value,
    db: &PgPool,
    mail: &MailjetClient,
    progress_file: &Path,
) -> anyhow::Result<()> {
    let job = jobs::dispatch(payload, db, mail);
    tokio::pin!(job);
    let mut interval = tokio::time::interval(Duration::from_secs(60));
    interval.tick().await;
    loop {
        tokio::select! {
            result = &mut job => return result,
            _ = interval.tick() => {
                sqs.change_message_visibility().queue_url(queue).receipt_handle(receipt)
                    .visibility_timeout(120).send().await.map_err(|_|anyhow::anyhow!("queue lease renewal failed"))?;
                record_progress(progress_file);
            }
        }
    }
}

fn record_progress(file: &Path) {
    if let Err(error) = crate::health::record(file) {
        warn!(%error, "worker progress record could not be written");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aws_sdk_sqs::config::{Credentials, Region};
    use tokio::{
        io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
        net::TcpListener,
    };

    #[tokio::test]
    async fn empty_poll_records_progress_with_a_closed_database_pool() -> anyhow::Result<()> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let endpoint = format!("http://{}", listener.local_addr()?);
        let sqs = aws_sdk_sqs::Client::from_conf(
            aws_sdk_sqs::Config::builder()
                .behavior_version_latest()
                .region(Region::new("eu-central-1"))
                .endpoint_url(&endpoint)
                .credentials_provider(Credentials::new("test", "test", None, None, "test"))
                .build(),
        );
        let db = PgPool::connect_lazy("postgres://test:test@127.0.0.1/test")?;
        db.close().await;
        let mail = MailjetClient::for_test(endpoint.clone());
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let directory = std::env::temp_dir().join(format!("dal-worker-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&directory)?;
        let progress_file = directory.join("health");

        let result = tokio::time::timeout(Duration::from_secs(10), async {
            let serve_poll = async {
                let (mut socket, _) = listener.accept().await?;
                let mut reader = BufReader::new(&mut socket);
                let mut content_length = 0;
                loop {
                    let mut line = String::new();
                    anyhow::ensure!(reader.read_line(&mut line).await? > 0, "incomplete request");
                    if line == "\r\n" {
                        break;
                    }
                    if let Some((name, value)) = line.split_once(':')
                        && name.eq_ignore_ascii_case("content-length")
                    {
                        content_length = value.trim().parse()?;
                    }
                }
                let mut body = vec![0; content_length];
                reader.read_exact(&mut body).await?;
                socket
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/x-amz-json-1.0\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}")
                    .await?;
                drop(socket);

                // Starting the next receive proves the previous response was handled.
                let (_pending_poll, _) = listener.accept().await?;
                shutdown_tx.send(true)?;
                Ok::<_, anyhow::Error>(())
            };
            tokio::try_join!(
                run(
                    sqs,
                    format!("{endpoint}/000000000000/jobs"),
                    db,
                    mail,
                    &progress_file,
                    shutdown_rx,
                ),
                serve_poll,
            )?;
            let timestamp = std::fs::read_to_string(&progress_file)?.parse::<u64>()?;
            anyhow::ensure!(timestamp > 0, "empty poll did not record worker progress");
            Ok::<_, anyhow::Error>(())
        })
        .await;
        std::fs::remove_dir_all(directory)?;
        result?
    }
}
