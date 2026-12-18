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
