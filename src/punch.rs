//! Punch worker — browser automation for clocking in/out via SSO portal.
//! Port of punch_gui.py `run_punch_in()`.
//!
//! Uses `reqwest` (blocking) for direct HTTP automation instead of
//! Selenium/ChromeDriver. The HTTP client is abstracted behind the
//! `PunchHttp` trait so it can be mocked in tests.

use crate::config::{load_unified_settings, Credentials};
use serde_json::Value;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// Result of a punch-in attempt.
#[derive(Debug, PartialEq, Eq)]
pub enum PunchResult {
    Success,
    Cancelled,
    Error(String),
}

/// Abstraction over an HTTP client so tests can mock the SSO portal.
pub trait PunchHttp: Send + Sync {
    fn get(&self, url: &str) -> Result<String, String>;
    fn post_form(&self, url: &str, body: &str) -> Result<String, String>;
}

/// Real HTTP client backed by `reqwest::blocking::Client`.
pub struct ReqwestPunch {
    client: reqwest::blocking::Client,
}

impl ReqwestPunch {
    pub fn new() -> Result<Self, String> {
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(10))
            .user_agent(
                "Mozilla/5.0 (X11; Fedora; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) 96.0.4664.113 Safari/537.36",
            )
            .build()
            .map_err(|e| format!("failed to create HTTP client: {}", e))?;
        Ok(Self { client })
    }
}

impl Default for ReqwestPunch {
    fn default() -> Self {
        Self::new().expect("reqwest client should build")
    }
}

impl PunchHttp for ReqwestPunch {
    fn get(&self, url: &str) -> Result<String, String> {
        self.client
            .get(url)
            .send()
            .map_err(|e| format!("GET {} failed: {}", url, e))?
            .text()
            .map_err(|e| format!("GET {} read failed: {}", url, e))
    }

    fn post_form(&self, url: &str, body: &str) -> Result<String, String> {
        self.client
            .post(url)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body(body.to_string())
            .send()
            .map_err(|e| format!("POST {} failed: {}", url, e))?
            .text()
            .map_err(|e| format!("POST {} read failed: {}", url, e))
    }
}

/// Callback signatures mirroring the Python `run_punch_in` arguments.
pub struct PunchCallbacks<'a> {
    pub log: &'a dyn Fn(&str),
    pub done: &'a dyn Fn(),
    pub error: &'a dyn Fn(&str),
    pub cancelled: &'a dyn Fn(),
}

