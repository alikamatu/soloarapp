use std::time::Duration;

use sqlx::PgPool;
use tokio::sync::watch;
use tokio::time;

/// Background worker responsible for processing uploaded Verizon Excel workbooks
/// from PostgreSQL import job records.
pub struct ImportWorker {
    db: PgPool,
    poll_interval: Duration,
}

impl ImportWorker {
    pub fn new(db: PgPool, poll_interval: Duration) -> Self {
        Self { db, poll_interval }
    }

    pub async fn run(&self, mut shutdown: watch::Receiver<bool>) {
        let mut ticker = time::interval(self.poll_interval);

        loop {
            tokio::select! {
                _ = ticker.tick() => {
                    if let Err(err) = self.process_next_job().await {
                        tracing::error!(error = %err, "import worker iteration failed");
                    }
                }
                changed = shutdown.changed() => {
                    if changed.is_err() || *shutdown.borrow() {
                        tracing::info!("import worker shutting down");
                        break;
                    }
                }
            }
        }
    }

    async fn process_next_job(&self) -> Result<(), sqlx::Error> {
        // Phase 3: claim and process pending `imports` job rows using `self.db`.
        let _ = &self.db;
        Ok(())
    }
}
