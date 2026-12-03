# Punch Tracker

GTK desktop app for clocking in/out at work. The application is written in Rust
(GTK4) and automates the SSO punch flow.

## Features

- Libadwaita/GTK4 desktop UI with a compact activity log and visible status indicators
- Unified `settings.json` for settings and credentials (GPG-encrypted whole file when enabled)
- VPN checks using configured URL and/or selected system interface
- CLI flags for automation and VPN checks

## Build

All builds should run inside `distrobox fedora-dev`.

```bash
# Enter dev environment
distrobox enter fedora-dev

# Debug build
cargo build

# Release build
cargo build --release
```

## Test

```bash
distrobox enter fedora-dev -- bash -c "cd /var/home/joe/Documents/src/python/punch_gui && cargo test"
```

## Run

```bash
# GUI
cargo run

# CLI help
cargo run -- --help

# Auto-start punch from GUI launch
cargo run -- --login

# CLI punch flow
cargo run -- --punch

# Check VPN (URL + interface when configured)
cargo run -- --check-vpn
```

You can override config paths:

```bash
cargo run -- --punch --settings /path/to/settings.json --credentials /path/to/legacy-credentials.json
```

## Configuration

The app uses `settings.json` (next to the executable by default). Credentials are
stored in the same settings file. When encryption is enabled, the entire
`settings.json` file is GPG-encrypted on disk.

For migration, legacy `credentials.json` is read if unified credentials are not
present yet; saving preferences writes the unified `settings.json` file.

## Packaging

- Flatpak manifest: `space.mcharryville.PunchGUI.json`
- CI workflows: `.github/workflows/rust-tests.yml`, `.github/workflows/flatpak.yml`
- Launcher: `start.sh`

## License

GPL-2.0-or-later. See `LICENSE`.
