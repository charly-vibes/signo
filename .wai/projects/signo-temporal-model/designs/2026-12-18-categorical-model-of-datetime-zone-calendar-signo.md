# Design: categorical model of datetime/zone/calendar — signo's type boundary

Status: DRAFT for discussion
Source: catitas conv `6b259aa6-95f8-83e8-a120-93823d8a621f` ("Investigate Calendar Reliability")
Thesis under test: **LLMs interpret temporal intent; deterministic libraries establish temporal truth.**

## 1. Problem

Agents silently corrupt time: they treat dates as instants, local time as UTC,
wall-clock recurrence as elapsed-time recurrence, and guess on ambiguity.
signo should be the deterministic layer that makes those distinctions
unrepresentable or loudly refused.

## 2. Model (three structures, four connecting maps)

| Structure | Math | Objects | Notes |
|---|---|---|---|
| Timeline T | poset (thin category) | instants, intervals, durations | interval = (start <= end); duration is a separate quantity |
| Civil context C(Z,V,K) | relations / spans | dates, local datetimes | Z = zone, V = tzdb version, K = calendar system |
| Calendar K | generators over C | events, recurrences, exceptions | recurrence = local sequence, resolved afterwards |

| Map | Direction | Kind | Totality |
|---|---|---|---|
| project | T -> C | functor-like | total |
| resolve | C -> T | relation / span | fiber size 0, 1 or 2 |
| generate | K -> C | generator | total |
| intersect | T x T -> T | pullback | total |

Key fact: `resolve` is not a function. Result is
`unique | ambiguous(earlier, later) | nonexistent`, with an explicit
disambiguation policy (`earlier | later | reject | compatible`) as input.

## 3. Law matrix (what signo must satisfy)

| # | Law | Holds when | Qualification | signo today | Test shape |
|---|---|---|---|---|---|
| L1 | Identity: project to own context preserves instant | always | none | yes (`format_in_zone`) | unit |
| L2 | Round-trip instant -> local -> instant | offset/fold kept | lossy if fold dropped | partial: no local->instant | property |
| L3 | Ordering preserved by projection | on instants | NOT on naive local labels | yes | property |
| L4 | Interval duration preserved across zones | always | elapsed, not wall-clock | yes (`diff`) | property |
| L5 | Composition: convert A->B->C == A->C | same tzdb V | version skew breaks it | untested | property |
| L6 | Recurrence preserves declared semantics | wall vs elapsed distinguished | DST boundaries | not implemented | adversarial |
| L7 | Availability intersect only on common timeline | after projection to T | never compare local clocks | not implemented | property |

## 4. Failure-class matrix (what must be impossible or loud)

| Situation | Required result | signo status |
|---|---|---|
| end before start | invalid interval | none (no interval type) |
| local time in DST gap | `nonexistent` | not modelled |
| local time in DST fold | `ambiguous`, needs policy | not modelled |
| date -> instant, no interpretation | underspecified error | **gap: date-only silently = UTC midnight** |
| naive stamp | explicit assumption | **gap: silently = UTC** (documented, still a guess) |
| unknown tzdb version | unknown provenance | not tracked |
| add 24h vs add 1 calendar day | distinct operations | **gap: only elapsed `add` exists** |
| bad duration or zone | error exit 2, input echoed | yes |

## 5. Design decisions to discuss

1. **Naive/date-only inputs.** Keep "naive = UTC" (reproducible, documented) or
   refuse without `--tz` / `--assume-utc`? Chat doctrine says refuse to guess.
2. **Add the typed `resolve` command?** e.g. `signo resolve "2026-03-08 02:30" --tz America/New_York --policy reject`
   emitting the three-way result as JSON. Smallest step that makes the 0/1/2 fiber real.
3. **Elapsed vs calendar arithmetic.** Split `add` into `add` (elapsed) and
   `add --calendar` / `shift` (civil, zone-aware).
4. **tzdb provenance.** Print chrono-tz/tzdb version in `--format json` output.
5. **Scope.** Stay a CLI of five verbs, or grow `interval` and `recur`
   (RFC 5545 as the interop reference)? YAGNI says no until 2 is proven.
6. **Output contract.** Add `--json` envelope so agents consume typed results, not strings.

## 6. Proposed sequencing (each item is its own red -> green ticket)

1. Property tests for L1-L4 against current code (no new features).
2. `resolve` with typed result + policy (decision 2).
3. Refuse-or-flag naive input (decision 1).
4. Elapsed vs calendar add (decision 3).
5. Revisit intervals/recurrence only if a fleet consumer asks.

## 7. Open questions

- Is the oracle `chrono-tz` itself, or independent (Python `zoneinfo`) to avoid same-library blind spots?
- Does ddl need signo's `--json` to match the fleet's genesis envelope?
- Does Spanish/English date input belong in signo or stay in the LLM layer?

---

## 8. Verification log (2026-12-18)

Method: primary sources fetched and grepped (rfc-editor.org, TC39 repo docs, peps.python.org,
bipm.org, data.iana.org, arxiv API/PDF). "UNVERIFIED" = no primary source reached.

### 8.1 Standards

