//! Settings / credentials helpers.
//! Port of punch_gui.py: load_settings() and get_credentials().

use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

/// Return the base directory for settings/credentials files.
/// Mirrors Python's `BASE_DIR = os.path.dirname(os.path.abspath(__file__))`.
pub fn base_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_default())
}

/// Load a JSON settings file. Returns an empty object on any error.
///
/// Supports both plaintext and GPG-encrypted files. If the file can be
/// decrypted with GPG, the decrypted JSON is used; otherwise plaintext
/// JSON is attempted. This allows transparent migration and keeps settings
/// encrypted the same way credentials are when encryption is enabled.
pub fn load_settings<P: AsRef<Path>>(path: P) -> Value {
    let path = path.as_ref();
    if !path.exists() {
        return Value::Object(Default::default());
    }

    // Try GPG decryption first (encrypted settings/credentials).
    if let Ok(decrypted) = crate::gpg::decrypt_file(path) {
        if let Ok(v) = serde_json::from_slice::<Value>(&decrypted) {
            return v;
        }
    }

    // Fall back to plaintext JSON.
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| Value::Object(Default::default()))
}

/// Save settings to disk, encrypting with GPG when configured.
///
/// Encryption is enabled when `settings["encrypt_credentials"]` is true and
/// `settings["gpg_key"]` is non-empty. The whole settings file, including
/// embedded credentials, is encrypted when enabled.
pub fn save_settings<P: AsRef<Path>>(path: P, settings: &Value) -> Result<(), String> {
    let path = path.as_ref();
    let data = serde_json::to_string_pretty(settings)
        .map_err(|e| format!("failed to serialize settings: {}", e))?;

    let use_gpg = settings
        .get("encrypt_credentials")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let gpg_key = settings
        .get("gpg_key")
        .and_then(Value::as_str)
        .unwrap_or("");

    if use_gpg && !gpg_key.is_empty() {
        crate::gpg::encrypt_file(data.as_bytes(), path, gpg_key)
    } else {
        fs::write(path, data).map_err(|e| format!("failed to write settings: {}", e))
    }
}

/// Read credentials from a unified settings object.
pub fn credentials_from_settings(settings: &Value) -> Option<Credentials> {
    let obj = settings.get("credentials")?.as_object()?;
    Some(Credentials {
        login: obj
            .get("login")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        password: obj
            .get("password")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
    })
}

/// Embed credentials into a settings object.
pub fn set_credentials_in_settings(settings: &mut Value, creds: &Credentials) {
    let obj = settings
        .as_object_mut()
        .expect("settings should be a JSON object");
    obj.insert(
        "credentials".to_string(),
        serde_json::json!({
            "login": creds.login,
            "password": creds.password,
        }),
    );
}

/// Load legacy credentials file (plaintext or GPG-encrypted JSON).
/// Also accepts unified settings format where credentials are nested under
/// `credentials`.
fn load_legacy_credentials(creds_path: &Path) -> Option<Credentials> {
    if !creds_path.exists() {
        return None;
    }
    let raw = crate::gpg::decrypt_file(creds_path)
        .ok()
        .or_else(|| fs::read(creds_path).ok())?;
    let creds = serde_json::from_slice::<Value>(&raw).ok()?;
    if let Some(c) = credentials_from_settings(&creds) {
        return Some(c);
    }
    Some(Credentials {
        login: creds
            .get("login")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        password: creds
            .get("password")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
    })
}

/// Result of reading credentials.
pub struct Credentials {
    pub login: String,
    pub password: String,
}

/// Return credentials from unified settings, falling back to legacy
/// `credentials.json` for migration.
pub fn get_credentials(settings: &Value, legacy_creds_path: &Path) -> Credentials {
    if let Some(creds) = credentials_from_settings(settings) {
        return creds;
    }

    load_legacy_credentials(legacy_creds_path).unwrap_or(Credentials {
        login: String::new(),
        password: String::new(),
    })
}

/// Save unified settings file containing credentials.
///
/// This migrates credentials into `settings.json`; the whole file is encrypted
/// when encryption is enabled. Legacy `credentials.json` is left in place.
pub fn save_credentials<P: AsRef<Path>>(
    settings_path: P,
    settings: &Value,
    creds: &Credentials,
) -> Result<(), String> {
    let mut merged = settings.clone();
    if !merged.is_object() {
        merged = Value::Object(Default::default());
    }
    set_credentials_in_settings(&mut merged, creds);
    save_settings(settings_path, &merged)
}

/// Load settings and migrate legacy credentials into the unified settings
/// object in memory. Callers can persist the result by saving settings.
pub fn load_unified_settings<P: AsRef<Path>>(settings_path: P, legacy_creds_path: &Path) -> Value {
    let mut settings = load_settings(settings_path);
    if !settings.is_object() {
        settings = Value::Object(Default::default());
    }
    if credentials_from_settings(&settings).is_none() {
        if let Some(creds) = load_legacy_credentials(legacy_creds_path) {
            set_credentials_in_settings(&mut settings, &creds);
        }
    }
    settings
}

