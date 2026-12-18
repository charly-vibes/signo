# Design: categorical model of datetime/zone/calendar — signo's type boundary

Status: DRAFT v2 (clean slate; prior implementation is NOT a baseline)
Source chat: catitas conv `6b259aa6-95f8-83e8-a120-93823d8a621f`
Verification: section 8 (primary sources checked 2026-12-18)
Thesis: **LLMs interpret temporal intent; deterministic code establishes temporal truth.**
Supporting evidence: SPAN, tool-augmented agent 95.31% vs LLM mean 34.5% (section 8.2).

## 1. Decisions taken

| # | Decision | Rationale |
|---|---|---|
| D1 | **Refuse** floating and date-only input where an instant is required | no silent guessing; Temporal defaults to `compatible`, signo deliberately defaults to `reject` |
| D2 | Existing code is discarded as baseline; design first | user decision |
| D3 | Standards, not invention: RFC 3339, RFC 9557, ISO 8601 grammar, RFC 5545 + Temporal policies | section 8 |
| D4 | Oracle independent of the implementation library | avoid shared blind spots |

## 2. Types (syntax decides type; no implicit conversion)

| Type | Wire form | Standard | Notes |
|---|---|---|---|
| Instant | `2026-03-08T07:30:00Z` | RFC 3339 | `Z` preferred over `-00:00` (RFC 9557 §2) |
| Zoned | `2026-03-08T03:30:00-04:00[!America/New_York]` | RFC 9557 | `!` critical: offset/zone mismatch MUST be acted on |
| PlainDateTime (floating) | `2026-03-08T02:30:00` | RFC 5545 FORM #1, RFC 8984 | no offset, no zone |
| PlainDate | `2026-03-08` | ISO 8601 | never an instant |
| Duration, elapsed | `PT90M` | ISO 8601 (RFC 3339 App. A grammar) | applied to Instant |
| Duration, calendar | `P1D`, `P1M` | ISO 8601 | applied to Zoned, resolved through zone rules |
| Interval | `start/end` | ISO 8601 | start <= end enforced |

Offset-only zones (`[+01:00]`) are rejected: RFC 9557 discourages them (cannot add 6 months).
Leap second `:60`: RFC 3339 allows it; v1 rejects it (explicit, documented).

## 3. Maps

| Map | Direction | Totality | Result |
|---|---|---|---|
| project | Instant -> Zoned | total | RFC 9557 string |
| resolve | PlainDateTime x Zone x Policy -> Instant | **partial** | `unique` / `ambiguous` / `nonexistent` / error |
| shift (elapsed) | Instant x PT.. -> Instant | total | |
| shift (calendar) | Zoned x P.. -> Zoned | partial | goes through resolve, policy required |
| interval-of | Instant x Instant -> Interval | partial | invalid if end < start |
| intersect | Interval^n -> Interval list | total | only on Instants, never local clocks |

Policy vocabulary (Temporal): `reject` (signo default) | `earlier` | `later` | `compatible`.
`compatible` == RFC 5545 rule (fold -> first occurrence; gap -> pre-gap offset). Cross-checked.

## 4. Law matrix

| # | Law | Holds when | Oracle | Fixture |
|---|---|---|---|---|
| L1 | project(i) denotes the same instant as i | always | Python `zoneinfo` | random instants x zones |
| L2 | round trip: resolve(project(i)) == i | offset/fold preserved | `zoneinfo` fold | 2026-11-01 01:30 NY, both folds |
| L3 | ordering preserved by project | on instants only | sort compare | pairs across fold |
| L4 | elapsed duration invariant across zones | always | arithmetic | same interval in 5 zones |
| L5 | resolve fiber size in {0,1,2} | tzdb rules | `zoneinfo` + RFC 5545 | NY gap 2026-03-08 02:30; fold 2026-11-01 01:30 |
| L6 | `compatible` agrees with RFC 5545 rule | always | RFC 5545 §3.3.5 examples | 2007-03-11 02:30 => 03:30 EDT; 2007-11-04 01:30 => EDT |
| L7 | PT24H != P1D across DST | zone with transition | both computed independently | NY 2026-03-07 -> 03-08 |
| L8 | tzdb drift detected | `[!Zone]` + changed rules | pinned old/new tzdb | Cuba 2026-11-01 (tzdb 2026f) |
| L9 | intersection computed on instants | always | interval algebra | 3 zones |
| L10 | no operation turns Plain* into Instant without zone+policy | always | type check | negative tests |

## 5. Failure matrix (must be loud)

| Input | Required result |
|---|---|
| floating or date-only where Instant needed | error naming the missing `--zone` / `--policy` |
| gap + policy `reject` | `nonexistent`, exit non-zero |
| fold + policy `reject` | `ambiguous` with both candidates, exit non-zero |
| offset disagrees with critical zone | error with expected offset (RFC 9557 §3.4) |
| offset-only zone suffix | rejected |
| unknown zone | error echoing input |
| end before start | invalid interval |
| leap second `:60` | rejected (v1) |
| every result | carries tzdb version |

## 6. First feature — OPEN (user to choose)

| Option | Proves | Risk |
|---|---|---|
| A. `parse` (type lattice, canonical forms) | foundation | proves no thesis alone |
| B. `resolve` (fiber + policy), on a minimal PlainDateTime/Zoned parser | the whole thesis (L5, L6, L10) | pulls a slice of A |
| C. `project` | easy total direction | proves least |

Recommendation: **B**. First red tests: L5 and L6 fixtures from section 4, oracle = Python `zoneinfo`.

## 7. Open questions

- Does signo's JSON envelope need to match the fleet's genesis envelope (as bajan does)?
- Spanish/English natural-language dates: signo or LLM layer? (Leaning LLM layer: signo takes only typed forms.)
- Which tzdb does signo pin, and how does a user override it (L8 needs two versions)?
- A signo benchmark for the gaps in section 8.3: separate repo or `evals/` here?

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
