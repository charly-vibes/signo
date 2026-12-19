"""Generate resolution fixtures from the independent oracle (zoneinfo only).

The fiber is computed by BRUTE FORCE over UTC minutes: an instant belongs to
the fiber of a wall time iff projecting it into the zone yields that wall time.
Kinds follow lean/SignoModel/Resolution.lean: unique | ambiguous | nonexistent.
Run: `uv run python gen_fixtures.py` (deterministic; commit the output).
"""
from __future__ import annotations

import json
import random
from datetime import datetime, timedelta, timezone
from zoneinfo import ZoneInfo

UTC = timezone.utc
ZONES = [
    "America/New_York", "Europe/London", "Australia/Sydney",
    "America/Argentina/Buenos_Aires", "Asia/Tokyo", "Australia/Lord_Howe",
    "America/Sao_Paulo", "America/Havana",
]
WINDOW_MIN = 30 * 60  # +-30h of UTC minutes covers any single transition


def wall(t: datetime, tz: ZoneInfo) -> datetime:
    return t.astimezone(tz).replace(tzinfo=None)


def classify(naive: datetime, zone: str):
    tz = ZoneInfo(zone)
    centre = naive.replace(tzinfo=UTC)
    fiber, below, above = [], None, None
    for k in range(-WINDOW_MIN, WINDOW_MIN + 1):
        t = centre + timedelta(minutes=k)
        w = wall(t, tz)
        if w == naive:
            fiber.append(t)
        elif w < naive:
            below = t
        elif above is None and w > naive:
            above = t
    if len(fiber) == 1:
        return "unique", fiber[0], None
    if len(fiber) == 2:
        return "ambiguous", min(fiber), max(fiber)
    assert not fiber, (zone, naive, fiber)
    # gap: interpret with the offset in force just before / just after the jump
    pre = naive.replace(tzinfo=UTC) - below.astimezone(tz).utcoffset()
    post = naive.replace(tzinfo=UTC) - above.astimezone(tz).utcoffset()
    return "nonexistent", min(pre, post), max(pre, post)


def transitions(zone: str):
    tz = ZoneInfo(zone)
    t = datetime(2000, 1, 1, tzinfo=UTC)
    end = datetime(2031, 1, 1, tzinfo=UTC)
    prev = t.astimezone(tz).utcoffset()
    while t < end:
        nxt = t + timedelta(hours=6)
        off = nxt.astimezone(tz).utcoffset()
        if off != prev:
            yield wall(nxt, tz)
            prev = off
        t = nxt


def iso(t: datetime | None) -> str | None:
    return None if t is None else t.strftime("%Y-%m-%dT%H:%M:%SZ")


def main():
    rng = random.Random(5545)
    cases, seen = [], set()

    def add(zone, naive):
        key = (zone, naive)
        if key in seen:
            return
        seen.add(key)
        kind, a, b = classify(naive, zone)
        cases.append({"zone": zone, "naive": naive.strftime("%Y-%m-%dT%H:%M:%S"),
                      "kind": kind, "earlier": iso(a), "later": iso(b)})

    for zone in ZONES:
        for tr in transitions(zone):
            base = tr.replace(minute=(tr.minute // 15) * 15, second=0)
            for step in range(-6, 7):  # 15-minute grid, +-90 minutes
                add(zone, base + timedelta(minutes=15 * step))
        for _ in range(6):
            add(zone, datetime(2000, 1, 1) + timedelta(minutes=rng.randrange(0, 31 * 365 * 24 * 60)))
    cases.sort(key=lambda c: (c["zone"], c["naive"]))
    with open("fixtures/resolution.json", "w") as f:
        json.dump(cases, f, indent=1)
        f.write("\n")
    from collections import Counter
    print(len(cases), Counter(c["kind"] for c in cases))

    month_cases = month_end_cases()
    with open("fixtures/month_end.json", "w") as f:
        json.dump(month_cases, f, indent=1)
        f.write("\n")
    print("month_end", len(month_cases),
          Counter((c["month_end"], c["outcome"]) for c in month_cases))


def month_end_cases():
    """L12 fixture block (charly-jju): calendar shifts across month ends.

    Expected outcomes come from the zoneinfo oracle (oracle.py month-end
    helpers): civil calendar arithmetic for the month-end policy, then the
    oracle's own fiber resolve + disambiguation apply for the zone step —
    no shared code with the Rust side. Sources cover leap (2024) and
    non-leap (2026) Februaries, the P1Y year-boundary roll, a valid P3M
    crossing no month-end wall, and a mid-month shift (no month-end issue);
    every zone column appears with all three month-end policies (>= 4 zones
    x 3 policies x both February classes = 24-case floor). Wall times are
    midday mid-month-to-mid-month, whose targets resolve uniquely, so the
    disambiguation policy is pinned to `reject` (uniqueness is the point).
    """
    import oracle
    from collections import Counter

    zones = [
        "Europe/Madrid", "America/New_York", "Asia/Tokyo",
        "Australia/Sydney", "America/Santiago",
    ]
    sources = [
        ("2024-01-31T12:00:00", 1),   # leap February: constrain 02-29, overflow 03-02
        ("2026-01-31T12:00:00", 1),   # non-leap February: constrain 02-28, overflow 03-03
        ("2024-02-29T12:00:00", 12),  # leap day itself: target 2025-02-29 has no counterpart
        ("2026-01-31T12:00:00", 12),  # P1Y across a non-leap February
        ("2023-12-31T12:00:00", 3),   # target 2024-03-31 exists: month-end policies agree
        ("2026-01-15T12:00:00", 1),   # mid-month: no month-end involvement at all
    ]
    cases = []
    for zone in zones:
        tz = ZoneInfo(zone)
        for naive_s, months in sources:
            naive = datetime.strptime(naive_s, "%Y-%m-%dT%H:%M:%S")
            for month_end in oracle.MONTH_END_POLICIES:
                entry = {
                    "zone": zone, "naive": naive_s, "months": months,
                    "month_end": month_end, "policy": "reject",
                    "outcome": "ok", "instant": None,
                    "target_month": None, "day": None,
                }
                try:
                    target = oracle.month_end_target(naive, months, month_end)
                except oracle.NoMonthEndCounterpart as e:
                    entry["outcome"] = "no_counterpart"
                    entry["target_month"] = e.target_month
                    entry["day"] = e.day
                    cases.append(entry)
                    continue
                r = oracle.resolve(target, zone)
                assert r[0] == "unique", (zone, naive_s, months, month_end, r[0])
                entry["target_month"] = target.month
                entry["day"] = target.day
                entry["instant"] = r[1].strftime("%Y-%m-%dT%H:%M:%SZ")
                cases.append(entry)
    cases.sort(key=lambda c: (c["zone"], c["naive"], c["months"], c["month_end"]))
    assert len({c["zone"] for c in cases}) >= 4
    assert {c["month_end"] for c in cases} == {"reject", "constrain", "overflow"}
    return cases


if __name__ == "__main__":
    main()
