use std::error::Error;

use auction_backend::api::router::build_router;
use auction_backend::api::AppState;
use auction_backend::config::{database, Settings};
use auction_backend::modules::users::service::bootstrap_initial_admin_if_configured;
use auction_backend::{init_tracing, shutdown_signal};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let settings = Settings::from_env()?;
    init_tracing(&settings.log);

    tracing::info!(
        environment = %settings.env,
        address = %settings.server.bind_address(),
        "starting auction-backend"
    );

    if settings.env.is_production() && settings.email.resend_api_key.is_none() {
        tracing::warn!(
            "RESEND_API_KEY is not set in production; verification and password reset emails will not be delivered"
        );
    }

    let db_pool = database::create_pool(&settings.database).await?;

    if settings.database.run_migrations {
        tracing::info!("running database migrations");
        database::run_migrations(&db_pool).await?;
    }

    bootstrap_initial_admin_if_configured(&db_pool, &settings.auth).await?;

    let bind_address = settings.server.bind_address();
    let state = AppState::new(db_pool.clone(), settings);
    let app = build_router(state);

    let listener = TcpListener::bind(&bind_address).await?;
    tracing::info!(address = %listener.local_addr()?, "HTTP server listening");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    tracing::info!("closing database connection pool");
    db_pool.close().await;
    tracing::info!("shutdown complete");

    Ok(())
}
