# Loud failures

Every case below is enforced by a test. Nothing here guesses, warns-and-continues,
or silently saturates — refusals name the missing context and echo the input.

| Case | Behavior | Exit |
|------|----------|------|
| Date-only or offset-bearing/`Z`-suffixed input where a wall time is required | Refused; the error names the missing wall-time/`--zone`/`--policy` context (D1) | 2 |
| Floating or date-only input where an instant is required | Refused; error names the missing `--zone` / `--policy` | 2 |
| DST gap + `--policy reject` (default) | `data.verdict` `"nonexistent"`, exit non-zero | 2 |
| DST fold + `--policy reject` (default) | `data.verdict` `"ambiguous"` with both RFC 3339 candidates in `data.candidates` and their epoch seconds in `data.candidate_epochs` | 2 |
| Selecting policy on a non-unique wall time (`earlier`/`later`/`compatible`) | Verdict stays `ambiguous`/`nonexistent` and **still exits non-zero** — `data.instant` carries the selected side (RFC 5545: fold → first occurrence, gap → pre-gap offset); the ambiguity is surfaced, never hidden | 2 |
| Offset-only zone argument or suffix (`+01:00`, `[+01:00]`) | Refused — an offset is not a zone; a named IANA zone is required (L11) | 2 |
| Zone offset with a seconds component at the resolved instant | Refused (`SubMinuteOffset`) — RFC 3339 cannot carry sub-minute offsets | 2 |
| RFC 9557 `[Zone]` suffix on a resolve wall time | Refused; a disagreement with `--zone` would be a critical mismatch (RFC 9557 §3.4) | 2 |
| Unknown IANA zone | Error echoes the offending zone name | 2 |
| Leap second `:60` | Refused (`LeapSecond`), on every parse path (L15) | 2 |
| Out-of-range epoch seconds or duration addition overflow | Typed `RangeOverflow` error echoing the input — never panics, wraps, silently saturates, or mislabels as unrecognized input (L14) | 2 |
| `end` before `start` in an interval | Invalid interval | 2 |
| Every result, success or failure | Carries the tzdb version | — |

## The resolve envelope contract

On **every** resolve envelope — success or failure:

- `ok` is true if and only if `data.verdict` is `"unique"`;
- `envelope_kind` is `"ok"` iff `ok`, else `"error"` (genesis-r13 agreement);
- `data` echoes the input, the policy, and the tzdb version;
- `data.epoch` (unique verdict, or a policy pick) and `data.candidate_epochs`
  carry Unix epoch seconds, so the wall→epoch question is answered in one
  invocation — callers never convert `data.instant` by hand;
- exit `0` ⇔ verdict `unique`, else `2`.
