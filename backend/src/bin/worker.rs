use std::error::Error;
use std::time::Duration;

use auction_backend::config::{database, Settings};
use auction_backend::workers::export_worker::ExportWorker;
use auction_backend::workers::import_worker::ImportWorker;
use auction_backend::{init_tracing, shutdown_signal};
use tokio::sync::watch;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let settings = Settings::from_env()?;
    init_tracing(&settings.log);

    let poll_interval = Duration::from_millis(settings.worker.poll_interval_ms);
    tracing::info!(
        environment = %settings.env,
        poll_interval_ms = settings.worker.poll_interval_ms,
        "starting auction-worker"
    );

    let db_pool = database::create_pool(&settings.database).await?;

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let import_worker = ImportWorker::new(db_pool.clone(), poll_interval);
    let export_worker = ExportWorker::new(db_pool.clone(), poll_interval);

    let signal_task = tokio::spawn(async move {
        shutdown_signal().await;
        let _ = shutdown_tx.send(true);
    });

    tokio::join!(
        import_worker.run(shutdown_rx.clone()),
        export_worker.run(shutdown_rx),
    );

    let _ = signal_task.await;

    tracing::info!("closing worker database connection pool");
    db_pool.close().await;
    tracing::info!("worker shutdown complete");

    Ok(())
}
