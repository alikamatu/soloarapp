use std::env;
use std::fmt;
use std::str::FromStr;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("missing required environment variable: {0}")]
    MissingVar(&'static str),

    #[error("invalid value for environment variable {key}: {reason}")]
    InvalidVar { key: &'static str, reason: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppEnv {
    Development,
    Staging,
    Production,
}

impl AppEnv {
    pub fn is_production(self) -> bool {
        matches!(self, Self::Production)
    }
}

impl fmt::Display for AppEnv {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Development => f.write_str("development"),
            Self::Staging => f.write_str("staging"),
            Self::Production => f.write_str("production"),
        }
    }
}

impl FromStr for AppEnv {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "development" | "dev" => Ok(Self::Development),
            "staging" | "stage" => Ok(Self::Staging),
            "production" | "prod" => Ok(Self::Production),
            other => Err(format!(
                "expected 'development', 'staging', or 'production', got '{other}'"
            )),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Settings {
    pub env: AppEnv,
    pub server: ServerSettings,
    pub database: DatabaseSettings,
    pub session: SessionSettings,
    pub auth: AuthSettings,
    pub email: EmailSettings,
    pub storage: StorageSettings,
    pub worker: WorkerSettings,
    pub log: LogSettings,
}

#[derive(Debug, Clone)]
pub struct ServerSettings {
    pub host: String,
    pub port: u16,
    pub request_timeout_secs: u64,
    pub max_body_bytes: usize,
    pub cors_allowed_origins: Vec<String>,
    pub enable_swagger_ui: bool,
}

impl ServerSettings {
    pub fn bind_address(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

#[derive(Debug, Clone)]
pub struct DatabaseSettings {
    pub url: String,
    pub max_connections: u32,
    pub min_connections: u32,
    pub acquire_timeout_secs: u64,
    pub idle_timeout_secs: u64,
    pub max_lifetime_secs: u64,
    pub slow_query_threshold_ms: u64,
    pub log_statements: bool,
    pub run_migrations: bool,
}

impl DatabaseSettings {
    /// Build database settings from a connection URL using sensible defaults.
    pub fn with_url(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            max_connections: 10,
            min_connections: 1,
            acquire_timeout_secs: 15,
            idle_timeout_secs: 180,
            max_lifetime_secs: 1800,
            slow_query_threshold_ms: 1000,
            log_statements: false,
            run_migrations: false,
        }
    }

    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.url.trim().is_empty() {
            return Err(ConfigError::MissingVar("DATABASE_URL"));
        }
        if self.max_connections == 0 {
            return Err(ConfigError::InvalidVar {
                key: "DB_MAX_CONNECTIONS",
                reason: "must be at least 1".to_string(),
            });
        }
        if self.min_connections > self.max_connections {
            return Err(ConfigError::InvalidVar {
                key: "DB_MIN_CONNECTIONS",
                reason: format!(
                    "must be less than or equal to DB_MAX_CONNECTIONS ({})",
                    self.max_connections
                ),
            });
        }
        if self.acquire_timeout_secs == 0 {
            return Err(ConfigError::InvalidVar {
                key: "DB_ACQUIRE_TIMEOUT_SECS",
                reason: "must be at least 1 second".to_string(),
            });
        }
        Ok(())
    }
}

/// Server-side session cookie and CSRF configuration.
#[derive(Debug, Clone)]
pub struct SessionSettings {
    pub cookie_name: String,
    pub csrf_cookie_name: String,
    pub ttl_hours: u64,
    pub cookie_secure: bool,
    pub cookie_domain: Option<String>,
}

impl Default for SessionSettings {
    fn default() -> Self {
        Self {
            cookie_name: "auction_session".to_string(),
            csrf_cookie_name: "csrf_token".to_string(),
            ttl_hours: 24,
            cookie_secure: false,
            cookie_domain: None,
        }
    }
}

/// Authentication security thresholds, token lifetimes, and optional initial admin bootstrap.
#[derive(Debug, Clone)]
pub struct AuthSettings {
    pub email_verification_ttl_hours: u64,
    pub password_reset_ttl_minutes: u64,
    pub login_max_attempts: u32,
    pub login_window_secs: u64,
    pub bootstrap_admin_email: Option<String>,
    pub bootstrap_admin_password: Option<String>,
    pub bootstrap_admin_name: String,
    pub bootstrap_admin_username: String,
}

impl Default for AuthSettings {
    fn default() -> Self {
        Self {
            email_verification_ttl_hours: 24,
            password_reset_ttl_minutes: 60,
            login_max_attempts: 10,
            login_window_secs: 900,
            bootstrap_admin_email: None,
            bootstrap_admin_password: None,
            bootstrap_admin_name: "Platform Administrator".to_string(),
            bootstrap_admin_username: "admin".to_string(),
        }
    }
}

/// Resend transactional email configuration.
#[derive(Debug, Clone)]
pub struct EmailSettings {
    pub resend_api_key: Option<String>,
    pub resend_api_base_url: String,
    pub from_email: String,
    pub app_base_url: String,
}

impl Default for EmailSettings {
    fn default() -> Self {
        Self {
            resend_api_key: None,
            resend_api_base_url: "https://api.resend.com".to_string(),
            from_email: "Verizon Auctions <onboarding@resend.dev>".to_string(),
            app_base_url: "http://localhost:3000".to_string(),
        }
    }
}

/// File storage configuration for immutable original uploads and generated exports.
#[derive(Debug, Clone)]
pub struct StorageSettings {
    pub local_dir: String,
    pub endpoint: Option<String>,
    pub region: String,
    pub bucket: String,
    pub access_key_id: Option<String>,
    pub secret_access_key: Option<String>,
    pub force_path_style: bool,
    pub max_upload_bytes: usize,
}

impl Default for StorageSettings {
    fn default() -> Self {
        Self {
            local_dir: "./storage".to_string(),
            endpoint: None,
            region: "us-east-1".to_string(),
            bucket: "verizon-auction-files".to_string(),
            access_key_id: None,
            secret_access_key: None,
            force_path_style: false,
            max_upload_bytes: 25 * 1024 * 1024,
        }
    }
}

/// Background worker polling settings (PostgreSQL-backed jobs).
#[derive(Debug, Clone)]
pub struct WorkerSettings {
    pub poll_interval_ms: u64,
}

impl Default for WorkerSettings {
    fn default() -> Self {
        Self {
            poll_interval_ms: 2000,
        }
    }
}

#[derive(Debug, Clone)]
pub struct LogSettings {
    pub filter: String,
    pub json_format: bool,
}

impl Settings {
    /// Load configuration from environment variables (reading `.env` if present).
    pub fn from_env() -> Result<Self, ConfigError> {
        let _ = dotenvy::dotenv();

        let env = match env::var("APP_ENV") {
            Ok(raw) if !raw.trim().is_empty() => {
                raw.parse::<AppEnv>().map_err(|reason| ConfigError::InvalidVar {
                    key: "APP_ENV",
                    reason,
                })?
            }
            _ => AppEnv::Development,
        };

        let host = env_string_or("APP_HOST", "127.0.0.1");
        let port = env_parse_or("APP_PORT", 8080_u16)?;
        let request_timeout_secs = env_parse_or("REQUEST_TIMEOUT_SECS", 30_u64)?;
        let max_body_bytes = env_parse_or("MAX_BODY_BYTES", 10 * 1024 * 1024_usize)?;
        let cors_allowed_origins = env_csv_or(
            "CORS_ALLOWED_ORIGINS",
            &[
                "http://localhost:3000",
                "http://127.0.0.1:3000",
                "http://localhost:8088",
            ],
        );
        let enable_swagger_ui = env_bool_or("ENABLE_SWAGGER_UI", !env.is_production())?;

        let database_url = env::var("DATABASE_URL")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .ok_or(ConfigError::MissingVar("DATABASE_URL"))?;
        let database = DatabaseSettings {
            url: database_url,
            max_connections: env_parse_or("DB_MAX_CONNECTIONS", 10_u32)?,
            min_connections: env_parse_or("DB_MIN_CONNECTIONS", 1_u32)?,
            acquire_timeout_secs: env_parse_or("DB_ACQUIRE_TIMEOUT_SECS", 15_u64)?,
            idle_timeout_secs: env_parse_or("DB_IDLE_TIMEOUT_SECS", 180_u64)?,
            max_lifetime_secs: env_parse_or("DB_MAX_LIFETIME_SECS", 1800_u64)?,
            slow_query_threshold_ms: env_parse_or("DB_SLOW_QUERY_THRESHOLD_MS", 1000_u64)?,
            log_statements: env_bool_or("DB_LOG_STATEMENTS", false)?,
            run_migrations: env_bool_or("DB_RUN_MIGRATIONS", false)?,
        };
        database.validate()?;

        let session_ttl_hours = env_parse_or("SESSION_TTL_HOURS", 24_u64)?;
        if session_ttl_hours == 0 {
            return Err(ConfigError::InvalidVar {
                key: "SESSION_TTL_HOURS",
                reason: "must be at least 1 hour".to_string(),
            });
        }
        let session = SessionSettings {
            cookie_name: env_string_or("SESSION_COOKIE_NAME", "auction_session"),
            csrf_cookie_name: env_string_or("CSRF_COOKIE_NAME", "csrf_token"),
            ttl_hours: session_ttl_hours,
            cookie_secure: env_bool_or("SESSION_COOKIE_SECURE", env.is_production())?,
            cookie_domain: env_optional_string("SESSION_COOKIE_DOMAIN"),
        };

        let email_verification_ttl_hours = env_parse_or("EMAIL_VERIFICATION_TTL_HOURS", 24_u64)?;
        if email_verification_ttl_hours == 0 {
            return Err(ConfigError::InvalidVar {
                key: "EMAIL_VERIFICATION_TTL_HOURS",
                reason: "must be at least 1 hour".to_string(),
            });
        }
        let password_reset_ttl_minutes = env_parse_or("PASSWORD_RESET_TTL_MINUTES", 60_u64)?;
        if password_reset_ttl_minutes == 0 {
            return Err(ConfigError::InvalidVar {
                key: "PASSWORD_RESET_TTL_MINUTES",
                reason: "must be at least 1 minute".to_string(),
            });
        }
        let login_max_attempts = env_parse_or("AUTH_LOGIN_MAX_ATTEMPTS", 10_u32)?;
        if login_max_attempts == 0 {
            return Err(ConfigError::InvalidVar {
                key: "AUTH_LOGIN_MAX_ATTEMPTS",
                reason: "must be at least 1".to_string(),
            });
        }
        let login_window_secs = env_parse_or("AUTH_LOGIN_WINDOW_SECS", 900_u64)?;
        if login_window_secs == 0 {
            return Err(ConfigError::InvalidVar {
                key: "AUTH_LOGIN_WINDOW_SECS",
                reason: "must be at least 1 second".to_string(),
            });
        }
        let auth = AuthSettings {
            email_verification_ttl_hours,
            password_reset_ttl_minutes,
            login_max_attempts,
            login_window_secs,
            bootstrap_admin_email: env_optional_string("BOOTSTRAP_ADMIN_EMAIL"),
            bootstrap_admin_password: env_optional_string("BOOTSTRAP_ADMIN_PASSWORD"),
            bootstrap_admin_name: env_string_or("BOOTSTRAP_ADMIN_NAME", "Platform Administrator"),
            bootstrap_admin_username: env_string_or("BOOTSTRAP_ADMIN_USERNAME", "admin"),
        };

        let email = EmailSettings {
            resend_api_key: env_optional_string("RESEND_API_KEY"),
            resend_api_base_url: env_string_or("RESEND_API_BASE_URL", "https://api.resend.com")
                .trim_end_matches('/')
                .to_string(),
            from_email: env_string_or("EMAIL_FROM", "Verizon Auctions <onboarding@resend.dev>"),
            app_base_url: env_string_or("APP_BASE_URL", "http://localhost:3000")
                .trim_end_matches('/')
                .to_string(),
        };

        let storage = StorageSettings {
            local_dir: env_string_or("STORAGE_LOCAL_DIR", "./storage"),
            endpoint: env_optional_string("S3_ENDPOINT"),
            region: env_string_or("S3_REGION", "us-east-1"),
            bucket: env_string_or("S3_BUCKET", "verizon-auction-files"),
            access_key_id: env_optional_string("S3_ACCESS_KEY_ID"),
            secret_access_key: env_optional_string("S3_SECRET_ACCESS_KEY"),
            force_path_style: env_bool_or("S3_FORCE_PATH_STYLE", false)?,
            max_upload_bytes: env_parse_or("MAX_UPLOAD_BYTES", 25 * 1024 * 1024_usize)?,
        };

        let poll_interval_ms = env_parse_or("WORKER_POLL_INTERVAL_MS", 2000_u64)?;
        if poll_interval_ms < 100 {
            return Err(ConfigError::InvalidVar {
                key: "WORKER_POLL_INTERVAL_MS",
                reason: "must be at least 100 ms".to_string(),
            });
        }
        let worker = WorkerSettings { poll_interval_ms };

        let filter = env_string_or(
            "RUST_LOG",
            "auction_backend=debug,tower_http=info,sqlx=warn",
        );
        let json_format = env_bool_or("LOG_JSON", env.is_production())?;

        Ok(Self {
            env,
            server: ServerSettings {
                host,
                port,
                request_timeout_secs,
                max_body_bytes,
                cors_allowed_origins,
                enable_swagger_ui,
            },
            database,
            session,
            auth,
            email,
            storage,
            worker,
            log: LogSettings {
                filter,
                json_format,
            },
        })
    }
}

fn env_optional_string(key: &'static str) -> Option<String> {
    env::var(key)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn env_string_or(key: &'static str, default: &str) -> String {
    env_optional_string(key).unwrap_or_else(|| default.to_string())
}

fn env_parse_or<T>(key: &'static str, default: T) -> Result<T, ConfigError>
where
    T: FromStr,
    T::Err: fmt::Display,
{
    match env::var(key) {
        Ok(raw) if !raw.trim().is_empty() => {
            raw.trim()
                .parse::<T>()
                .map_err(|err| ConfigError::InvalidVar {
                    key,
                    reason: err.to_string(),
                })
        }
        _ => Ok(default),
    }
}

fn env_bool_or(key: &'static str, default: bool) -> Result<bool, ConfigError> {
    match env::var(key) {
        Ok(raw) if !raw.trim().is_empty() => match raw.trim().to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" => Ok(true),
            "false" | "0" | "no" => Ok(false),
            other => Err(ConfigError::InvalidVar {
                key,
                reason: format!("expected boolean (true/false), got '{other}'"),
            }),
        },
        _ => Ok(default),
    }
}

fn env_csv_or(key: &'static str, defaults: &[&str]) -> Vec<String> {
    match env::var(key) {
        Ok(raw) if !raw.trim().is_empty() => raw
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .collect(),
        _ => defaults.iter().map(|s| (*s).to_string()).collect(),
    }
}
