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

# Property tests only (Hegel); `ci` profile is derandomized
props:
    cargo test --test props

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
verify: lint test oracle lean

# Everything including the slow proofs
verify-full: verify kani
