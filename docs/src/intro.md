# signo

> Named after "Sign o' the Times" by Prince.

A time management CLI for the [charly-vibes](https://github.com/charly-vibes)
fleet — timestamps, durations, and time-zone arithmetic, in one deterministic
binary.

**Thesis: LLMs interpret temporal intent; deterministic code establishes
temporal truth.** signo takes only typed forms (RFC 3339 instants, ISO
durations, named IANA zones) and answers with machine-checkable output.
Anything it cannot answer without guessing — a wall time during a DST gap, a
date-only stamp where an instant is required, an offset masquerading as a
zone — is refused loudly, with the error naming what is missing. The default
disambiguation policy is `reject`, a deliberate deviation from Temporal's
`compatible`.

## One invocation per question

```bash
signo now                          # local time, labelled with its offset
signo epoch 2026-01-01T00:00:00Z   # 1767225600
signo diff A B                     # humanized span
signo add 2026-01-01T00:00:00Z 90m # shifted instant
signo in 45m --tz Europe/Madrid    # the deadline, made visible
signo resolve 2026-06-01T12:30:00 --zone Europe/Madrid   # genesis envelope
```

Every answer is reproducible across machines: the tzdb in use is stamped on
every result (`tzdb_version`), and results that depend on zone rules carry
the RFC 9557 wire form with the **critical** `[!Zone]` flag, so a later tzdb
rule change is detectable instead of silently absorbed.

## What signo refuses

- Date-only or offset-less input where an instant is required (D1)
- Leap seconds (`:60`) — the timescale is UTC (L15)
- Offset-only zones (`+01:00`, `[+01:00]` suffixes) — an offset is not a
  zone (L11)
- Sub-minute offsets at the resolved instant (pre-1883 LMT zones)
- Ambiguous or nonexistent wall times under the `reject` policy (L5)
- Arithmetic that would overflow (L14) — typed range errors, never panics

See [Loud failures](failures.md) for the complete matrix.

## Why

Every fleet tool eventually needs "how long until X", "what is this epoch in
Madrid", or "when is 90 minutes from now". Today each answers with its own
ad-hoc date math; signo is the one small, tested binary that answers all
three, so agents stop improvising timestamps.
