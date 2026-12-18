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


if __name__ == "__main__":
    main()
