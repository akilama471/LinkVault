use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use pbkdf2::pbkdf2_hmac;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::Sha512;
use std::fs::{self, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::path::Path;

use crate::error::{AppError, AppResult};

const MAGIC: &[u8; 6] = b"LVENC1";
const IV_LEN: usize = 12;
const TAG_LEN: usize = 16;
const KEY_LEN: usize = 32;
const ITERATIONS: u32 = 100_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultMetadata {
    pub version: u32,
    pub algorithm: String,
    pub iterations: u32,
    pub salt: String,
    pub verifier_hash: String,
    pub encrypted_at: String,
}

/// Derives a 256-bit AES key and 32-byte hex verifier hash using PBKDF2-HMAC-SHA512.
pub fn derive_master_key(password: &str, salt_hex: &str) -> AppResult<([u8; KEY_LEN], String)> {
    let salt = hex::decode(salt_hex)
        .map_err(|e| AppError::Message(format!("invalid salt hex: {e}")))?;
    let mut derived = [0u8; 64];
    pbkdf2_hmac::<Sha512>(password.as_bytes(), &salt, ITERATIONS, &mut derived);

    let mut key = [0u8; KEY_LEN];
    key.copy_from_slice(&derived[..KEY_LEN]);
    let verifier_hash = hex::encode(&derived[KEY_LEN..64]);
    Ok((key, verifier_hash))
}

/// Generates a 16-byte cryptographically secure random salt as hex.
pub fn generate_salt() -> String {
    let mut salt = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut salt);
    hex::encode(salt)
}

/// Encrypts a file using authenticated AES-256-GCM.
/// Container format: [MAGIC: 6B][IV: 12B][TAG: 16B][CIPHERTEXT...]
pub fn encrypt_file(source_path: &Path, dest_path: &Path, key: &[u8; KEY_LEN]) -> AppResult<()> {
    if !source_path.exists() {
        return Err(AppError::Message(format!(
            "Source file does not exist: {}",
            source_path.display()
        )));
    }

    let plaintext = fs::read(source_path)?;
    let mut iv = [0u8; IV_LEN];
    rand::thread_rng().fill_bytes(&mut iv);

    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|e| AppError::Message(format!("invalid cipher key: {e}")))?;
    let nonce = Nonce::from_slice(&iv);
    let ct_with_tag = cipher
        .encrypt(nonce, plaintext.as_ref())
        .map_err(|e| AppError::Message(format!("encryption failed: {e}")))?;

    if ct_with_tag.len() < TAG_LEN {
        return Err(AppError::Message("encrypted output missing GCM tag".into()));
    }
    let split_idx = ct_with_tag.len() - TAG_LEN;
    let ciphertext = &ct_with_tag[..split_idx];
    let tag = &ct_with_tag[split_idx..];

    let mut output = Vec::with_capacity(MAGIC.len() + IV_LEN + TAG_LEN + ciphertext.len());
    output.extend_from_slice(MAGIC);
    output.extend_from_slice(&iv);
    output.extend_from_slice(tag);
    output.extend_from_slice(ciphertext);

    let temp_dest = dest_path.with_extension(format!(
        "tmp.{}",
        chrono::Utc::now().timestamp_millis()
    ));
    fs::write(&temp_dest, &output)?;
    if dest_path.exists() {
        fs::remove_file(dest_path)?;
    }
    fs::rename(&temp_dest, dest_path)?;
    Ok(())
}

/// Decrypts an LVENC1 AES-256-GCM encrypted file.
pub fn decrypt_file(source_path: &Path, dest_path: &Path, key: &[u8; KEY_LEN]) -> AppResult<()> {
    if !source_path.exists() {
        return Err(AppError::Message(format!(
            "Encrypted source file not found: {}",
            source_path.display()
        )));
    }

    let data = fs::read(source_path)?;
    let header_len = MAGIC.len() + IV_LEN + TAG_LEN;
    if data.len() < header_len {
        return Err(AppError::Message(
            "Encrypted file header is corrupted or too short".into(),
        ));
    }

    if &data[..MAGIC.len()] != MAGIC {
        return Err(AppError::Message(
            "Unrecognized encrypted container magic header".into(),
        ));
    }

    let mut offset = MAGIC.len();
    let iv = &data[offset..offset + IV_LEN];
    offset += IV_LEN;
    let tag = &data[offset..offset + TAG_LEN];
    offset += TAG_LEN;
    let ciphertext = &data[offset..];

    let mut ct_with_tag = Vec::with_capacity(ciphertext.len() + TAG_LEN);
    ct_with_tag.extend_from_slice(ciphertext);
    ct_with_tag.extend_from_slice(tag);

    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|e| AppError::Message(format!("invalid cipher key: {e}")))?;
    let nonce = Nonce::from_slice(iv);
    let plaintext = cipher.decrypt(nonce, ct_with_tag.as_ref()).map_err(|e| {
        AppError::Message(format!(
            "Decryption failed: Invalid master password or corrupted database (MAC verification error: {e})"
        ))
    })?;

    let temp_dest = dest_path.with_extension(format!(
        "tmp.{}",
        chrono::Utc::now().timestamp_millis()
    ));
    fs::write(&temp_dest, &plaintext)?;
    if dest_path.exists() {
        fs::remove_file(dest_path)?;
    }
    fs::rename(&temp_dest, dest_path)?;
    Ok(())
}

/// Overwrites a file with random cryptographic bytes before unlinking.
pub fn secure_shred_file(file_path: &Path) {
    if !file_path.exists() {
        return;
    }

    let shred_result: std::io::Result<()> = (|| {
        let size = fs::metadata(file_path)?.len() as usize;
        let mut file = OpenOptions::new().write(true).open(file_path)?;
        if size > 0 {
            let buf_len = size.min(65536);
            let mut rand_buf = vec![0u8; buf_len];
            rand::thread_rng().fill_bytes(&mut rand_buf);
            file.seek(SeekFrom::Start(0))?;
            let mut written = 0;
            while written < size {
                let chunk = (size - written).min(buf_len);
                file.write_all(&rand_buf[..chunk])?;
                written += chunk;
            }
            file.sync_all()?;
        }
        drop(file);
        fs::remove_file(file_path)?;
        Ok(())
    })();

    if shred_result.is_err() {
        let _ = fs::remove_file(file_path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_encrypt_decrypt() {
        let dir = std::env::temp_dir().join(format!("lv_test_{}", rand::random::<u64>()));
        fs::create_dir_all(&dir).unwrap();
        let src = dir.join("plain.bin");
        let enc = dir.join("plain.bin.enc");
        let dec = dir.join("plain_dec.bin");

        let payload = b"SQLite format 3\0test payload 1234567890";
        fs::write(&src, payload).unwrap();

        let salt = generate_salt();
        let (key, verifier) = derive_master_key("super-secret", &salt).unwrap();
        assert_eq!(verifier.len(), 64);

        encrypt_file(&src, &enc, &key).unwrap();
        let enc_bytes = fs::read(&enc).unwrap();
        assert_eq!(&enc_bytes[..6], b"LVENC1");

        decrypt_file(&enc, &dec, &key).unwrap();
        assert_eq!(fs::read(&dec).unwrap(), payload);

        let _ = fs::remove_dir_all(&dir);
    }
}
