# Project Agent Instructions

Project-specific instructions for `punch_gui`.

## Requirements

- **GNOME Human Interface Guidelines (HIG)**: All UI design and changes must
  follow the GNOME HIG: https://developer.gnome.org/hig/index.html
- **Build isolation**: Install dependencies and run every build/test inside a
  container (see the distrobox setup in `README.md`); nothing is installed on the
  host system.
- **Config/security**: Settings and credentials are stored in `settings.json`.
  When encryption is enabled, the settings file must be GPG-encrypted on disk.
- **Tests**: Run relevant tests after changes (`cargo test` inside the build
  container). Keep tests passing before reporting done.

## Build / test commands

Run these inside the build container, from the repository root:

```bash
cargo check
cargo test
cargo run -- --help
```

`just check`, `just test`, `just ci`, `just build` and `just run` wrap the same
commands.
