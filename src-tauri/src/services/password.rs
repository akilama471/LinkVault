use pbkdf2::pbkdf2_hmac;
use sha2::Sha512;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;

use crate::db::DbManager;
use crate::error::{AppError, AppResult};
use crate::services::encryption::{self, VaultMetadata};

struct PasswordState {
    current_key: Option<Zeroizing<[u8; 32]>>,
    is_authenticated: bool,
}

pub struct PasswordService {
    vault_path: PathBuf,
    state: Mutex<PasswordState>,
}

impl PasswordService {
    pub fn new(app_data_dir: &PathBuf) -> Self {
        Self {
            vault_path: app_data_dir.join("vault.meta.json"),
            state: Mutex::new(PasswordState {
                current_key: None,
                is_authenticated: false,
            }),
        }
    }

    fn get_vault_meta(&self) -> Option<VaultMetadata> {
        let content = fs::read_to_string(&self.vault_path).ok()?;
        serde_json::from_str::<VaultMetadata>(&content).ok()
    }

    fn get_legacy_stored_hash(&self, db_manager: &DbManager) -> Option<String> {
        if !db_manager.is_database_open() {
            return None;
        }
        db_manager
            .with_db(|conn| {
                let mut stmt = conn
                    .prepare("SELECT value FROM application_settings WHERE key = 'password_hash'")?;
                let mut rows = stmt.query([])?;
                if let Some(row) = rows.next()? {
                    let val: String = row.get(0)?;
                    Ok(Some(val))
                } else {
                    Ok(None)
                }
            })
            .ok()
            .flatten()
    }

    pub fn has_password_set(&self, db_manager: &DbManager) -> bool {
        if self.vault_path.exists() || db_manager.is_encrypted_at_rest() {
            return true;
        }
        self.get_legacy_stored_hash(db_manager).is_some()
    }

    pub fn is_auth(&self, db_manager: &DbManager) -> bool {
        if !self.has_password_set(db_manager) {
            return true;
        }
        self.state.lock().map(|s| s.is_authenticated).unwrap_or(false)
    }

    pub fn check_auth(&self, db_manager: &DbManager) -> AppResult<()> {
        if self.has_password_set(db_manager) && !self.is_auth(db_manager) {
            return Err(AppError::Unauthorized);
        }
        Ok(())
    }

    pub fn set_password(&self, db_manager: &DbManager, password: &str) -> AppResult<bool> {
        if self.has_password_set(db_manager) && !self.is_auth(db_manager) {
            return Err(AppError::Message(
                "Must be authenticated to change password".into(),
            ));
        }

        let salt = encryption::generate_salt();
        let (key, verifier_hash) = encryption::derive_master_key(password, &salt)?;

        let vault_meta = VaultMetadata {
            version: 1,
            algorithm: "aes-256-gcm".into(),
            iterations: 100_000,
            salt,
            verifier_hash,
            encrypted_at: chrono::Utc::now().to_rfc3339(),
        };

        let json = serde_json::to_string_pretty(&vault_meta)?;
        fs::write(&self.vault_path, json)?;

        if db_manager.is_database_open() {
            let _ = db_manager.with_db(|conn| {
                conn.execute(
                    "DELETE FROM application_settings WHERE key = 'password_hash'",
                    [],
                )?;
                Ok(())
            });
        }

        if let Ok(mut guard) = self.state.lock() {
            guard.current_key = Some(Zeroizing::new(key));
            guard.is_authenticated = true;
        }
        Ok(true)
    }

    pub fn remove_password(&self, db_manager: &DbManager) -> AppResult<bool> {
        if self.has_password_set(db_manager) && !self.is_auth(db_manager) {
            return Err(AppError::Message(
                "Must be authenticated to remove password".into(),
            ));
        }

        let key_opt = self.state.lock().ok().and_then(|s| s.current_key.clone());
        if db_manager.is_encrypted_at_rest() && !db_manager.is_database_open() {
            if let Some(key) = key_opt {
                db_manager.unlock_and_open(&key)?;
            }
        }

        db_manager.remove_encryption_at_rest();

        if self.vault_path.exists() {
            fs::remove_file(&self.vault_path)?;
        }

        if db_manager.is_database_open() {
            let _ = db_manager.with_db(|conn| {
                conn.execute(
                    "DELETE FROM application_settings WHERE key = 'password_hash'",
                    [],
                )?;
                Ok(())
            });
        }

        if let Ok(mut guard) = self.state.lock() {
            guard.current_key = None;
            guard.is_authenticated = true;
        }
        Ok(true)
    }

    pub fn verify_password(&self, db_manager: &DbManager, password: &str) -> AppResult<bool> {
        // 1. Modern AES-GCM Vault Metadata
        if let Some(vault_meta) = self.get_vault_meta() {
            let (key, verifier_hash) = encryption::derive_master_key(password, &vault_meta.salt)?;
            let expected = hex::decode(&vault_meta.verifier_hash).unwrap_or_default();
            let actual = hex::decode(&verifier_hash).unwrap_or_default();

            let is_match = expected.len() == actual.len() && bool::from(expected.ct_eq(&actual));
            if is_match {
                if !db_manager.is_database_open() {
                    db_manager.unlock_and_open(&key)?;
                }
                if let Ok(mut guard) = self.state.lock() {
                    guard.current_key = Some(Zeroizing::new(key));
                    guard.is_authenticated = true;
                }
                return Ok(true);
            }
            return Ok(false);
        }

        // 2. Legacy PBKDF2 hash stored in application_settings (salt:hash)
        if let Some(legacy_hash) = self.get_legacy_stored_hash(db_manager) {
            let parts: Vec<&str> = legacy_hash.split(':').collect();
            if parts.len() == 2 {
                let salt = parts[0];
                let expected_hex = parts[1];
                let mut derived = [0u8; 64];
                pbkdf2_hmac::<Sha512>(password.as_bytes(), salt.as_bytes(), 100_000, &mut derived);
                let expected = hex::decode(expected_hex).unwrap_or_default();
                let is_match =
                    expected.len() == derived.len() && bool::from(expected.ct_eq(&derived));
                if is_match {
                    if let Ok(mut guard) = self.state.lock() {
                        guard.is_authenticated = true;
                    }
                    let _ = self.set_password(db_manager, password);
                    return Ok(true);
                }
                return Ok(false);
            }
        }

        Err(AppError::Message("No password is set".into()))
    }

    pub fn lock(&self, db_manager: &DbManager) -> AppResult<()> {
        let key_opt = {
            let mut guard = self.state.lock().map_err(|_| AppError::Message("lock poisoned".into()))?;
            guard.is_authenticated = false;
            guard.current_key.take()
        };

        if self.has_password_set(db_manager) {
            if let Some(key) = key_opt {
                db_manager.lock_and_encrypt(&key)?;
            }
        }
        Ok(())
    }

    pub fn shutdown(&self, db_manager: &DbManager) -> AppResult<()> {
        let key_opt = {
            let mut guard = self.state.lock().map_err(|_| AppError::Message("lock poisoned".into()))?;
            guard.current_key.take()
        };

        if self.has_password_set(db_manager) {
            if let Some(key) = key_opt {
                db_manager.lock_and_encrypt(&key)?;
                return Ok(());
            }
        }
        db_manager.close();
        Ok(())
    }
}
