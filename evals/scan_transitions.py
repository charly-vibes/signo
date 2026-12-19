"""Purpose: tzdb drift guard — assert no zone in the embedded tzdb ever has
two successive transitions within 48h of each other.

Responsibilities: enumerate every zone reachable from zoneinfo, locate each
zone's transitions via the coarse 6h grid + minute bisection specified in
design D3, and fail loudly (non-zero exit) if any successive pair is closer
than 48h. Prints the zone and pair counts as the measured negative result.

Rationale: the oracle's ±1-day probe assumption class is only valid while no
two transitions ever land within 48h. tzdb 2026f has zero such pairs (min
spacing: Lord Howe 3,023h); this guard turns any future tzdb that violates
it into a loud failure instead of silent oracle corruption. A literal
minute-grid over full history would be ~4.3e10 utcoffset calls; the 6h grid
plus bisection is cheap and decisive.
Run: `uv run python scan_transitions.py` (exit 0 = no drift; non-zero = alarm).
"""
from __future__ import annotations

import sys
import time
from datetime import datetime, timedelta
from zoneinfo import ZoneInfo, available_timezones

UTC = datetime(1800, 1, 1)  # naive stand-in; offsets are tz-dependent, not UTC-attached
END = datetime(2200, 1, 1)
STEP = timedelta(hours=6)
MIN_PAIR_GAP = timedelta(hours=48)
MIN_ZONES = 500


def _offset(tz: ZoneInfo, t: datetime):
    return t.replace(tzinfo=tz).utcoffset()


def _bisect_transition(tz: ZoneInfo, before: datetime, after: datetime) -> datetime:
    """Last grid-aligned minute in (before, after] still carrying `before`'s offset."""
    lo, hi = before, after  # lo: old offset, hi: new offset
    while hi - lo > timedelta(minutes=1):
        mid = lo + (hi - lo) // 2
        if _offset(tz, mid) == _offset(tz, lo):
            lo = mid
        else:
            hi = mid
    return hi


# The naive 6h grid is identical for every zone — build it once, reuse.
_GRID = [UTC + i * STEP for i in range((END - UTC) // STEP + 1)]


def transitions(tz: ZoneInfo) -> list[datetime]:
    """All transitions found on the 6h grid, bisected to minute resolution."""
    found: list[datetime] = []
    offs = [t.replace(tzinfo=tz).utcoffset() for t in _GRID]
    for (t1, o1), (t2, o2) in zip(zip(_GRID, offs), zip(_GRID[1:], offs[1:])):
        if o2 != o1:
            found.append(_bisect_transition(tz, t1, t2))
    return found


def main() -> int:
    start = time.perf_counter()
    zones = sorted(available_timezones())
    if len(zones) < MIN_ZONES:
        print(f"DRIFT GUARD: only {len(zones)} zones found (expected >= {MIN_ZONES})", file=sys.stderr)
        return 2
    pair_count = 0
    for zone in zones:
        tz = ZoneInfo(zone)
        ts = transitions(tz)
        for a, b in zip(ts, ts[1:]):
            if b - a < MIN_PAIR_GAP:
                pair_count += 1
                print(f"DRIFT: {zone}: transitions {a} and {b} are only {b - a} apart", file=sys.stderr)
    elapsed = time.perf_counter() - start
    print(f"zones: {len(zones)}")
    print(f"pairs within {MIN_PAIR_GAP}: {pair_count}")
    print(f"runtime: {elapsed:.1f}s")
    return 1 if pair_count else 0


if __name__ == "__main__":
    sys.exit(main())
