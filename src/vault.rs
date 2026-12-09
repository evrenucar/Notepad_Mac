use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use chacha20poly1305::aead::{Aead, AeadCore, KeyInit, OsRng};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use security_framework::passwords::{get_generic_password, set_generic_password};
use serde::{Deserialize, Serialize};

use crate::config::app_support_dir;
use crate::document::LineEnding;

const MAGIC: &[u8; 5] = b"NPMV1";
const NONCE_LEN: usize = 12;
const KEY_LEN: usize = 32;
const KEYCHAIN_SERVICE: &str = "com.local.notepad-mac.vault";
const KEYCHAIN_ACCOUNT: &str = "master-key";
const VAULT_EXT: &str = "npvault";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DraftEntry {
    pub id: String,
    pub title: String,
    pub saved_at_unix: u64,
    pub saved_at_label: String,
    pub crlf: bool,
    pub text: String,
}

impl DraftEntry {
    pub fn line_ending(&self) -> LineEnding {
        if self.crlf {
            LineEnding::Crlf
        } else {
            LineEnding::Lf
        }
    }

    pub fn preview(&self) -> String {
        let compact: String = self
            .text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .take(2)
            .collect::<Vec<_>>()
            .join("  /  ");
        let mut out: String = compact.chars().take(120).collect();
        if compact.chars().count() > 120 {
            out.push('…');
        }
        if out.is_empty() {
            "(whitespace only)".to_owned()
        } else {
            out
        }
    }
}

pub fn vault_dir() -> PathBuf {
    app_support_dir().join("vault")
}

pub fn draft_count() -> usize {
    count_in_dir(&vault_dir())
}

pub fn archive_draft(title: &str, text: &str, line_ending: LineEnding) -> Result<DraftEntry, String> {
    let key = load_or_create_keychain_key()?;
    archive_draft_in(&vault_dir(), &key, title, text, line_ending)
}

pub fn list_drafts() -> Result<Vec<DraftEntry>, String> {
    let dir = vault_dir();
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let key = load_or_create_keychain_key()?;
    list_drafts_in(&dir, &key)
}

pub fn delete_draft(id: &str) -> Result<(), String> {
    delete_draft_in(&vault_dir(), id)
}

pub fn load_draft(id: &str) -> Result<DraftEntry, String> {
    if id.contains('/') || id.contains('\\') || id.contains("..") {
        return Err("invalid draft id".to_owned());
    }
    let key = load_or_create_keychain_key()?;
    let path = vault_dir().join(format!("{id}.{VAULT_EXT}"));
    let blob = fs::read(&path).map_err(|e| format!("read draft failed: {e}"))?;
    decrypt_payload(&key, &blob)
}

pub fn purge_all() -> Result<(), String> {
    purge_all_in(&vault_dir())
}

fn load_or_create_keychain_key() -> Result<[u8; KEY_LEN], String> {
    if let Ok(bytes) = get_generic_password(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT)
        && bytes.len() == KEY_LEN
    {
        let mut key = [0u8; KEY_LEN];
        key.copy_from_slice(&bytes);
        return Ok(key);
    }

    let generated = ChaCha20Poly1305::generate_key(&mut OsRng);
    let mut key = [0u8; KEY_LEN];
    key.copy_from_slice(generated.as_slice());

    set_generic_password(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT, &key)
        .map_err(|e| format!("macOS Keychain error: {e}"))?;
    Ok(key)
}

fn count_in_dir(dir: &Path) -> usize {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some(VAULT_EXT))
        .count()
}

fn encrypt_payload(key_bytes: &[u8; KEY_LEN], entry: &DraftEntry) -> Result<Vec<u8>, String> {
    let plaintext = toml::to_string(entry).map_err(|e| format!("serialize draft failed: {e}"))?;
    let cipher = ChaCha20Poly1305::new(Key::from_slice(key_bytes));
    let nonce = ChaCha20Poly1305::generate_nonce(&mut OsRng);
    let ciphertext = cipher
        .encrypt(&nonce, plaintext.as_bytes())
        .map_err(|_| "encryption failed".to_owned())?;

    let mut blob = Vec::with_capacity(MAGIC.len() + NONCE_LEN + ciphertext.len());
    blob.extend_from_slice(MAGIC);
    blob.extend_from_slice(nonce.as_slice());
    blob.extend_from_slice(&ciphertext);
    Ok(blob)
}

