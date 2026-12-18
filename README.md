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

Conventions (see `.wai/projects/signo-temporal-model/designs/` for the rationale):

- **Instants only, never guessed.** Inputs must be RFC 3339 with `Z` or an
  offset, epoch seconds, or `now`. Date-only and offset-less stamps
  (`2026-03-08`, `2026-03-08T02:30:00`) are refused with an error naming what
  is missing; local wall times go through the library's `resolve` with a zone
  and a policy (`reject` by default).
- **Leap seconds (`:60`) are refused**, and epoch seconds are POSIX
  (approximate elapsed seconds).
- **Elapsed durations only on instants:** `90m`, `1w 2d 3h`; `d` is exactly
  24 hours. `month`/`year` are calendar units and are refused.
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
