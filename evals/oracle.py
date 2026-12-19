"""Independent resolution oracle built on zoneinfo (PEP 495), NOT on chrono-tz.

Responsibilities:
resolve(naive, zone) -> ("unique", t) | ("ambiguous", earlier, later) | ("nonexistent", earlier, later)
mirrors lean/SignoModel/Resolution.lean. The fiber (the set of instants whose
projection back equals the wall time) is computed by counting the zone's actual
offset transitions (D1), so fiber size {0,1,2} holds by construction rather than
by a single-transition assumption.

Rationale: the former +-1-day offset probe was exact only for single-transition
windows. Transition enumeration (window +-26h, 1h probe grid, bisection to 1s,
half-open (lo,hi] per PEP 495) is sound for any number of transitions, and
`nonexistent` interpretations come from the bounding gap — the offsets in force
immediately before/after the gap-adjacent transition, never far window ends.
"""
from __future__ import annotations

from datetime import datetime, timedelta, timezone
from zoneinfo import ZoneInfo

UTC = timezone.utc
_WINDOW = timedelta(hours=26)  # covers the +-14h max UTC offset with margin
_GRID = timedelta(hours=1)
_SECOND = timedelta(seconds=1)


def _transitions(naive_utc: datetime, tz: ZoneInfo):
    """Zone transitions at 1s resolution in (naive_utc - 26h, naive_utc + 26h].

    Returns [(transition_instant, offset_before, offset_after)].     Transitions lie
    in half-open (lo, hi]: the offset changes AT the transition instant (PEP
    495), so a transition exists in (mid, hi] iff the offsets at mid and hi
    differ. (The offset changes at the transition, so off(mid) == off(hi) iff
    no transition lies in (mid, hi]; this drives bisection to the exact second.)
    """
    lo = naive_utc - _WINDOW
    hi = naive_utc + _WINDOW
    off = lambda t: t.astimezone(tz).utcoffset()
    out = []
    prev_t, prev_o = lo, off(lo)
    t = lo
    while t < hi:
        t += _GRID
        o = off(t)
        if o != prev_o:
            a, b = prev_t, t
            while b - a > _SECOND:
                mid = a + (b - a) / 2
                if off(mid) == o:
                    b = mid  # mid is already past the transition: T in (a, mid]
                else:
                    a = mid  # mid still at the old offset: T in (mid, hi]
            out.append((b, prev_o, o))
            prev_o = o
    return out


def _fiber(naive: datetime, tz: ZoneInfo):
    """Instants whose projection into tz equals the naive wall time, sorted.

    Members are {naive - off} for each offset in force inside the window that
    projects back; deduplicated. Raises if the fiber holds more than two
    members: the oracle refuses to guess, never emits a fabricated pair.
    """
    centre = naive.replace(tzinfo=UTC)
    offs = {(centre - _WINDOW).astimezone(tz).utcoffset()}
    offs.update(after for _, _, after in _transitions(centre, tz))
    members = []
    for off in offs:
        t = centre - off
        if t.astimezone(tz).replace(tzinfo=None) == naive and t not in members:
            members.append(t)
    members.sort()
    if len(members) > 2:
        raise AssertionError(f"fiber size {len(members)} > 2 for {naive} in {tz}")
    return members


def resolve(naive: datetime, zone: str):
    tz = ZoneInfo(zone)
    members = _fiber(naive, tz)
    if len(members) == 2:
        return ("ambiguous", members[0], members[1])
    if len(members) == 1:
        return ("unique", members[0])
    return _gap(naive, tz)


def _gap(naive: datetime, tz: ZoneInfo):
    # Bounding gap: the offsets in force immediately before/after the transition
    # that makes the wall time nonexistent (Temporal semantics: pre-transition
    # offset -> later instant, post-transition offset -> earlier). Straddle rule:
    # the transition T lies in (naive - off_after, naive - off_before].
    centre = naive.replace(tzinfo=UTC)
    for t, before, after in _transitions(centre, tz):
        if centre - after < t <= centre - before:
            pre = centre - before
            post = centre - after
            return ("nonexistent", min(pre, post), max(pre, post))
    raise AssertionError(f"no bounding transition for nonexistent {naive} in {tz}")


def apply(policy: str, r):
    kind = r[0]
    if kind == "unique":
        return r[1]
    if policy == "reject":
        raise ValueError(kind)
    earlier, later = r[1], r[2]
    if policy == "earlier":
        return earlier
    if policy == "later":
        return later
    # compatible == RFC 5545: fold -> first occurrence, gap -> pre-gap offset
    return earlier if kind == "ambiguous" else later


# ---------------------------------------------------------------------------
# Month-end policy (L12, charly-jju). Helpers ONLY: pure civil-calendar
# arithmetic (no zone, no fiber logic — _transitions/_fiber above are owned
# by charly-gdz and untouched). The caller composes the target wall time with
# resolve()/apply() to get zone-ruled instants.
# ---------------------------------------------------------------------------

MONTH_END_POLICIES = ("reject", "constrain", "overflow")


class NoMonthEndCounterpart(Exception):
    """Mirrors signo::SignoError::NoMonthEndCounterpart { target_month, day }."""

    def __init__(self, target_month: int, day: int):
        super().__init__(f"day {day} does not exist in month {target_month}")
        self.target_month = target_month
        self.day = day


def month_end_target(naive: datetime, months: int, month_end: str):
    """Shift a naive wall time by `months` calendar months.

    Civil arithmetic only: add `months` to (year, month), keep the day of
    month. When the target month has no such day:
    reject -> NoMonthEndCounterpart(target_month, day);
    constrain -> clamp to the target month's last day;
    overflow -> roll the surplus days into the following month (a single roll
    suffices: day <= 31 and every month has >= 28 days, so the surplus <= 3).
    """
    if month_end not in MONTH_END_POLICIES:
        raise ValueError(f"unknown month-end policy {month_end!r}")
    total = naive.year * 12 + (naive.month - 1) + months
    ty, tm0 = divmod(total, 12)
    tm = tm0 + 1
    day = naive.day
    last = _days_in_month(ty, tm)
    if day > last:
        if month_end == "reject":
            raise NoMonthEndCounterpart(tm, day)
        if month_end == "constrain":
            day = last
        else:  # overflow
            day -= last
            ty, tm = (ty + 1, 1) if tm == 12 else (ty, tm + 1)
    return naive.replace(year=ty, month=tm, day=day)


def _days_in_month(year: int, month: int) -> int:
    if month == 2:
        leap = year % 4 == 0 and (year % 100 != 0 or year % 400 == 0)
        return 29 if leap else 28
    return 31 if month in (1, 3, 5, 7, 8, 10, 12) else 30


def month_end_shift(naive: datetime, zone: str, months: int, month_end: str, policy: str):
    """Full month-end shift through zone rules: target wall time from
    `month_end_target`, then resolved through the zoneinfo oracle with the
    given disambiguation policy. Returns a UTC instant (datetime, tzinfo=UTC);
    raises NoMonthEndCounterpart or ValueError (reject on non-unique).
    """
    target = month_end_target(naive, months, month_end)
    return apply(policy, resolve(target, zone))
