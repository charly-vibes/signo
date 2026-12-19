# Verification

signo does not trust its own arithmetic. Four independent mechanisms check
it, plus an oracle that is deliberately built on a different tzdb
implementation than the shipped one (decision D4 — avoid shared blind
spots).

## The stack

| Layer | Tool | What it checks |
|-------|------|----------------|
| Properties | [Hegel](https://crates.io/crates/hegeltest) (`tests/props.rs`, `ci` profile in CI) | L1–L11 behaviors over generated windows and zones |
| Proofs | Kani (`src/civil.rs`, `#[cfg(kani)]` module) | the pure civil-date core: no panics, no overflow, `era * 146_097` arithmetic |
| Model | Lean (`lean/SignoModel/`, toolchain v4.37.1) | theorems about local-time resolution: fiber cardinality, `reject_ok_iff_fiber_singleton` |
| Oracle | Python `zoneinfo` + Hypothesis (`evals/`) | independent fiber classification vs the shipped `chrono-tz` binary |

## Conformance corpus

`evals/gen_fixtures.py` deterministically generates
`evals/fixtures/resolution.json` — **4,559 cases** (298 folds, 56 gaps) —
from the zoneinfo oracle. `tests/conformance.rs` runs the Rust
`resolve`/`apply` against every case; the month-end block adds **90 cases**
(5 zones × 3 `MonthEndPolicy` values × leap and non-leap Februaries, plus
gap/fold composition) in `evals/fixtures/month_end.json`, including the
New York 2026-03-08 / 2026-11-01 disambiguation matrix under all four
policies.

Any hardened-oracle vs `classify()` disagreement **stops the change**:
reproduce with brute force, fix the oracle, and regenerate fixtures only if
brute-force truth itself changed. Fixtures are `classify()`'s own
deterministic output, so a delta indicts the oracle, not the corpus.

## Fiber computation

The oracle derives the fiber from **observed zone transitions** — resolution
window ±26h (covers ±14h offsets with margin), 1 h probe grid, bisection to
1 s with half-open `(lo, hi]` intervals per PEP 495 — never a fixed ±1-day
probe, which is exact only for single transitions. The two-transition
contract is proven at the helper boundary with synthetic TZif zones (real
tzdbs contain no two-transition-in-48h window — see the drift guard).

## Drift guard

`evals/scan_transitions.py` parses every embedded zone and asserts **zero**
successive transition pairs within 48 h (measured across all 598 zones of
tzdb 2026f, full history; minimum spacing Lord Howe 3,023 h). If a future
tzdb ever contains a close pair, the guard fails loudly — that is the alarm
that the fixed-probe assumption class has returned.

## Gates

```bash
just verify       # lint + test + props-ci + oracle + lean  (what CI runs)
just verify-full  # verify + cargo kani (~2 min proofs)
just conformance  # Rust resolve/apply vs the fixture corpus
just fixtures     # regenerate the deterministic corpus
```

CI runs `just verify` on every push and PR; the Kani job runs when the
civil core changes.
