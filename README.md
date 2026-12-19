# signo

> Named after "Sign o' the Times" by Prince.

A time management CLI for the
[charly-vibes](https://github.com/charly-vibes) fleet — timestamps,
durations, and time-zone arithmetic, in one deterministic binary.

**signo** enables **developers, scripts, and agents in the
charly-vibes ecosystem** to **convert, compare, and project moments in
time without a spreadsheet or a mental leap-second model** by **parsing
RFC 3339, date-only, and epoch inputs and emitting epoch seconds, RFC
3339, or humanized spans through `signo now`, `signo epoch`, `signo
diff`, `signo add`, and `signo in`** within **a single one-line
invocation per question, reproducible across machines** (offset-less input
is refused, never guessed), as measured by **the
CLI test suite asserting exact outputs for fixed fixtures**. **Kill
criteria:** if by **2027-06-01** signo cannot answer its five
questions correctly across macOS, Linux, and Windows without
per-machine configuration, or no workflow in the fleet actually calls
it, the tool is falsified and should be archived rather than
maintained.

## Install

```bash
# crates.io
cargo install signo

# once registered in the ecosystem
ddl install signo
```

## Usage

```bash
signo now                          # local time, labelled with its offset
signo now --utc --format iso       # 2026-12-18T16:52:31Z
signo now --format epoch           # 1766076751
signo epoch 2026-01-01T00:00:00Z   # 1767225600
signo diff 2026-01-01T00:00:00Z 2026-01-02T01:30:00Z   # 1d 1h 30m
signo add 2026-01-01T00:00:00Z 90m                     # 2026-01-01T01:30:00Z
signo in 45m                       # the deadline, made visible
signo in 45m --tz America/Argentina/Buenos_Aires
```

### Resolving wall times

```bash
signo resolve 2026-06-01T12:30:00 --zone Europe/Madrid
# {"ok":true,"envelope_version":"0.1.0","cli_version":"0.1.0","envelope_kind":"ok",
#  "data":{"input":"2026-06-01T12:30:00","policy":"reject","tzdb_version":"2025b",
#          "verdict":"unique","instant":"2026-06-01T10:30:00Z",
#          "zoned":"2026-06-01T12:30:00+02:00[!Europe/Madrid]","epoch":1780309800},
#  "warnings":[],"hints":[],"meta":{...}}
```

`signo resolve <wall-time> --zone <IANA-name> [--policy reject|earlier|later|compatible]`
answers a local wall time in a named zone. Output is one JSON
[genesis envelope](../genesis/src/envelope.rs) — callers check `ok` first.
On a unique resolution: `data.verdict` is `"unique"`, `data.instant` is the
RFC 3339 instant (`Z` suffix), `data.epoch` is its Unix epoch seconds
(one invocation answers wall→epoch — no hand-bridging), and `data.zoned` is
the RFC 9557 wire form
with the **critical** `[!Zone]` flag, so a later tzdb rule change is
detectable instead of silently absorbed. `data.tzdb_version` reports the
compiled tzdb on **every** envelope, success or failure.

**The `reject` default is a deliberate deviation from Temporal's
`compatible`:** when a wall time resolves to more than one instant (DST
fold) or none (DST gap), signo refuses to guess and exits non-zero rather
than silently choosing an instant.

**Exit contract:** exit `0` if and only if the verdict is `unique`;
every other outcome exits `2` with an `ok:false`, `envelope_kind:"error"`
envelope that still echoes the input (`data.input`) and the tzdb version.

Failure and refusal cases (enforced by `signo resolve`):

| Case | Behavior | Exit |
|------|----------|------|
| Non-unique verdict (`ambiguous` / `nonexistent`) with `--policy reject` (default) | Refuse to guess: `data.verdict` `"ambiguous"`/`"nonexistent"` with `data.candidates` listing both RFC 3339 instants and `data.candidate_epochs` their Unix epoch seconds (fold/gap envelopes — charly-3df) | 2 |
| `--policy earlier` / `later` / `compatible` on a non-unique wall time | The verdict tracks the fiber (`ambiguous`/`nonexistent`) and stays non-zero even when the policy picked a candidate (CLAR-001); `data.instant` still carries the selected side — first occurrence for `compatible` on a fold, pre-gap offset on a gap (RFC 5545). `--policy reject` selects nothing | 2 |
| Date-only (`2026-11-01`) or offset-bearing/`Z`-suffixed input where a wall time is required | Refused; the error names the missing wall-time/`--zone`/`--policy` context, never a guess (D1 — charly-3df) | 2 |
| Leap second (`:60`) | Refused by the resolve-path pre-check (L15 — charly-3df) | 2 |
| Offset-only zone suffix (`[+01:00]`) | Refused — an offset is not a zone; the zone comes from `--zone` (L11 — charly-3df) | 2 |
| Any RFC 9557 suffix (`[Zone]`) on the wall time | Refused; a suffix disagreeing with `--zone` would be a critical mismatch (RFC 9557 §3.4) | 2 |
| Unknown IANA zone | Error echoes the offending zone name (already enforced) | 2 |
| Out-of-range value (epoch seconds beyond the representable range; duration addition that would overflow) | Typed range error echoing the offending input — never panics, wraps, silently saturates, or mislabels as unrecognized (L14 — charly-6sv) | 2 |

On **every** resolve envelope — success or failure — `ok` is true if and
only if `data.verdict` is `"unique"`, `envelope_kind` is `"ok"` iff `ok`
else `"error"`, and `data` echoes the input, the policy, and the tzdb
version (genesis-r13 agreement).

Conventions (see `.wai/projects/signo-temporal-model/designs/` for the rationale):

- **Instants only, never guessed.** Inputs must be RFC 3339 with `Z` or an
  offset, epoch seconds, or `now`. Date-only and offset-less stamps
  (`2026-03-08`, `2026-03-08T02:30:00`) are refused with an error naming what
  is missing; local wall times go through the library's `resolve` with a zone
  and a policy (`reject` by default).
- **The timescale is UTC.** Leap seconds (`:60`) are refused, and epoch
  seconds are POSIX (approximate elapsed seconds); the relation between
  those seconds and actual elapsed time is unspecified.
- **Elapsed durations only on instants:** `90m`, `1w 2d 3h`; `d` is exactly
  24 hours. `month`/`year` are calendar units and are refused.
- **Only named IANA zones are accepted.** Zone arguments (`--zone`, `--tz`) must be IANA
  names (`Europe/Madrid`); offset-only forms (`+01:00`, `-05:00`, compact
  `+0100`, `[+01:00]` suffixes) are refused on every zone path (L11), as are
  sub-minute offsets at the resolved instant (some pre-1883 zones).
- **Calendar shifts declare a month-end policy.** Shifting a wall time by
  whole months (`P1M`, `P1Y`) through the library's `shift_calendar` declares
  a `MonthEndPolicy` for the case where the target month has no such day:
  `reject` (the default — an error naming the month and day), `constrain`
  (clamp to the month's last day), or `overflow` (roll the surplus days into
  the next month). This three-value vocabulary is signo's own: no standard
  (RFC 5545, Temporal) defines month-end arithmetic, a deliberate deviation
  like the reject-by-default resolve policy. The shifted wall time then
  resolves through zone rules with the usual disambiguation policy, so a
  shift that lands in a gap or fold answers through the same `reject` /
  `earlier` / `later` / `compatible` semantics as any wall-time resolve.
  Worked example — `2026-01-31T12:00` in `Europe/Madrid` shifted by `P1M`:
  `reject` → error (`February 2026 has no day 31`); `constrain` →
  `2026-02-28T12:00+01:00[!Europe/Madrid]` (`11:00Z`); `overflow` →
  `2026-03-03T12:00+01:00[!Europe/Madrid]` (31 − 28 = 3 surplus days).
- **Machine output is RFC 3339 with a `Z`** for UTC instants; zones whose
  offset has a seconds component at that instant (some pre-1970 zones) are
  refused, since RFC 3339 cannot carry them.
- Usage errors exit `2` with the offending input on stderr.

## Why

Every fleet tool eventually needs "how long until X", "what is this
epoch in Madrid", or "when is 90 minutes from now". Today each answers
with its own ad-hoc date math; signo is the one small, tested binary
that answers all three, so agents stop improvising timestamps.

## Development

```bash
just test      # unit + CLI + Hegel properties
just kani      # Kani proofs of the civil-date core (slow)
just lean      # Lean model of local-time resolution
just oracle    # independent zoneinfo/Hypothesis oracle
just verify    # lint + test + oracle + lean
just lint   # cargo clippy --all-targets -- -D warnings
just fmt    # cargo fmt
```

## License

Apache-2.0 — see [LICENSE](LICENSE).
