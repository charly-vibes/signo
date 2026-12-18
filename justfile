default:
    @just --list

# Fast loop: unit + CLI + Hegel property tests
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

# Property tests only (Hegel), default exploratory profile
props:
    cargo test --test props

# Property tests under Hegel's `ci` profile (deterministic settings for gates)
props-ci:
    HEGEL_DEFAULT_PROFILE=ci cargo test --test props

# Rust `resolve` vs the independent zoneinfo oracle fixtures
conformance:
    cargo test --test conformance

# Regenerate oracle fixtures (deterministic; commit the result)
fixtures:
    cd evals && uv run --quiet python gen_fixtures.py

# Exhaustive proofs (Kani) over the pure civil-date core. Slow (~2 min).
kani:
    cargo kani

# Lean model: theorems about local-time resolution
lean:
    cd lean && lake build

# Independent oracle (zoneinfo + Hypothesis), decision D4
oracle:
    cd evals && uv run --quiet pytest -q

# Everything that gates a change, fast first
verify: lint test props-ci oracle lean

# Everything including the slow proofs
verify-full: verify kani
