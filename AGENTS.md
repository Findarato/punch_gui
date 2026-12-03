# Project Agent Instructions

Project-specific instructions for `punch_gui`. Global instructions from the
user's dotfiles also apply.

## Requirements

- **GNOME Human Interface Guidelines (HIG)**: All UI design and changes must
  follow the GNOME HIG: https://developer.gnome.org/hig/index.html
- **Development environment**: All software installs and code execution must run
  inside `distrobox fedora-dev`; nothing is installed on the host system.
- **Config/security**: Settings and credentials are stored in `settings.json`.
  When encryption is enabled, the settings file must be GPG-encrypted on disk.
- **Tests**: Run relevant tests after changes (`cargo test` in `fedora-dev`).
  Keep tests passing before reporting done.

## Build / test commands

```bash
# Enter dev environment
distrobox enter fedora-dev

# Build, test, run
cargo check
cargo test
cargo run -- --help
```