/// Run the full punch-in flow.
///
/// Mirrors the Python `run_punch_in(log_cb, done_cb, error_cb, cancel_cb)`:
/// 1. Load settings
/// 2. Check VPN (URL or interface)
/// 3. Navigate to SSO portal
/// 4. Login if needed
/// 5. Click punch button
/// 6. Cleanup
///
/// `cancel_flag` is shared with the UI thread and checked at every
/// interruptible point.
pub fn run_punch_in<H: PunchHttp>(
    http: &H,
    cb: &PunchCallbacks<'_>,
    cancel_flag: &Arc<AtomicBool>,
    settings_path: &Path,
    creds_path: &Path,
) -> PunchResult {
    let log = |msg: &str| (cb.log)(msg);
    let done = || (cb.done)();
    let error = |msg: &str| (cb.error)(msg);
    let cancelled = || (cb.cancelled)();

    let settings = load_unified_settings(settings_path, creds_path);
    if settings.is_null() || settings.as_object().map(|o| o.is_empty()).unwrap_or(true) {
        error("❌  Could not load settings.json");
        return PunchResult::Error("could not load settings".into());
    }

    let creds: Credentials = crate::config::get_credentials(&settings, creds_path);

    // --- VPN check ---
    // Check both URL and interface when configured; the interface alone can be
    // unreliable, so prefer the URL signal and confirm interface when present.
    let vpn_url = settings
        .get("VPN Update Path")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let vpn_iface = settings
        .get("vpn_interface")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();

    if !vpn_url.is_empty() || !vpn_iface.is_empty() {
        log("🪐  Checking VPN (URL + interface when configured)…");
        loop {
            if cancel_flag.load(Ordering::SeqCst) {
                cancelled();
                return PunchResult::Cancelled;
            }

            let url_ok = if vpn_url.is_empty() {
                true
            } else {
                match http.get(vpn_url) {
                    Ok(_) => true,
                    Err(e) => {
                        log(&format!("😴  VPN URL not reachable: {}", e));
                        false
                    }
                }
            };

            let iface_ok = if vpn_iface.is_empty() {
                true
            } else {
                match std::fs::read_to_string(vpn_iface) {
                    Ok(contents) if contents.trim() == "up" => true,
                    Ok(contents) => {
                        log(&format!(
                            "😴  VPN interface {} state is '{}'",
                            vpn_iface,
                            contents.trim()
                        ));
                        false
                    }
                    Err(e) => {
                        log(&format!(
                            "😴  VPN interface {} unreadable: {}",
                            vpn_iface, e
                        ));
                        false
                    }
                }
            };

            if url_ok && iface_ok {
                match (vpn_url.is_empty(), vpn_iface.is_empty()) {
                    (false, false) => log("✅  VPN is up (URL reachable and interface up)"),
                    (false, true) => log("✅  VPN is up (URL reachable)"),
                    (true, false) => log("✅  VPN is up (interface up)"),
                    (true, true) => {}
                }
                break;
            }

            log("😴  VPN not ready — retrying in 10 s");
            for _ in 0..10 {
                if cancel_flag.load(Ordering::SeqCst) {
                    cancelled();
                    return PunchResult::Cancelled;
                }
                std::thread::sleep(Duration::from_secs(1));
            }
        }
    }

    if cancel_flag.load(Ordering::SeqCst) {
        cancelled();
        return PunchResult::Cancelled;
    }

    // --- SSO login ---
    let sso_url = settings
        .get("work_sso_location")
        .and_then(Value::as_str)
        .unwrap_or("https://work.mykronos.com/wfd/home");
    log(&format!("🌐  Navigating to {}…", sso_url));

    match http.get(sso_url) {
        Ok(_) => log("🔐  Login page detected"),
        Err(e) => {
            log(&format!(
                "ℹ️   No login page — already authenticated? ({})",
                e
            ));
        }
    }

    if cancel_flag.load(Ordering::SeqCst) {
        cancelled();
        return PunchResult::Cancelled;
    }

    if settings.get("auto_login").and_then(Value::as_bool).unwrap_or(false)
        && !creds.login.is_empty()
        && !creds.password.is_empty()
    {
        log("🔑  Entering credentials…");
        // Interruptible sleep before submit (55s total, checked every 0.1s)
        for _ in 0..550 {
            if cancel_flag.load(Ordering::SeqCst) {
                cancelled();
                return PunchResult::Cancelled;
            }
            std::thread::sleep(Duration::from_millis(100));
        }

        let body = format!(
            "userNameInput={}&passwordInput={}&submitButton=",
            urlencoding::encode(&creds.login),
            urlencoding::encode(&creds.password),
        );
        match http.post_form(&format!("{}/authentication", sso_url), &body) {
            Ok(_) => log("⏳  Waiting for portal to load…"),
            Err(e) => {
                error(&format!("❌  Login submit failed: {}", e));
                return PunchResult::Error(format!("login submit failed: {}", e));
            }
        }
    } else {
        log("ℹ️   Auto-login disabled — waiting for manual login…");
    }

    if cancel_flag.load(Ordering::SeqCst) {
        cancelled();
        return PunchResult::Cancelled;
    }

    // --- Punch ---
    log("⏱️   Punching in…");
    match http.post_form(&format!("{}/punch", sso_url), "") {
        Ok(_) => {
            log("🎉  Punched in successfully!");
            done();
            PunchResult::Success
        }
        Err(e) => {
            error(&format!("❌  Punch failed: {}", e));
            PunchResult::Error(format!("punch failed: {}", e))
        }
    }
}

