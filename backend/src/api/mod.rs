pub mod docs;
pub mod errors;
pub mod extractors;
pub mod health;
pub mod middleware;
pub mod response;
pub mod router;

use std::sync::Arc;

use sqlx::PgPool;

use crate::config::Settings;
use crate::modules::auth::AuthRateLimiter;
use crate::shared::{EmailService, FileStorage};

/// Shared application state injected into Axum handlers via `State<AppState>`.
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub settings: Arc<Settings>,
    pub auth_limiter: Arc<AuthRateLimiter>,
    pub email: Arc<EmailService>,
    pub storage: Arc<FileStorage>,
}

impl AppState {
    pub fn new(db: PgPool, settings: Settings) -> Self {
        let auth_limiter = Arc::new(AuthRateLimiter::new(
            settings.auth.login_max_attempts,
            settings.auth.login_window_secs,
        ));
        let email = Arc::new(EmailService::new(settings.env, settings.email.clone()));
        let storage = Arc::new(FileStorage::new(&settings.storage));

        Self {
            db,
            settings: Arc::new(settings),
            auth_limiter,
            email,
            storage,
        }
    }
}
