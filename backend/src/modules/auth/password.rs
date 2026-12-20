use std::sync::OnceLock;

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use rand::rngs::OsRng;
use rand::RngCore;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::shared::{AppError, AppResult, FieldError};

pub const MIN_PASSWORD_LEN: usize = 12;
pub const MAX_PASSWORD_LEN: usize = 128;

/// OWASP-recommended Argon2id parameters (19 MiB memory, 2 iterations, 1 lane).
fn build_argon2() -> AppResult<Argon2<'static>> {
    let params = Params::new(19_456, 2, 1, None)
        .map_err(|err| AppError::internal(format!("failed to construct Argon2id params: {err}")))?;
    Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, params))
}

fn hash_password_sync(password: &str) -> AppResult<String> {
    let argon2 = build_argon2()?;
    let mut salt_bytes = [0_u8; 16];
    OsRng.fill_bytes(&mut salt_bytes);
    let salt = SaltString::encode_b64(&salt_bytes)
        .map_err(|err| AppError::internal(format!("failed to encode password salt: {err}")))?;

    argon2
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|err| AppError::internal(format!("failed to hash password: {err}")))
}

fn verify_password_sync(password: &str, phc_hash: &str) -> AppResult<bool> {
    let parsed = PasswordHash::new(phc_hash)
        .map_err(|err| AppError::internal(format!("stored password hash is malformed: {err}")))?;
    let argon2 = build_argon2()?;
    Ok(argon2.verify_password(password.as_bytes(), &parsed).is_ok())
}

/// Hash a plaintext password with Argon2id on a blocking thread pool.
pub async fn hash_password(password: String) -> AppResult<String> {
    tokio::task::spawn_blocking(move || hash_password_sync(&password))
        .await
        .map_err(|err| AppError::internal(format!("password hashing task panicked: {err}")))?
}

/// Verify a plaintext password against an Argon2id PHC hash on a blocking thread pool.
pub async fn verify_password(password: String, phc_hash: String) -> AppResult<bool> {
    tokio::task::spawn_blocking(move || verify_password_sync(&password, &phc_hash))
        .await
        .map_err(|err| AppError::internal(format!("password verification task panicked: {err}")))?
}

/// Perform an equivalent-work Argon2id verification against a dummy hash when an account
/// is not found during login, mitigating user-enumeration timing side channels.
pub async fn verify_dummy_password(password: String) {
    static DUMMY_HASH: OnceLock<String> = OnceLock::new();
    let _ = tokio::task::spawn_blocking(move || {
        let hash = DUMMY_HASH.get_or_init(|| {
            hash_password_sync("DummyTimingMitigation!2026#Verizon")
                .expect("dummy Argon2id hash generation must succeed")
        });
        let _ = verify_password_sync(&password, hash);
    })
    .await;
}

/// Validate password complexity against platform security requirements.
pub fn validate_password_strength(field: &str, password: &str) -> Vec<FieldError> {
    let mut errors = Vec::new();
    let char_count = password.chars().count();

    if char_count < MIN_PASSWORD_LEN {
        errors.push(FieldError::with_code(
            field,
            "PASSWORD_TOO_SHORT",
            format!("Password must be at least {MIN_PASSWORD_LEN} characters"),
        ));
    }
    if char_count > MAX_PASSWORD_LEN {
        errors.push(FieldError::with_code(
            field,
            "PASSWORD_TOO_LONG",
            format!("Password must be at most {MAX_PASSWORD_LEN} characters"),
        ));
    }
    if !password.chars().any(|c| c.is_ascii_uppercase()) {
        errors.push(FieldError::with_code(
            field,
            "PASSWORD_MISSING_UPPERCASE",
            "Include at least one uppercase letter",
        ));
    }
    if !password.chars().any(|c| c.is_ascii_lowercase()) {
        errors.push(FieldError::with_code(
            field,
            "PASSWORD_MISSING_LOWERCASE",
            "Include at least one lowercase letter",
        ));
    }
    if !password.chars().any(|c| c.is_ascii_digit()) {
        errors.push(FieldError::with_code(
            field,
            "PASSWORD_MISSING_NUMBER",
            "Include at least one number",
        ));
    }
    if !password.chars().any(|c| !c.is_ascii_alphanumeric()) {
        errors.push(FieldError::with_code(
            field,
            "PASSWORD_MISSING_SYMBOL",
            "Include at least one symbol",
        ));
    }

    errors
}

/// Generate a cryptographically random 256-bit URL-safe opaque token.
pub fn generate_opaque_token() -> String {
    let mut bytes = [0_u8; 32];
    OsRng.fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

/// Compute a lowercase hex SHA-256 digest for storing and looking up opaque tokens.
pub fn hash_token(raw_token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(raw_token.as_bytes());
    hex::encode(hasher.finalize())
}

/// Compare a candidate plaintext token against a stored SHA-256 hex digest in constant time.
pub fn constant_time_hash_eq(raw_candidate: &str, expected_hex_hash: &str) -> bool {
    let candidate_hash = hash_token(raw_candidate);
    let a = candidate_hash.as_bytes();
    let b = expected_hex_hash.as_bytes();
    a.len() == b.len() && bool::from(a.ct_eq(b))
}
