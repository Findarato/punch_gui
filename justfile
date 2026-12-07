# Punch GUI build/test helpers. Run via: just <recipe>
# Recipes call cargo directly, so run them inside the build container described
# in README.md.

set shell := ["bash", "-uc"]

default:
    @just --list

# Run cargo check
check:
    cargo check

# Run cargo tests
test:
    cargo test

# Run cargo check + tests
ci: check test

# Build debug binary
build:
    cargo build

# Build release binary
build-release:
    cargo build --release

# Run the app (pass args after --)
run *args:
    cargo run -- {{args}}

# Show CLI help
help:
    cargo run -- --help

# Clean build artifacts
clean:
    cargo clean
