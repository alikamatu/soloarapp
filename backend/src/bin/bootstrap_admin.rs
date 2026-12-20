use std::env;
use std::error::Error;

use auction_backend::config::{database, Settings};
use auction_backend::init_tracing;
use auction_backend::modules::users::service::bootstrap_admin;

/// Idempotent CLI binary to create an initial or additional administrator account.
///
/// Usage:
///   BOOTSTRAP_ADMIN_EMAIL=admin@example.com BOOTSTRAP_ADMIN_PASSWORD='...' bootstrap-admin
///   bootstrap-admin --email admin@example.com --password '...' --name 'Jane Admin' --username admin
#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let settings = Settings::from_env()?;
    init_tracing(&settings.log);

    let mut email = settings.auth.bootstrap_admin_email.clone();
    let mut password = settings.auth.bootstrap_admin_password.clone();
    let mut name = settings.auth.bootstrap_admin_name.clone();
    let mut username: Option<String> = Some(settings.auth.bootstrap_admin_username.clone());

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--email" => email = args.next(),
            "--password" => password = args.next(),
            "--name" => {
                if let Some(v) = args.next() {
                    name = v;
                }
            }
            "--username" => username = args.next(),
            "--help" | "-h" => {
                println!(
                    "Usage: bootstrap-admin [--email EMAIL] [--password PASSWORD] [--name NAME] [--username USERNAME]\n\
                     Falls back to BOOTSTRAP_ADMIN_EMAIL, BOOTSTRAP_ADMIN_PASSWORD, BOOTSTRAP_ADMIN_NAME, BOOTSTRAP_ADMIN_USERNAME."
                );
                return Ok(());
            }
            other => {
                return Err(format!("unknown argument '{other}'; pass --help for usage").into());
            }
        }
    }

    let email = email
        .filter(|v| !v.trim().is_empty())
        .ok_or("admin email is required (set BOOTSTRAP_ADMIN_EMAIL or pass --email)")?;
    let password = password
        .filter(|v| !v.is_empty())
        .ok_or("admin password is required (set BOOTSTRAP_ADMIN_PASSWORD or pass --password)")?;

    let mut cli_db_settings = settings.database.clone();
    cli_db_settings.max_connections = 2;
    cli_db_settings.min_connections = 1;
    cli_db_settings.acquire_timeout_secs = cli_db_settings.acquire_timeout_secs.max(15);

    let db_pool = database::create_pool(&cli_db_settings).await?;

    if settings.database.run_migrations {
        database::run_migrations(&db_pool).await?;
    }

    match bootstrap_admin(&db_pool, &email, &password, &name, username.as_deref()).await? {
        Some(admin_id) => {
            tracing::info!(
                admin_id = %admin_id,
                email = %email.trim().to_ascii_lowercase(),
                "administrator account created successfully"
            );
            println!("Created administrator account {admin_id} ({email})");
        }
        None => {
            tracing::info!(
                email = %email.trim().to_ascii_lowercase(),
                "administrator account already exists; no changes made"
            );
            println!("Account with email {email} already exists; skipped.");
        }
    }

    db_pool.close().await;
    Ok(())
}