fn decrypt_payload(key_bytes: &[u8; KEY_LEN], blob: &[u8]) -> Result<DraftEntry, String> {
    if blob.len() < MAGIC.len() + NONCE_LEN + 16 || &blob[..MAGIC.len()] != MAGIC {
        return Err("invalid encrypted draft header".to_owned());
    }
    let nonce = Nonce::from_slice(&blob[MAGIC.len()..MAGIC.len() + NONCE_LEN]);
    let ciphertext = &blob[MAGIC.len() + NONCE_LEN..];

    let cipher = ChaCha20Poly1305::new(Key::from_slice(key_bytes));
    let plaintext = cipher
        .decrypt(nonce, ciphertext)
        .map_err(|_| "decryption failed (wrong key or tampered draft)".to_owned())?;

    let text = String::from_utf8(plaintext).map_err(|e| format!("utf8 decode failed: {e}"))?;
    toml::from_str(&text).map_err(|e| format!("parse draft failed: {e}"))
}

fn archive_draft_in(
    dir: &Path,
    key: &[u8; KEY_LEN],
    title: &str,
    text: &str,
    line_ending: LineEnding,
) -> Result<DraftEntry, String> {
    fs::create_dir_all(dir).map_err(|e| format!("create vault dir failed: {e}"))?;
    let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let id = format!("{}_{}", now.as_secs(), now.subsec_nanos());

    let entry = DraftEntry {
        id: id.clone(),
        title: title.to_owned(),
        saved_at_unix: now.as_secs(),
        saved_at_label: human_timestamp(),
        crlf: line_ending == LineEnding::Crlf,
        text: text.to_owned(),
    };

    let blob = encrypt_payload(key, &entry)?;
    let path = dir.join(format!("{id}.{VAULT_EXT}"));
    fs::write(&path, blob).map_err(|e| format!("write vault file failed: {e}"))?;
    let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    Ok(entry)
}

fn list_drafts_in(dir: &Path, key: &[u8; KEY_LEN]) -> Result<Vec<DraftEntry>, String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("read vault dir failed: {e}"))?;
    let mut drafts = Vec::new();

    for item in entries.flatten() {
        let path = item.path();
        if path.extension().and_then(|s| s.to_str()) != Some(VAULT_EXT) {
            continue;
        }
        if let Ok(blob) = fs::read(&path)
            && let Ok(entry) = decrypt_payload(key, &blob)
        {
            drafts.push(entry);
        }
    }

    drafts.sort_by(|a, b| b.saved_at_unix.cmp(&a.saved_at_unix).then_with(|| b.id.cmp(&a.id)));
    Ok(drafts)
}

fn delete_draft_in(dir: &Path, id: &str) -> Result<(), String> {
    if id.contains('/') || id.contains('\\') || id.contains("..") {
        return Err("invalid draft id".to_owned());
    }
    let path = dir.join(format!("{id}.{VAULT_EXT}"));
    if path.exists() {
        fs::remove_file(path).map_err(|e| format!("delete draft failed: {e}"))?;
    }
    Ok(())
}

fn purge_all_in(dir: &Path) -> Result<(), String> {
    if !dir.exists() {
        return Ok(());
    }
    let entries = fs::read_dir(dir).map_err(|e| format!("read vault dir failed: {e}"))?;
    for item in entries.flatten() {
        let path = item.path();
        if path.extension().and_then(|s| s.to_str()) == Some(VAULT_EXT) {
            let _ = fs::remove_file(path);
        }
    }
    Ok(())
}

fn human_timestamp() -> String {
    Command::new("/bin/date")
        .arg("+%b %d, %Y · %H:%M")
        .output()
        .ok()
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Recently".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_vault_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("notepad_mac_vault_{name}_{nanos}"))
    }

    #[test]
    fn encrypted_draft_round_trip_hides_plaintext_and_detects_tampering() {
        let dir = temp_vault_dir("roundtrip");
        let key = [42u8; KEY_LEN];
        let secret = "Super secret launch notes & credentials";

        let saved = archive_draft_in(&dir, &key, "Untitled", secret, LineEnding::Crlf).unwrap();
        assert_eq!(count_in_dir(&dir), 1);

        // Raw file on disk must be ciphertext and must not contain plaintext.
        let path = dir.join(format!("{}.{VAULT_EXT}", saved.id));
        let raw_bytes = fs::read(&path).unwrap();
        assert_eq!(&raw_bytes[..MAGIC.len()], MAGIC);
        assert!(
            !String::from_utf8_lossy(&raw_bytes).contains("Super secret"),
            "plaintext leaked in encrypted vault file!"
        );

        // Decryption restores original text and line ending.
        let list = list_drafts_in(&dir, &key).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].text, secret);
        assert_eq!(list[0].line_ending(), LineEnding::Crlf);

        // Tampering with ciphertext must fail authentication.
        let mut tampered = raw_bytes.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 0xFF;
        assert!(decrypt_payload(&key, &tampered).is_err());

        // Delete & purge work cleanly.
        delete_draft_in(&dir, &saved.id).unwrap();
        assert_eq!(count_in_dir(&dir), 0);

        let _ = fs::remove_dir_all(&dir);
    }
}
