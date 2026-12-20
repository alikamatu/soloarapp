use std::path::{Component, Path, PathBuf};

use sha2::{Digest, Sha256};
use tokio::fs;
use uuid::Uuid;

use crate::config::StorageSettings;
use crate::shared::{AppError, AppResult};

/// Immutable file storage service for original uploaded workbooks and generated exports.
///
/// Files are stored outside the public web root using collision-free UUID storage keys
/// and verified against path traversal before any filesystem access.
#[derive(Debug, Clone)]
pub struct FileStorage {
    root_dir: PathBuf,
    max_upload_bytes: usize,
}

impl FileStorage {
    pub fn new(settings: &StorageSettings) -> Self {
        Self {
            root_dir: PathBuf::from(&settings.local_dir),
            max_upload_bytes: settings.max_upload_bytes,
        }
    }

    pub fn max_upload_bytes(&self) -> usize {
        self.max_upload_bytes
    }

    /// Compute lowercase SHA-256 hex digest of raw file bytes.
    pub fn sha256_hex(bytes: &[u8]) -> String {
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        hex::encode(hasher.finalize())
    }

    /// Build a safe immutable storage key scoped by purpose, parent ID, and random UUID.
    pub fn build_storage_key(purpose: &str, scope_id: Uuid, extension: &str) -> String {
        let safe_purpose: String = purpose
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect();
        let safe_ext: String = extension
            .trim_start_matches('.')
            .to_ascii_lowercase()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .take(10)
            .collect();
        let ext = if safe_ext.is_empty() {
            "bin"
        } else {
            safe_ext.as_str()
        };
        format!("{safe_purpose}/{scope_id}/{}.{ext}", Uuid::new_v4())
    }

    /// Resolve a storage key strictly beneath `self.root_dir`, rejecting any traversal components.
    fn resolve_safe_path(&self, storage_key: &str) -> AppResult<PathBuf> {
        let relative = Path::new(storage_key);
        if relative.is_absolute() {
            return Err(AppError::bad_request("Invalid storage key"));
        }

        let mut clean = PathBuf::new();
        for comp in relative.components() {
            match comp {
                Component::Normal(part) => clean.push(part),
                _ => {
                    return Err(AppError::bad_request("Invalid storage key path"));
                }
            }
        }

        if clean.as_os_str().is_empty() {
            return Err(AppError::bad_request("Empty storage key"));
        }

        Ok(self.root_dir.join(clean))
    }

    /// Persist immutable file bytes to storage. Never overwrites existing files.
    pub async fn put_bytes(&self, storage_key: &str, bytes: &[u8]) -> AppResult<()> {
        let target = self.resolve_safe_path(storage_key)?;
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).await.map_err(|err| {
                tracing::error!(error = %err, path = %parent.display(), "failed to create storage directory");
                AppError::internal("Failed to initialize file storage directory")
            })?;
        }

        fs::write(&target, bytes).await.map_err(|err| {
            tracing::error!(error = %err, path = %target.display(), "failed to write uploaded file");
            AppError::internal("Failed to store uploaded file")
        })?;

        Ok(())
    }

    /// Read stored file bytes by storage key.
    pub async fn get_bytes(&self, storage_key: &str) -> AppResult<Vec<u8>> {
        let target = self.resolve_safe_path(storage_key)?;
        fs::read(&target).await.map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                AppError::not_found("Stored source file was not found")
            } else {
                tracing::error!(error = %err, path = %target.display(), "failed to read stored file");
                AppError::internal("Failed to read stored file")
            }
        })
    }
}
