//! GPG helpers.
//! Port of credentials_dialog.py GPG functions using std::process::Command
//! (shelling out to the system `gpg` binary, exactly as the Python code does).

use std::io::Write;
use std::path::Path;

/// Decrypt a file with GPG. Returns the plaintext bytes on success.
pub fn decrypt_file(path: &Path) -> Result<Vec<u8>, String> {
    let output = std::process::Command::new("gpg")
        .args(["--quiet", "--batch", "--yes", "--decrypt"])
        .arg(path)
        .output()
        .map_err(|e| format!("failed to run gpg: {}", e))?;

    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(String::from_utf8_lossy(&output.stderr).to_string())
    }
}

/// Encrypt `data` and write it to `path`, addressed to `recipient`.
pub fn encrypt_file(data: &[u8], path: &Path, recipient: &str) -> Result<(), String> {
    let mut child = std::process::Command::new("gpg")
        .args([
            "--quiet",
            "--batch",
            "--yes",
            "--recipient",
            recipient,
            "--output",
            path.to_str().ok_or("invalid path")?,
            "--encrypt",
        ])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("failed to run gpg: {}", e))?;

    {
        let stdin = child.stdin.as_mut().ok_or("failed to open gpg stdin")?;
        stdin.write_all(data).map_err(|e| format!("failed to write to gpg: {}", e))?;
    }

    let output = child
        .wait_with_output()
        .map_err(|e| format!("failed to wait for gpg: {}", e))?;

    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).to_string())
    }
}

/// List GPG public keys from the keyring.
///
/// Parses `gpg --list-keys --with-colons` output, returning
/// `(key_id, uid)` tuples. Returns an empty vector if gpg is missing or
/// there are no keys — matching the Python behaviour.
pub fn list_keys() -> Vec<(String, String)> {
    let output = match std::process::Command::new("gpg")
        .args(["--list-keys", "--with-colons"])
        .output()
    {
        Ok(o) => o,
        Err(_) => return Vec::new(),
    };

    if !output.status.success() {
        return Vec::new();
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut keys: Vec<(String, String)> = Vec::new();
    let mut current_id: Option<String> = None;

    for line in stdout.lines() {
        let parts: Vec<&str> = line.split(':').collect();
        if parts.is_empty() {
            continue;
        }
        match parts[0] {
            "pub" => {
                if parts.len() > 4 {
                    let fingerprint = parts[4];
                    if !fingerprint.is_empty() {
                        let len = fingerprint.len();
                        let start = len.saturating_sub(8);
                        current_id = Some(fingerprint[start..].to_string());
                    }
                }
            }
            "uid" => {
                if let Some(ref id) = current_id {
                    if parts.len() > 9 {
                        keys.push((id.clone(), parts[9].to_string()));
                    }
                    current_id = None;
                }
            }
            _ => {}
        }
    }

    keys
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_keys_returns_empty_when_no_keys_or_gpg_missing() {
        // gpg may or may not have keys; either way list_keys() must not panic
        // and returns a Vec (possibly empty).
        let _keys = list_keys();
    }

    #[test]
    fn encrypt_then_decrypt_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let creds_path = dir.path().join("credentials.json");

        // Encrypt requires a real GPG recipient; skip if none available.
        let keys = list_keys();
        if keys.is_empty() {
            eprintln!("skipping GPG round-trip test: no GPG keys available");
            return;
        }

        let recipient = &keys[0].0;
        let data = br#"{"login": "alice", "password": "test-password"}"#;

        assert!(encrypt_file(data, &creds_path, recipient).is_ok());

        let decrypted = decrypt_file(&creds_path).expect("decrypt should succeed");
        let decrypted_str = String::from_utf8_lossy(&decrypted);
        assert!(decrypted_str.contains("alice"));
        assert!(decrypted_str.contains("test-password"));
    }
}
