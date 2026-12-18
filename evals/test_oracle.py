"""Oracle self-checks: RFC 5545 section 3.3.5 examples, plus Lean-mirrored laws."""
from datetime import datetime, timezone

from hypothesis import given, settings, strategies as st

from oracle import apply, resolve

NY = "America/New_York"
UTC = timezone.utc


def test_rfc5545_gap_example():
    # 2007-03-11 02:30 does not exist; RFC 5545 => 03:30 EDT (07:30Z)
    r = resolve(datetime(2007, 3, 11, 2, 30), NY)
    assert r[0] == "nonexistent"
    assert apply("compatible", r) == datetime(2007, 3, 11, 7, 30, tzinfo=UTC)


def test_rfc5545_fold_example():
    # 2007-11-04 01:30 occurs twice; RFC 5545 => first occurrence, EDT (05:30Z)
    r = resolve(datetime(2007, 11, 4, 1, 30), NY)
    assert r[0] == "ambiguous"
    assert apply("compatible", r) == datetime(2007, 11, 4, 5, 30, tzinfo=UTC)
    assert r[2] == datetime(2007, 11, 4, 6, 30, tzinfo=UTC)


def test_2026_new_york_fixtures():
    assert resolve(datetime(2026, 3, 8, 2, 30), NY)[0] == "nonexistent"
    assert resolve(datetime(2026, 11, 1, 1, 30), NY)[0] == "ambiguous"
    assert resolve(datetime(2026, 7, 4, 12, 0), NY)[0] == "unique"


def test_reject_refuses():
    for naive in (datetime(2026, 3, 8, 2, 30), datetime(2026, 11, 1, 1, 30)):
        try:
            apply("reject", resolve(naive, NY))
        except ValueError:
            continue
        raise AssertionError("reject must not guess")


ZONES = ["America/New_York", "Europe/London", "Australia/Sydney", "America/Argentina/Buenos_Aires", "Asia/Tokyo"]


@settings(max_examples=300, deadline=None)
@given(
    st.datetimes(min_value=datetime(1990, 1, 1), max_value=datetime(2060, 1, 1)),
    st.sampled_from(ZONES),
)
def test_fiber_at_most_two_and_policies_sound(naive, zone):
    r = resolve(naive, zone)
    cands = {r[1]} if r[0] == "unique" else {r[1], r[2]}
    assert 1 <= len(cands) <= 2
    for p in ("earlier", "later", "compatible"):
        assert apply(p, r) in cands
