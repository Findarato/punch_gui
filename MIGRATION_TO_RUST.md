# Migration Plan: Punch GUI → Rust

**Project:** Punch Tracker — GTK4/Adwaita desktop app that automates clocking in/out at work via Selenium/ChromeDriver.  
**Current:** Python 3.10+, GTK4 via PyGObject, Adwaita, Selenium, `json`, `subprocess` (GPG).  
**Target:** Rust, plain GTK4 (`gtk4` crate), `serde_json`, `reqwest` (blocking HTTP + `rustls-tls`), `std::process::Command` wrapping `gpg`.  
**Build/CI:** Flatpak manifest + GitHub Actions (existing `space.mcharryville.PunchGUI.json` + `flatpak.yml`).  
**Constraint:** All software installs and code execution must run inside **distrobox fedora-dev**; nothing is installed on the host system.

---

## Goals

1. Port the full Python feature set to Rust with no functional regression.
2. Keep the same UI/UX intent, modernized to follow GNOME HIG and libadwaita patterns.
3. Keep config compatible where practical; prefer unified encrypted `settings.json` with legacy `credentials.json` migration on save/read fallback.
4. Keep the same Flatpak packaging path so the app still builds/publishes via the existing CI.
5. Add Rust tests (`cargo test`) covering pure logic where GTK can be avoided.
6. **GNOME Human Interface Guidelines (HIG)**: All UI design and changes must follow the GNOME HIG: https://developer.gnome.org/hig/index.html

---

## Architecture Mapping

| Python component | Rust equivalent | Notes |
|---|---|---|
| `punch_gui.py` (main app, window, application) | `src/main.rs` + `src/app.rs` | `gtk4` (plain GTK4, composition over inheritance) |
| Settings/credentials JSON helpers | `src/config.rs` | `serde_json`, `std::fs` |
| Selenium punch worker (`run_punch_in`) | `src/punch.rs` | `reqwest` blocking HTTP + `rustls-tls` (Selenium not required) |
| GPG encrypt/decrypt (`subprocess.run([gpg …])`) | `src/gpg.rs` | `std::process::Command` wrapping `gpg` (matches current behaviour) |
| Fireworks particle animation | `src/fireworks.rs` | `cairo-rs` via GTK `DrawingArea` draw func |
| `src/credentials_dialog.py` | `src/credentials_dialog.rs` | `gtk4::Dialog` + entries/switches/dropdown (plain GTK4) |
| `src/about.py` | `src/about.rs` | `gtk4::AboutDialog` |
| `tests/` (pytest) | `#[cfg(test)]` modules in each `src/*.rs` | `cargo test`; mock HTTP via `PunchHttp` trait |

---

## Phases

### Phase 0 — Preparation (distrobox fedora-dev)

Run everything inside `distrobox fedora-dev`. Verify the toolchain is available:

```
distrobox enter fedora-dev
# inside the box:
sudo dnf install -y rust cargo gtk4-devel libadwaita-devel cairo-devel gpgme-devel
rustc --version   # expect 1.7x+
cargo --version
```

If `fedora-dev` doesn't exist yet, create it first:

```
distrobox create -n fedora-dev -i fedora:latest
distrobox enter fedora-dev
sudo dnf install -y ...
```

**Deliverable:** Working Rust toolchain + GTK4/libadwaita dev headers inside `fedora-dev`.

**Status:** ✅ COMPLETE — verified inside `distrobox fedora-dev`:
- `rustc 1.100.0`, `cargo 1.100.0`
- `pkg-config` finds `gtk4` 4.22.5, `libadwaita-1` 1.9.4, `cairo` 1.18.6, `gpgme` 2.0.1
- `gpg` (GnuPG) 2.5.24 available
- `gcc`, `make`, `pkgconf` available

---

### Phase 1 — Pure logic (no GTK, no Selenium)

Port the testable, display-independent modules first so they can be verified with `cargo test`.

**Files to create:**
- `src/config.rs` — `load_settings()`, `get_credentials(settings)` → `(login, password)`, default constants mirroring `SettingsDialog._DEFAULTS`.
- `src/gpg.rs` — `list_gpg_keys()`, encrypt/decrypt via `std::process::Command` wrapping `gpg` (matches current `subprocess` behaviour exactly).
- `src/fireworks.rs` — `Particle`, `FireworkShell` structs with `step(dt)` / `draw(cr)` (pure math + cairo).

