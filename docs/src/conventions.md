# Conventions

What signo accepts, refuses, and why. Enforced by tests, not prose.

## Instants only, never guessed

Inputs to instant-valued commands must be RFC 3339 with `Z` or an offset,
epoch seconds, or `now`. Date-only (`2026-03-08`) and offset-less stamps
(`2026-03-08T02:30:00`) are refused with an error naming what is missing
(design decision D1). Local wall times are a distinct type and go through
`resolve` with a zone and a policy (L10: no operation turns a plain value
into an instant without zone + policy).

## The timescale is UTC (L15)

Leap seconds (`:60`) are refused. Epoch seconds are POSIX — they
*approximate* elapsed seconds; the relation between POSIX seconds and actual
elapsed time is unspecified by design.

## Elapsed durations only on instants

`90m`, `1w 2d 3h`; `d` is exactly 24 hours (L7: `PT24H` ≠ `P1D` across a DST
boundary). `month`/`year` are calendar units and are refused on instants.
Calendar shifts go through `shift_calendar` with a declared month-end policy.

## Only named IANA zones (L11)

Zone arguments (`--zone`, `--tz`) must be IANA names (`Europe/Madrid`).
Offset-only forms — `+01:00`, `-05:00`, compact `+0100`, RFC 9557 `[+01:00]`
suffixes — are refused on **every** zone entry path, as are sub-minute
offsets at the resolved instant (some pre-1883 zones keep
mean-time offsets like −4:56). An RFC 9557 `[Zone]` suffix on a wall time is
refused on the resolve path: a suffix disagreeing with `--zone` would be a
critical mismatch (RFC 9557 §3.4), and signo acts on the flag by rejecting.

## Calendar shifts declare a month-end policy (L12)

Shifting a wall time by whole months (`P1M`, `P1Y`) through the library's
`shift_calendar` declares a `MonthEndPolicy` for the case where the target
month has no such day:

| `MonthEndPolicy` | `2026-01-31T12:00` in `Europe/Madrid` shifted by `P1M` |
|---|---|
| `reject` (default) | error naming February 2026 has no day 31 |
| `constrain` | `2026-02-28T12:00+01:00[!Europe/Madrid]` (11:00Z) |
| `overflow` | `2026-03-03T12:00+01:00[!Europe/Madrid]` (31 − 28 = 3 surplus days) |

The shifted wall time then resolves through zone rules with the usual
disambiguation policy, so a shift landing in a gap or fold answers through
the same `reject` / `earlier` / `later` / `compatible` semantics as any wall
time.

This three-value vocabulary is signo's own: no standard (RFC 5545, Temporal)
defines month-end arithmetic — a deliberate deviation, like `reject` by
default.

## Machine output

RFC 3339 with a `Z` suffix for UTC instants; local wall times render in the
RFC 9557 wire form with the critical `[!Zone]` flag. Zones whose offset has
a seconds component at that instant are refused, since RFC 3339 cannot carry
them.
