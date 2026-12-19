# The laws

The law matrix is the behavioral contract: each law states when a property
holds, what oracle checks it, and what fixture pins it. Laws marked
*implemented* are enforced at tag `v0.1.0` (commit `b59376b`).

| # | Law | Status |
|---|-----|--------|
| L1 | `project(i)` denotes the same instant as `i` (total map Instant → Zoned) | implemented |
| L2 | Round trip: `resolve(project(i)) == i`, offset/fold preserved | implemented |
| L3 | Ordering preserved by `project`, on instants only | implemented |
| L4 | Elapsed durations are invariant across zones | implemented |
| L5 | `resolve` fiber size ∈ {0, 1, 2}; ambiguous/nonexistent under `reject` | implemented |
| L6 | `compatible` agrees with the RFC 5545 rule (fold → first occurrence, gap → pre-gap offset) | implemented |
| L7 | `PT24H` ≠ `P1D` across a DST boundary | implemented |
| L8 | tzdb drift detected via the `[!Zone]` critical flag | implemented |
| L9 | Interval intersection computed on instants, never local clocks | implemented |
| L10 | No operation turns a plain value into an instant without zone + policy | implemented |
| L11 | A named IANA zone is required; offset-only and sub-minute offsets refused on every zone path | implemented |
| L12 | Calendar shifts declare a month-end policy: `reject` (default) / `constrain` / `overflow` | implemented |
| L13 | Ambiguous date strings (`01/05/22`) refused; typed ISO forms only | deferred — signo takes typed forms only; abstention surfaces through D1 refusals |
| L14 | Range safety: overflow/underflow fail loud with typed errors at i64/chrono bounds | implemented |
| L15 | Timescale explicit: UTC, `:60` refused, epoch seconds POSIX-approximate | implemented |

The `MonthEndPolicy` vocabulary (L12) is signo's own: no standard defines
month-end arithmetic. The `reject` default (L5/L6/L10) is a deliberate
deviation from Temporal's `compatible` default, documented as such.

Provenance: L1–L10 from the design law matrix; L11–L15 derived from the
issue registry property mapping (P-030, P-009, P-014, P-018, P-019). No
registry row enters the docs unsourced — historical claims stay out of v1
scope.