| Claim | Status | Evidence |
|---|---|---|
| RFC 3339 requires an offset (`Z` or numeric) | VERIFIED | grammar: `time-offset = "Z" / time-numoffset` |
| RFC 3339 permits `:60` seconds | VERIFIED | `time-second` 00-58, 00-59, 00-60 per leap-second rules |
| RFC 3339 `-00:00` = "UTC known, local offset unknown" | VERIFIED, **but superseded** | RFC 9557 §2 updates it: use `Z`; `-00:00` same meaning, `Z` preferred |
| RFC 9557 (IXDTF) adds `[Zone]` suffix | VERIFIED | April 2024, Standards Track, updates RFC 3339 |
| RFC 9557 critical flag `[!Zone]` | NEW | if offset and zone disagree: critical => MUST act; elective => MAY act; acting = reject or resolve out of band |
| RFC 9557 offset-only suffix `[+01:00]` | NEW | strongly discouraged: cannot add 6 months correctly |
| ISO 8601 duration grammar | VERIFIED (grammar only) | RFC 3339 Appendix A collects the ABNF (`P1D`, `PT90M`, `P1W`); ISO text itself is paywalled |
| RFC 5545 gap/fold rule | NEW, VERIFIED | fold: first occurrence; gap: offset before the gap (02:30 on 2007-03-11 NY => 03:30 EDT) |
| RFC 5545 floating time | VERIFIED | FORM #1 "DATE WITH LOCAL TIME"; floating SHOULD only be used where intended |
| RFC 8984 LocalDateTime floating | VERIFIED | no `timeZone` => floating; defines add-duration via UTC round trip |
| RFC 7529, RFC 6557 (BCP 175), RFC 5905, RFC 8915 | VERIFIED (titles/status) | non-Gregorian recurrence; tzdb procedures; NTPv4; NTS |
| Temporal disambiguation `compatible/earlier/later/reject` | VERIFIED | tc39 `zoneddatetime.md`; **default is `compatible`**, `offset` option default is `reject` |
| `compatible` == RFC 5545 behaviour | NEW | fold=earlier, gap=pre-gap offset (= `later` wall clock). Two independent specs agree |
| PEP 495 `fold` attribute (0/1) | VERIFIED | gap and fold terminology |
| POSIX seconds since Epoch | VERIFIED, **wording** | "approximates"; relation to actual time unspecified. Do not call it exact elapsed seconds |
| tzdb is versioned and political | VERIFIED | current release 2026f (2026-10-27): Cuba skips 2026-11-01 fall-back. A real fixture |
| W3C date-time NOTE is an ISO 8601 profile | VERIFIED | w3.org/TR/NOTE-datetime |
| CGPM 2022 "drop leap seconds by 2035" | **CORRECTED** | resolution: max UT1-UTC difference "will be increased in, or before, 2035". Not an abolition date |
| ITU-R TF.460-6 | VERIFIED (referenced) | cited by RFC 9557 and the CGPM resolution |
| FIPS 4 withdrawn, replaced by ISO 8601 | UNVERIFIED | NIST URL 404; do not cite |
| WHATWG HTML global date/time strings | UNVERIFIED | not fetched |
| NIST time service / UTC(NIST) as source | UNVERIFIED | not fetched; keep out of v1 scope |

### 8.2 Agent evals: what they consider

| Eval | Verified | Measures | Headline (verified) | Temporal depth |
|---|---|---|---|---|
| SPAN, arXiv 2511.09993 | yes | 6 calendars, 10 conversion directions, 1960-2060 | LLM mean 34.5%, none above 80%; tool-augmented Time Agent 95.31% | calendar systems, not DST |
| MultiTempBench, arXiv 2603.19017 | yes | date arithmetic, time zone conversion, relation extraction; 5 languages; 20 LLMs | 15,000 items from 750 questions; tokenisation/format drive failures in low-resource settings | tz *conversion* only; no DST/IANA hits in text grep |
| ClawsBench, arXiv 2604.05172 | yes | 44 tasks, 5 mock services (Calendar is 3 single-service tasks) | task success 39-64%, unsafe actions 7-33%; pattern "silent contract modification" | agent safety, not time semantics |
| AA-CalendarBench | UNVERIFIED | 13 scenarios / 35 error types (per chat) | "simpler tools +12-13pp" unconfirmed | n/a |
| OpenEnv Calendar Gym | UNVERIFIED | ~90% explicit IDs vs ~40% NL (per chat) | unconfirmed; GitHub hits are unrelated hobby repos | n/a |
| MaaniBeigy/calendar-bench | name collision | personal scheduling for health habits | unrelated to temporal correctness | none |

### 8.3 What the evals do NOT consider (in the sources read)

| Property | Covered? |
|---|---|
| DST gap and fold resolution policy | no hit found |
| tzdb version drift (rules change after storing a future time) | no |
| floating vs zoned vs instant as distinct types | no |
| wall-clock vs elapsed recurrence | no |
| refusing to guess on underspecified input | no (ClawsBench flags unsafe actions generally) |
| date/arithmetic correctness | yes (SPAN, MultiTempBench) |
| tool-augmentation as the fix | yes (SPAN: 34.5% -> 95.31%) |

### 8.4 Consequences for the design

1. SPAN's result supports the thesis directly: delegating to code lifts accuracy from 34.5% to 95.31%.
2. Gap/fold policy is underspecified in evals but fully specified in RFC 5545 and Temporal. signo can adopt it without inventing semantics.
3. Zoned wire form should be RFC 9557 with the critical flag (`[!Zone]`), so a tzdb change is surfaced instead of silently absorbed.
4. Default policy: Temporal's own default is `compatible`; ours is `reject` (decision 1 of the discussion). That is a deliberate deviation and must be documented as such.
5. A signo-flavoured benchmark covering section 8.3 would fill a gap no verified eval fills.
6. Drop the "2035 abolition" and FIPS 4 claims from any doc until sourced.
