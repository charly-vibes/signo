# CLI reference

All subcommands print a single line to stdout on success; usage errors exit
`2` with the offending input on stderr. `signo resolve` speaks the fleet
genesis envelope (JSON); the other subcommands print plain text.

## `signo now`

The current moment. Prints local time labelled with its offset by default.

```bash
signo now                          # 2026-12-18T17:52:31+01:00[!Europe/Madrid]
signo now --utc --format iso       # 2026-12-18T16:52:31Z
signo now --format epoch           # 1766076751
signo now --tz America/New_York    # that zone's local time at the same instant
```

`now` is **wall clock only** — it reads the system clock; there is no
monotonic mode.

## `signo epoch`

Convert between RFC 3339 and POSIX epoch seconds.

```bash
signo epoch 2026-01-01T00:00:00Z   # 1767225600
signo epoch 1767225600             # 2026-01-01T00:00:00Z
```

Epoch seconds are **POSIX-approximate** (they ignore leap seconds); out-of-range
values produce a typed range error, never a panic (L14).

## `signo diff`

Humanized span between two instants (elapsed time):

```bash
signo diff 2026-01-01T00:00:00Z 2026-01-02T01:30:00Z   # 1d 1h 30m
```

## `signo add`

Add an **elapsed** duration to an instant. `d` is exactly 24 hours;
`month`/`year` are calendar units and are refused on instants (use
`shift_calendar` in the library for those — L12).

```bash
signo add 2026-01-01T00:00:00Z 90m     # 2026-01-01T01:30:00Z
signo add 2026-01-01T00:00:00Z 1month  # refused: calendar duration
```

## `signo in`

The deadline, made visible — `now + duration`:

```bash
signo in 45m
signo in 45m --tz America/Argentina/Buenos_Aires
```

## `signo resolve`

Resolve a local wall time in a named IANA zone. Output is one JSON
**genesis envelope** (`ok`, `envelope_version`, `cli_version`,
`envelope_kind`, `data`, `warnings`, `hints`, `meta`); callers check `ok`
first.

```bash
signo resolve 2026-06-01T12:30:00 --zone Europe/Madrid
```

```json
{"ok":true,"envelope_version":"0.1.0","cli_version":"0.1.0","envelope_kind":"ok",
 "data":{"input":"2026-06-01T12:30:00","policy":"reject","tzdb_version":"2025b",
         "verdict":"unique","instant":"2026-06-01T10:30:00Z",
         "zoned":"2026-06-01T12:30:00+02:00[!Europe/Madrid]","epoch":1780309800},
 "warnings":[],"hints":[],"meta":{...}}
```

```bash
signo resolve <wall-time> --zone <IANA-name> [--policy reject|earlier|later|compatible]
```

### Verdict and exit contract

- **Exit `0` if and only if `data.verdict` is `"unique"`.** Every other
  outcome exits `2` with an `ok:false`, `envelope_kind:"error"` envelope.
- The verdict tracks the **fiber** — how many instants the wall time maps to:
  `"unique"` (1), `"ambiguous"` (2, DST fold), `"nonexistent"` (0, DST gap).
- Under a selecting policy (`earlier` / `later` / `compatible` — RFC 5545
  rule: fold → first occurrence, gap → pre-gap offset) the envelope still
  reports the ambiguous/nonexistent verdict and exits non-zero; the selected
  candidate rides along in `data.instant`. The ambiguity is surfaced, never
  hidden.
- **Epoch seconds ride in the envelope**: a unique resolution (or a policy
  pick) carries `data.epoch`; a non-unique verdict carries
  `data.candidate_epochs` next to `data.candidates`. The wall→epoch
  question is answered in **one** invocation — callers never convert
  `data.instant` by hand.
- `data.tzdb_version` is stamped on **every** envelope, success or failure.
- `ok` is true if and only if the verdict is `unique`; `envelope_kind` is
  `"ok"` iff `ok`, else `"error"` (genesis-r13 agreement).

See [Loud failures](failures.md) for the refusal cases.
