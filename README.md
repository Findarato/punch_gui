# Punch Tracker

GTK desktop app for clocking in/out at work. The application is written in Rust
(GTK4) and automates the SSO punch flow.

## Features

- Libadwaita/GTK4 desktop UI with a compact activity log and visible status indicators
- Unified `settings.json` for settings and credentials (GPG-encrypted whole file when enabled)
- VPN checks using configured URL and/or selected system interface
- CLI flags for automation and VPN checks

## Build environment

Building needs a Rust toolchain plus GTK4, libadwaita, Cairo and GPGME development
headers. A [distrobox](https://distrobox.it/) container keeps those dependencies
off your host:

```bash
# Create a Fedora container for the toolchain
distrobox create -n punch-dev -i fedora:latest
distrobox enter punch-dev

# Inside the container, install the build dependencies
sudo dnf install -y cargo gtk4-devel libadwaita-devel cairo-devel gpgme-devel gpg just
```

Any Fedora-based container works; only the packages above are required. Run every
command below inside it, from the repository root.

## Build

```bash
cargo build            # debug build
cargo build --release  # release build
```

The same steps are available as `just build` and `just build-release`.

## Test

```bash
cargo test
```

Or `just test`, which wraps the same command.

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

## Install Flatpak from GitHub Releases

Download the latest `punch-gui.flatpak` bundle from the [GitHub Releases](https://github.com/Findarato/punch_gui/releases) page, then install it:

```bash
# Install for current user
flatpak install --user ./punch-gui.flatpak

# Or install system-wide
sudo flatpak install --system ./punch-gui.flatpak
```

Run the app:

```bash
flatpak run space.mcharryville.PunchGUI
```

To update, download the newer release bundle and reinstall it with the same command. To uninstall:

```bash
flatpak uninstall space.mcharryville.PunchGUI
```

> Note: The Flatpak is built by the release workflow on version tags (`v*`) and attached to the GitHub Release.

## Packaging

- Flatpak manifest: `space.mcharryville.PunchGUI.json`
- CI workflows: `.github/workflows/rust-tests.yml`, `.github/workflows/flatpak.yml`, `.github/workflows/release.yml`

## License

GPL-2.0-or-later. See `LICENSE`.
