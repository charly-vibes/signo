"""Oracle self-checks: RFC 5545 section 3.3.5 examples, plus Lean-mirrored laws."""
from datetime import datetime, timezone

from hypothesis import given, settings, strategies as st

from gen_fixtures import classify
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


@settings(max_examples=150, deadline=None)
@given(
    st.datetimes(min_value=datetime(1990, 1, 1), max_value=datetime(2060, 1, 1)).map(
        lambda d: d.replace(minute=(d.minute // 15) * 15, second=0, microsecond=0)
    ),
    st.sampled_from(ZONES),
)
def test_oracle_agrees_with_brute_force_fiber(naive, zone):
    """Independent truth: scan UTC minutes; fiber size must match the oracle's kind.

    Non-vacuous: the expected cardinality (1 / 2 / 0) comes from projecting real
    instants, not from the oracle's own candidate set.
    """
    kind, earlier, later = classify(naive, zone)
    r = resolve(naive, zone)
    assert r[0] == kind
    if kind == "unique":
        assert r[1] == earlier
    else:
        assert (r[1], r[2]) == (earlier, later) and earlier < later
        assert apply("earlier", r) == earlier and apply("later", r) == later
        assert apply("compatible", r) == (earlier if kind == "ambiguous" else later)
