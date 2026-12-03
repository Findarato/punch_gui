# Punch GUI build/test helpers. Run via: just <recipe>
# All cargo commands run inside distrobox fedora-dev per AGENTS.md.

set shell := ["bash", "-uc"]

default:
    @just --list

# Run cargo check
check:
    distrobox enter fedora-dev -- bash -c "cd {{justfile_directory()}} && cargo check"

# Run cargo tests
test:
    distrobox enter fedora-dev -- bash -c "cd {{justfile_directory()}} && cargo test"

# Run cargo check + tests
ci: check test

# Build debug binary
build:
    distrobox enter fedora-dev -- bash -c "cd {{justfile_directory()}} && cargo build"

# Build release binary
build-release:
    distrobox enter fedora-dev -- bash -c "cd {{justfile_directory()}} && cargo build --release"

# Run the app (pass args after --)
run *args:
    distrobox enter fedora-dev -- bash -c "cd {{justfile_directory()}} && cargo run -- {{args}}"

# Show CLI help
help:
    distrobox enter fedora-dev -- bash -c "cd {{justfile_directory()}} && cargo run -- --help"

# Clean build artifacts
clean:
    distrobox enter fedora-dev -- bash -c "cd {{justfile_directory()}} && cargo clean"