/// Default settings values, mirroring `SettingsDialog._DEFAULTS` in the
/// Python code. Used as a reference when building the settings dialog.
pub const DEFAULTS: &[(&str, &str)] = &[
    ("chromedriver_path", "/usr/bin/chromedriver"),
    ("antifarm_sleep", "8"),
    ("deviation", "5"),
    ("maximize_window", "true"),
    ("headless", "false"),
    ("incognito", "true"),
    ("auto_login", "true"),
    ("mute_audio", "true"),
    ("vpn_interface", "/sys/class/net/vpn0/operstate"),
    ("work_sso_location", "https://work.mykronos.com/wfd/home"),
    ("VPN Update Path", "http://work.domain.site"),
    ("encrypt_credentials", "false"),
    ("gpg_key", ""),
];

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;

    #[test]
    fn load_settings_valid_json_returns_dict() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, r#"{"antifarm_sleep": 8, "headless": true}"#).unwrap();

        let s = load_settings(&path);
        assert_eq!(s.get("antifarm_sleep").and_then(|v| v.as_i64()), Some(8));
        assert_eq!(s.get("headless").and_then(|v| v.as_bool()), Some(true));
    }

    #[test]
    fn load_settings_missing_file_returns_empty() {
        let s = load_settings(std::path::Path::new("/tmp/does-not-exist-xyz.json"));
        assert!(s.is_object());
        assert_eq!(s.as_object().unwrap().len(), 0);
    }

    #[test]
    fn load_settings_malformed_json_returns_empty() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, "{ not valid json ").unwrap();

        let s = load_settings(&path);
        assert!(s.is_object());
        assert_eq!(s.as_object().unwrap().len(), 0);
    }

    #[test]
    fn get_credentials_missing_file_returns_empty() {
        let settings = json!({});
        let c = get_credentials(&settings, std::path::Path::new("/tmp/no-creds-xyz.json"));
        assert_eq!(c.login, "");
        assert_eq!(c.password, "");
    }

    #[test]
    fn get_credentials_plaintext_reads_login_password() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("credentials.json");
        fs::write(&path, r#"{"login": "alice", "password": "test-password"}"#).unwrap();

        let settings = json!({});
        let c = get_credentials(&settings, &path);
        assert_eq!(c.login, "alice");
        assert_eq!(c.password, "test-password");
    }

    #[test]
    fn save_settings_plaintext_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let settings = json!({"auto_login": true, "VPN Update Path": "http://vpn"});
        save_settings(&path, &settings).expect("save should succeed");
        let loaded = load_settings(&path);
        assert_eq!(loaded.get("auto_login").and_then(|v| v.as_bool()), Some(true));
        assert_eq!(
            loaded.get("VPN Update Path").and_then(|v| v.as_str()),
            Some("http://vpn")
        );
    }

    #[test]
    fn save_and_get_credentials_plaintext_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let settings = json!({"auto_login": true});
        let creds = Credentials {
            login: "alice".to_string(),
            password: "test-password".to_string(),
        };
        save_credentials(&path, &settings, &creds).expect("save should succeed");
        let loaded_settings = load_settings(&path);
        let loaded = get_credentials(&loaded_settings, &dir.path().join("credentials.json"));
        assert_eq!(loaded.login, "alice");
        assert_eq!(loaded.password, "test-password");
        assert_eq!(
            loaded_settings.get("auto_login").and_then(|v| v.as_bool()),
            Some(true)
        );
    }

    #[test]
    fn load_unified_settings_migrates_legacy_credentials() {
        let dir = tempfile::tempdir().unwrap();
        let settings_path = dir.path().join("settings.json");
        let creds_path = dir.path().join("credentials.json");
        fs::write(&settings_path, r#"{"auto_login": false}"#).unwrap();
        fs::write(&creds_path, r#"{"login":"bob","password":"pw"}"#).unwrap();

        let loaded = load_unified_settings(&settings_path, &creds_path);
        let creds = get_credentials(&loaded, &creds_path);
        assert_eq!(creds.login, "bob");
        assert_eq!(creds.password, "pw");
    }

    #[test]
    fn load_settings_reads_gpg_encrypted_file_when_possible() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let keys = crate::gpg::list_keys();
        if keys.is_empty() {
            eprintln!("skipping encrypted settings test: no GPG keys available");
            return;
        }
        let settings = json!({"encrypt_credentials": true, "gpg_key": keys[0].0, "auto_login": false});
        save_settings(&path, &settings).expect("save should succeed");
        let raw = fs::read(&path).unwrap();
        // Encrypted files should not look like plaintext JSON.
        assert!(std::str::from_utf8(&raw).is_err() || !raw.starts_with(b"{"));
        let loaded = load_settings(&path);
        assert_eq!(loaded.get("auto_login").and_then(|v| v.as_bool()), Some(false));
    }
}
