"""Independent resolution oracle built on zoneinfo (PEP 495), NOT on chrono-tz.

resolve(naive, zone) -> ("unique", t) | ("ambiguous", earlier, later) | ("nonexistent", earlier, later)
mirrors lean/SignoModel/Resolution.lean.
"""
from __future__ import annotations

from datetime import datetime, timedelta, timezone
from zoneinfo import ZoneInfo

UTC = timezone.utc


def _to_utc(naive: datetime, tz: ZoneInfo, fold: int) -> datetime:
    return naive.replace(tzinfo=tz, fold=fold).astimezone(UTC)


def resolve(naive: datetime, zone: str):
    tz = ZoneInfo(zone)
    a, b = _to_utc(naive, tz, 0), _to_utc(naive, tz, 1)
    # A candidate is real iff projecting it back yields the same wall time.
    def real(t: datetime) -> bool:
        return t.astimezone(tz).replace(tzinfo=None) == naive

    if a == b:
        return ("unique", a) if real(a) else _gap(naive, tz)
    if real(a) and real(b):
        return ("ambiguous", min(a, b), max(a, b))
    return _gap(naive, tz)


def _gap(naive: datetime, tz: ZoneInfo):
    # Interpretations on either side of the transition (Temporal semantics):
    # pre-transition offset -> later instant, post-transition offset -> earlier.
    before = (naive - timedelta(days=1)).replace(tzinfo=tz).utcoffset()
    after = (naive + timedelta(days=1)).replace(tzinfo=tz).utcoffset()
    pre = (naive - before).replace(tzinfo=UTC)
    post = (naive - after).replace(tzinfo=UTC)
    return ("nonexistent", min(pre, post), max(pre, post))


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