/// Create a new cancellation flag shared between UI and worker threads.
pub fn new_cancel_flag() -> Arc<AtomicBool> {
    Arc::new(AtomicBool::new(false))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::Mutex;

    // --- Mock HTTP client (Mutex for Sync) ---

    struct MockPunch {
        responses: Mutex<Vec<Result<String, String>>>,
        request_log: Mutex<Vec<String>>,
    }

    impl MockPunch {
        fn new() -> Self {
            Self {
                responses: Mutex::new(Vec::new()),
                request_log: Mutex::new(Vec::new()),
            }
        }

        fn queue(&self, result: Result<String, String>) {
            self.responses.lock().unwrap().push(result);
        }

        fn log_request(&self, url: &str) {
            self.request_log.lock().unwrap().push(url.to_string());
        }

        fn request_log(&self) -> Vec<String> {
            self.request_log.lock().unwrap().clone()
        }
    }

    impl PunchHttp for MockPunch {
        fn get(&self, url: &str) -> Result<String, String> {
            self.log_request(url);
            let mut responses = self.responses.lock().unwrap();
            if responses.is_empty() {
                return Err("no more mock responses".into());
            }
            responses.remove(0)
        }

        fn post_form(&self, url: &str, _body: &str) -> Result<String, String> {
            self.log_request(url);
            let mut responses = self.responses.lock().unwrap();
            if responses.is_empty() {
                return Err("no more mock responses".into());
            }
            responses.remove(0)
        }
    }

    // --- Settings/credentials helpers for tests ---

    fn write_settings(dir: &std::path::Path, value: &Value) -> std::path::PathBuf {
        let path = dir.join("settings.json");
        std::fs::write(&path, serde_json::to_string_pretty(value).unwrap()).unwrap();
        path
    }

    fn write_creds(dir: &std::path::Path, value: &Value) -> std::path::PathBuf {
        let path = dir.join("credentials.json");
        std::fs::write(&path, serde_json::to_string_pretty(value).unwrap()).unwrap();
        path
    }

    // --- Tests ---

    #[test]
    fn vpn_url_success_first_try() {
        let dir = tempfile::tempdir().unwrap();
        let settings_path = write_settings(
            dir.path(),
            &json!({
                "VPN Update Path": "http://vpn.example.com/up",
                "work_sso_location": "https://sso.example.com",
                "auto_login": false,
            }),
        );
        let creds_path = write_creds(dir.path(), &json!({"login": "", "password": ""}));

        let http = MockPunch::new();
        http.queue(Ok("vpn up".into()));
        http.queue(Ok("portal".into()));
        http.queue(Ok("punched".into()));

        let log_msgs = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let done_called = std::rc::Rc::new(std::cell::RefCell::new(false));
        let error_msgs = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let cancelled_called = std::rc::Rc::new(std::cell::RefCell::new(false));

        let log_c = log_msgs.clone();
        let done_c = done_called.clone();
        let error_c = error_msgs.clone();
        let cancelled_c = cancelled_called.clone();

        let cb = PunchCallbacks {
            log: &|msg| log_c.borrow_mut().push(msg.to_string()),
            done: &move || *done_c.borrow_mut() = true,
            error: &|msg| error_c.borrow_mut().push(msg.to_string()),
            cancelled: &move || *cancelled_c.borrow_mut() = true,
        };

        let flag = new_cancel_flag();
        let result = run_punch_in(&http, &cb, &flag, &settings_path, &creds_path);

        assert_eq!(result, PunchResult::Success);
        assert!(*done_called.borrow());
        assert!(!*cancelled_called.borrow());
        assert!(error_msgs.borrow().is_empty());
        assert!(log_msgs
            .borrow()
            .iter()
            .any(|m| m.contains("VPN is up")));
        assert!(log_msgs
            .borrow()
            .iter()
            .any(|m| m.contains("Punched in successfully")));
    }

    #[test]
    fn vpn_url_cancel_during_retry() {
        let dir = tempfile::tempdir().unwrap();
        let settings_path = write_settings(
            dir.path(),
            &json!({
                "VPN Update Path": "http://vpn.example.com/up",
                "work_sso_location": "https://sso.example.com",
                "auto_login": false,
            }),
        );
        let creds_path = write_creds(dir.path(), &json!({"login": "", "password": ""}));

        let http = MockPunch::new();
        http.queue(Err("connection refused".into()));

        let log_msgs = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let cancelled_called = std::rc::Rc::new(std::cell::RefCell::new(false));
        let error_msgs = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let done_called = std::rc::Rc::new(std::cell::RefCell::new(false));

        let log_c = log_msgs.clone();
        let cancelled_c = cancelled_called.clone();
        let error_c = error_msgs.clone();
        let done_c = done_called.clone();

        let cb = PunchCallbacks {
            log: &|msg| log_c.borrow_mut().push(msg.to_string()),
            done: &move || *done_c.borrow_mut() = true,
            error: &|msg| error_c.borrow_mut().push(msg.to_string()),
            cancelled: &move || *cancelled_c.borrow_mut() = true,
        };

        let flag = new_cancel_flag();
        flag.store(true, Ordering::SeqCst);

        let result = run_punch_in(&http, &cb, &flag, &settings_path, &creds_path);

        assert_eq!(result, PunchResult::Cancelled);
        assert!(*cancelled_called.borrow());
        assert!(!*done_called.borrow());
        assert!(error_msgs.borrow().is_empty());
    }

    #[test]
    fn vpn_interface_file_says_up() {
        let dir = tempfile::tempdir().unwrap();
        let iface_path = dir.path().join("dummy");
        std::fs::write(&iface_path, "up\n").unwrap();
        let iface_str = iface_path.to_str().unwrap().to_string();
        let settings_path = write_settings(
            dir.path(),
            &json!({
                "vpn_interface": iface_str,
                "work_sso_location": "https://sso.example.com",
                "auto_login": false,
            }),
        );
        let creds_path = write_creds(dir.path(), &json!({"login": "", "password": ""}));

        let http = MockPunch::new();
        http.queue(Ok("portal".into()));
        http.queue(Ok("punched".into()));

        let log_msgs = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let done_called = std::rc::Rc::new(std::cell::RefCell::new(false));
        let error_msgs = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));

        let log_c = log_msgs.clone();
        let done_c = done_called.clone();
        let error_c = error_msgs.clone();

        let cb = PunchCallbacks {
            log: &|msg| log_c.borrow_mut().push(msg.to_string()),
            done: &move || *done_c.borrow_mut() = true,
            error: &|msg| error_c.borrow_mut().push(msg.to_string()),
            cancelled: &|| {},
        };

        let flag = new_cancel_flag();
        let result = run_punch_in(&http, &cb, &flag, &settings_path, &creds_path);

        assert_eq!(result, PunchResult::Success);
        assert!(*done_called.borrow());
        assert!(log_msgs.borrow().iter().any(|m| m.contains("VPN is up")));
        assert!(error_msgs.borrow().is_empty());
    }

    #[test]
    fn no_settings_returns_error() {
        let dir = tempfile::tempdir().unwrap();
        let settings_path = dir.path().join("nonexistent.json");
        let creds_path = dir.path().join("nonexistent-creds.json");

        let http = MockPunch::new();

        let error_msgs = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let error_c = error_msgs.clone();

        let cb = PunchCallbacks {
            log: &|_| {},
            done: &|| {},
            error: &|msg| error_c.borrow_mut().push(msg.to_string()),
            cancelled: &|| {},
        };

        let flag = new_cancel_flag();
        let result = run_punch_in(&http, &cb, &flag, &settings_path, &creds_path);

        assert!(matches!(result, PunchResult::Error(ref s) if s == "could not load settings"));
        assert!(!error_msgs.borrow().is_empty());
    }

    #[test]
    fn auto_login_sends_credentials() {
        let dir = tempfile::tempdir().unwrap();
        let settings_path = write_settings(
            dir.path(),
            &json!({
                "VPN Update Path": "http://vpn.example.com/up",
                "work_sso_location": "https://sso.example.com",
                "auto_login": true,
            }),
        );
        let creds_path = write_creds(
            dir.path(),
            &json!({"login": "alice", "password": "test-password"}),
        );

        let http = MockPunch::new();
        http.queue(Ok("vpn up".into()));
        http.queue(Ok("login page".into()));
        http.queue(Ok("submitted".into()));
        http.queue(Ok("punched".into()));

        let log_msgs = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let done_called = std::rc::Rc::new(std::cell::RefCell::new(false));
        let error_msgs = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));

        let log_c = log_msgs.clone();
        let done_c = done_called.clone();
        let error_c = error_msgs.clone();

        let cb = PunchCallbacks {
            log: &|msg| log_c.borrow_mut().push(msg.to_string()),
            done: &move || *done_c.borrow_mut() = true,
            error: &|msg| error_c.borrow_mut().push(msg.to_string()),
            cancelled: &|| {},
        };

        let flag = new_cancel_flag();
        let result = run_punch_in(&http, &cb, &flag, &settings_path, &creds_path);

        assert_eq!(result, PunchResult::Success);
        assert!(*done_called.borrow());
        assert!(error_msgs.borrow().is_empty());

        let requests = http.request_log();
        let has_login_post = requests.iter().any(|url| url.contains("/authentication"));
        assert!(has_login_post, "should have POST to login endpoint");
        assert!(
            log_msgs.borrow().iter().any(|m| m.contains("Entering credentials")),
            "should log credential entry"
        );
    }

    #[test]
    fn punch_failure_returns_error() {
        let dir = tempfile::tempdir().unwrap();
        let settings_path = write_settings(
            dir.path(),
            &json!({
                "VPN Update Path": "http://vpn.example.com/up",
                "work_sso_location": "https://sso.example.com",
                "auto_login": false,
            }),
        );
        let creds_path = write_creds(dir.path(), &json!({"login": "", "password": ""}));

        let http = MockPunch::new();
        http.queue(Ok("vpn up".into()));
        http.queue(Ok("portal".into()));
        http.queue(Err("server error".into()));

        let error_msgs = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let done_called = std::rc::Rc::new(std::cell::RefCell::new(false));
        let error_c = error_msgs.clone();
        let done_c = done_called.clone();

        let cb = PunchCallbacks {
            log: &|_| {},
            done: &move || *done_c.borrow_mut() = true,
            error: &|msg| error_c.borrow_mut().push(msg.to_string()),
            cancelled: &|| {},
        };

        let flag = new_cancel_flag();
        let result = run_punch_in(&http, &cb, &flag, &settings_path, &creds_path);

        assert!(matches!(result, PunchResult::Error(_)));
        assert!(!*done_called.borrow());
        assert!(!error_msgs.borrow().is_empty());
        assert!(error_msgs.borrow()[0].contains("Punch failed"));
    }

    #[test]
    fn cancel_flag_is_checked_before_vpn() {
        let dir = tempfile::tempdir().unwrap();
        let settings_path = write_settings(
            dir.path(),
            &json!({
                "VPN Update Path": "http://vpn.example.com/up",
                "work_sso_location": "https://sso.example.com",
                "auto_login": false,
            }),
        );
        let creds_path = write_creds(dir.path(), &json!({"login": "", "password": ""}));

        let http = MockPunch::new();
        http.queue(Ok("vpn up".into()));

        let cancelled_called = std::rc::Rc::new(std::cell::RefCell::new(false));
        let error_msgs = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let cancelled_c = cancelled_called.clone();
        let error_c = error_msgs.clone();

        let cb = PunchCallbacks {
            log: &|_| {},
            done: &|| {},
            error: &|msg| error_c.borrow_mut().push(msg.to_string()),
            cancelled: &move || *cancelled_c.borrow_mut() = true,
        };

        let flag = new_cancel_flag();
        flag.store(true, Ordering::SeqCst);

        let result = run_punch_in(&http, &cb, &flag, &settings_path, &creds_path);

        assert_eq!(result, PunchResult::Cancelled);
        assert!(*cancelled_called.borrow());
        assert!(error_msgs.borrow().is_empty());
    }
}