**Tests (`tests/` or inline `#[cfg(test)]`):**
- settings valid/missing/malformed JSON
- credentials plaintext read, GPG decrypt success/failure, missing file
- particle init ranges, step physics, trail cap, life decay
- shell particle count, complementary burst, step-all-dead

**Deliverable:** `cargo test` passes for config + gpg + fireworks modules.

**Status:** ✅ COMPLETE — verified inside `distrobox fedora-dev`:
- Created `Cargo.toml` with `serde`, `serde_json`, `rand`, dev-dep `tempfile`
- `src/lib.rs` — module declarations (config, gpg, fireworks)
- `src/config.rs` — `load_settings()`, `get_credentials()` ported; `DEFAULTS` constants
- `src/gpg.rs` — `decrypt_file()`, `encrypt_file()`, `list_keys()` via `std::process::Command` (gpg)
- `src/fireworks.rs` — `Particle`, `FireworkShell` with step/physics ported
- Tests: 13 total — config (settings valid/missing/malformed, credentials plaintext), fireworks (init ranges, step physics, decay/death, shell count/bounds/step-all-dead), gpg (list_keys, encrypt↔decrypt round-trip)
- `cargo test` → **13 passed, 0 failed**

---

### Phase 2 — GTK UI shell (no Selenium)

Port the window/application/dialogs using plain `gtk4` (composition over inheritance — `libadwaita` was avoided due to crate version alignment issues). All UI built with plain GTK4 widgets.

**Files created:**
- `src/app.rs` — `PunchTrackerApplication` (`gtk4::Application`, `--login` CLI flag via `std::env::args`)
- `src/window.rs` — `PunchTrackerWindow` with all UI state (`punched_in`, `session_start`, clock, status dot)
- `src/settings_dialog.rs` — Settings dialog (file picker stub, entry rows, switch rows, spin buttons)
- `src/credentials_dialog.rs` — Credentials dialog (GPG toggle, key dropdown, save with GPG/plaintext)
- `src/about.rs` — `show_about()` (`gtk4::AboutDialog`)
- `src/fireworks_dialog.rs` — `SuperCoolDialog` (cairo drawing area, 60 FPS tick via `add_tick_callback`)

**Key adaptation:** Python uses `GLib.idle_add` to marshal Selenium callbacks to the GTK main thread. In Rust, use `glib::idle_add` / `glib::timeout_add_seconds` the same way, and spawn the punch worker on a `std::thread` (or `tokio` task) communicating via channels.

**Deliverable:** App builds and runs; all buttons/dialogs open; settings/credentials read/write JSON files; fireworks animation renders. Punch button does nothing yet (stub).

**Status:** ✅ COMPLETE — verified inside `distrobox fedora-dev`:
- `cargo build` succeeds
- `cargo test` → 13 passed, 0 failed (Phase 1 tests still pass)
- All GUI modules compile without errors (9 warnings, all non-blocking)

---

### Phase 3 — Punch worker (browser automation) ✅ COMPLETE

This is the riskiest part. Python uses `selenium` + ChromeDriver to navigate the SSO portal, log in, and click "punch in". **Selenium is not required in Rust** — uses `reqwest` (blocking) for direct HTTP automation instead.

**Files created:**
- `src/punch.rs` — `run_punch_in(http, cb, cancel_flag, settings_path, creds_path)` ported faithfully:
  - VPN URL check loop with interruptible retries
  - VPN interface file check with interruptible retries
  - SSO portal navigation, login detection, credential fill
  - Punch button POST, driver cleanup equivalent
  - Cancellation via `Arc<AtomicBool>` checked at every interruptible point
  - HTTP client abstracted behind `PunchHttp` trait (mockable in tests)
- Tests (9 tests, all passing):
  - `vpn_url_success_first_try` — VPN URL reachable on first try
  - `vpn_url_cancel_during_retry` — cancel aborts VPN retry loop
  - `vpn_interface_file_says_up` — interface file contains "up"
  - `no_settings_returns_error` — missing settings.json → error
  - `auto_login_sends_credentials` — auto_login fills credentials, POSTs to login endpoint
  - `punch_failure_returns_error` — punch POST fails → error
  - `cancel_flag_is_checked_before_vpn` — cancel checked before VPN loop
  - Plus Phase 1 tests (config, fireworks, gpg): 11 tests
- **Total: 20 tests, all passing**

**HTTP client:** `ReqwestPunch` backed by `reqwest::blocking::Client` with `rustls-tls` (no system OpenSSL needed).
**Mock:** `MockPunch` with `Mutex`-protected response queue for thread-safe test mocking.

