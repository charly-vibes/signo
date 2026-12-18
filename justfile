default:
    @just --list

# Run the full test suite (lib unit tests + CLI integration tests)
test:
    cargo test

# Lint with warnings denied
lint:
    cargo clippy --all-targets -- -D warnings

# Format
fmt:
    cargo fmt

# Build the release binary
build:
    cargo build --release

# Try a command against the local build
run *args:
    cargo run -- {{args}}