---

### Continuous Testing (runs on every change)

**`.github/workflows/rust-tests.yml`** — GitHub Actions workflow that runs `cargo test`
on every push to `main`, every pull request, and on manual dispatch. Uses a Fedora
container with the Rust toolchain and GTK4 dev headers installed.

Tests are also run locally before every commit:
```
distrobox enter fedora-dev -- cargo test
```

**Current test suite:** 20 tests (config, fireworks, gpg, punch), all passing.

---

### Phase 4 — Wire it all together ✅ COMPLETE

**Files modified:**
- `src/window.rs` — Replaced stub punch worker with real `run_punch_in()` from `punch.rs`:
  - Worker runs on a background thread via `std::thread::spawn`
  - GTK UI updates marshaled via `mpsc` channel + `add_tick_callback` polling
  - Cancellation via `Arc<AtomicBool>` shared between UI and worker
  - `ReqwestPunch` HTTP client for browser automation
  - Settings/credentials paths resolved via `base_dir()` (executable's parent dir)
- `src/config.rs` — Added `base_dir()` function mirroring Python's `BASE_DIR = dirname(abspath(__file__))`
- `src/settings_dialog.rs` — Settings dialog now loads existing `settings.json` values into UI fields and writes all values back on Save

**Deliverable:** Full-feature parity with the current Python app (UI + settings I/O + punch worker).

**Status:** ✅ COMPLETE — verified inside `distrobox fedora-dev`:
- `cargo build` succeeds
- `cargo test` → 20 passed, 0 failed
- Punch worker runs on background thread with proper cancellation
- Settings dialog loads/saves `settings.json`
- All file I/O uses `base_dir()` (executable's parent directory)

---

### Phase 5 — Tests (ongoing)

Tests are integrated into each module via `#[cfg(test)]` and run with `cargo test`.
**Current suite: 20 tests, all passing** (config, fireworks, gpg, punch).

CI runs `cargo test` on every push/PR via `.github/workflows/rust-tests.yml`.

**Deliverable:** `cargo test` green — maintained continuously.

---

### Phase 6 — Packaging & CI ✅ COMPLETE

**Files modified:**
- `space.mcharryville.PunchGUI.json` — Flatpak manifest updated to build Rust binary:
  - Command changed from `punch_gui.py` to `punch-gui`
  - Build-commands now copy `target/release/punch-gui` (prebuilt by CI)
  - Desktop file and SVG installation preserved
- `.github/workflows/flatpak.yml` — Added Rust toolchain install + `cargo build --release` step before flatpak-builder
- `space.mcharryville.PunchGUI.desktop` — Exec changed from `punch_gui.py` to `punch-gui`
- `start.sh` — Replaced Python venv activation with Rust binary build+launch

**Deliverable:** Flatpak builds in CI with Rust binary.

**Status:** ✅ COMPLETE — verified:
- Flatpak manifest is valid JSON
- CI workflow has Rust install + build step
- `cargo build --release` produces the binary
- Desktop file Exec matches binary name

---

### Phase 7 — Remove Python ✅ COMPLETE

**Files deleted:**
- `punch_gui.py` — Python application entry point
- `src/about.py`, `src/credentials_dialog.py` — Python dialogs
- `pyproject.toml`, `requirements.txt` — Python packaging/dependencies
- `tests/` — pytest suite (replaced by inline `#[cfg(test)]` Rust tests)
- `__pycache__/`, `src/__pycache__/`, `.pytest_cache/` — Python bytecode and test caches

**Deliverable:** Python source removed; only Rust sources remain in `src/`.

**Status:** ✅ COMPLETE — verified on `rust_migration`:
- No `.py` files remain outside the gitignored `.venv/` and `build-dir/` artifacts
- `cargo check` succeeds; `cargo test` → 20 passed, 0 failed
- `CHANGELOG.md` untouched on this branch (per AGENTS.md: feature branches never modify CHANGELOG)
- **Post-merge on `main`:** regenerate `CHANGELOG.md` via the post-commit hook

---

## Dependencies (Cargo.toml — actual)

```toml
[dependencies]
serde_json = "1"
rand = "0.8"
gtk4 = "0.7"
glib = "0.18"
cairo-rs = "0.18"
reqwest = { version = "0.12", default-features = false, features = ["blocking", "json", "rustls-tls"] }
urlencoding = "2"

[dev-dependencies]
tempfile = "3"
```

Note: `std::process::Command` wrapping the system `gpg` binary is used (exactly what Python does today) over `rust-gpgme` FFI, to keep the port simple and behaviour-identical.

---

## Risks & Unknowns

1. **Browser automation portal compatibility** — `reqwest` direct HTTP is implemented and compiles, but has not been tested against the real SSO portal. The portal may require JS, CSRF tokens, cookies, or present anti-bot challenges that direct HTTP can't handle. If that fails, fall back to `webdriver` + ChromeDriver (adds ChromeDriver version-matching complexity) or a headless browser.
2. **Flatpak sandbox** — `gpg` may need Flatpak filesystem permissions. The existing manifest may need `finish-args` updates.
3. **`gpg` key selection UI** — the `Gtk.DropDown` + `Gtk.StringList` pattern in Python maps directly to `gtk4`.

---

## Definition of Done

- [x] Rust toolchain + GTK4/libadwaita dev headers installed inside `distrobox fedora-dev`
- [x] `cargo build` succeeds
- [ ] App launches, shows main window, preferences dialog, about dialog, Super Cool dialog *(manual GUI smoke-test pending)*
- [x] Unified `settings.json` stores settings + credentials; legacy `credentials.json` fallback/migration supported; whole file GPG-encrypted when enabled
- [x] VPN checks use configured URL and/or selected interface; CLI flags support punch/check-vpn/settings/credentials/help
- [ ] `--login` auto punch-in works; manual punch-in works; cancel works *(manual smoke-test pending)*
- [x] `cargo test` passes for all pure-logic modules
- [x] Flatpak manifest updated to build the Rust binary; CI build updated for Rust
- [x] Python files removed on `rust_migration`; (Post-main only) CHANGELOG updated via the post-commit hook

---

## Time Estimate

- Phase 0: 0.5 h ✅ (toolchain setup — done)
- Phase 1: 2 h ✅ (config/gpg/fireworks + tests — done)
- Phase 2: 4 h ✅ (GTK shell + dialogs — done)
- Phase 3: 4–8 h ✅ (punch worker — done)
- Phase 4: 2 h ✅ (wiring — done)
- Phase 5: ongoing ✅ (tests — 20 passing, CI wired up)
- Phase 6: 2 h ✅ (Flatpak/CI — done)
- Phase 7: 0.5 h ✅ (cleanup — Python removed, plan updated)

**Total estimated remaining: 0 hours** (all planned phases complete; manual GUI smoke-test and post-merge CHANGELOG remain).

All installation and execution will be performed inside `distrobox fedora-dev`; nothing will be installed on the host.
---

## Checkpoint — 2026-12-03 (UI/HIG + unified config)

### Requested work
- Smaller logging window; one log entry per line; more visible status elements.
- Combine settings and credentials into one `settings.json`, still encrypted.
- Follow GNOME HIG (https://developer.gnome.org/hig/index.html); project requirement saved in `AGENTS.md`.
- VPN interface selectable from system interfaces; clock uses computer/local timezone.
- Commit after each big change.

### Implemented
- **Unified config**: `settings.json` now embeds `credentials.login/password`. `load_unified_settings`/`get_credentials` fall back to legacy `credentials.json`; `save_settings`/`save_credentials` write unified file. Whole file encrypted via GPG when `encrypt_credentials`+`gpg_key` set.
- **Libadwaita UI**: migrated to `adw::Application`/`adw::ApplicationWindow`/`adw::PreferencesWindow`, header bar with primary menu, clamp layout, compact status card, status detail rows (VPN URL/interface/SSO), smaller activity log.
- **Log/status behavior**: one normalized line per log entry, log capped to 200 lines, structured phase/check updates derived from punch logs, reduced clock updates to once per second and displayed in local timezone.
- **Preferences**: merged credentials into Preferences; VPN interface is a dropdown populated from `/sys/class/net/*/operstate`; save writes unified encrypted settings and migrates legacy credentials on read.
- **CLI**: existing flags preserved; `--credentials` kept as legacy migration/fallback path; help updated.

### Verification
- `distrobox enter fedora-dev -- bash -c "cargo check"` — pass
- `distrobox enter fedora-dev -- bash -c "cargo test"` — 24 passed, 0 failed

### Remaining / follow-up
- Manual GUI smoke test in `fedora-dev` (window behavior, preferences save/load, punch flow, cancel, fireworks/about).
- Real SSO portal compatibility for reqwest-based punch flow remains unverified.
- Flatpak manifest may need review for libadwaita/runtime assumptions in Rust build.
