"""Oracle self-checks: RFC 5545 section 3.3.5 examples, plus Lean-mirrored laws.

Two-transition contract is proven at the _fiber helper boundary with a synthetic
TZif zone in a temp TZDIR (D3): no real embedded-tzdb window has two transitions
within 48h (tzdb 2026f, see evals/scan_transitions.py), so real zones below are
regression coverage only.
"""
import struct
import subprocess
import sys
from datetime import datetime, timedelta, timezone

import pytest
from hypothesis import given, settings, strategies as st

import oracle as oracle_mod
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


import zoneinfo


def _write_tzif(path, transitions, offsets, abbrs):
    """Minimal TZif v1: transitions = [(epoch, type_index)], offsets in seconds."""
    timecnt, typecnt = len(transitions), len(offsets)
    charcnt = sum(len(a) + 1 for a in abbrs)
    with open(path, "wb") as f:
        f.write(b"TZif\0" + b"\0" * 15)
        f.write(struct.pack(">6I", 0, 0, 0, timecnt, typecnt, charcnt))
        for t, _ in transitions:
            f.write(struct.pack(">i", t))
        for _, ti in transitions:
            f.write(struct.pack(">B", ti))
        for off, abbrind in offsets:
            f.write(struct.pack(">iBB", off, 0, abbrind))
        for a in abbrs:
            f.write(a.encode() + b"\0")


def _synth_zoneinfo(tmp_path, monkeypatch):
    """Three-offset zone: A=-1h, B=+1h (T1 2026-06-01 00:00Z), C=0 (T2 12:00Z).

    T1 is a 2h forward jump => gap [2026-06-01 00:00, 01:00) wall;
    T2 is a 1h backward jump => fold [12:00, 13:00) wall. Both transitions sit
    inside the +-26h resolution window of every tested wall time.
    """
    day = datetime(2026, 6, 1, tzinfo=timezone.utc)
    _write_tzif(
        tmp_path / "SynthTwo",
        [(int((day - datetime(1970, 1, 1, tzinfo=timezone.utc)).total_seconds()), 1),
         (int((day + timedelta(hours=12) - datetime(1970, 1, 1, tzinfo=timezone.utc)).total_seconds()), 2)],
        [(-3600, 0), (3600, 1), (0, 2)],
        ["AAA", "BBB", "CCC"],
    )
    monkeypatch.setenv("TZDIR", str(tmp_path))
    zoneinfo.reset_tzpath([str(tmp_path)])
    zoneinfo.ZoneInfo.clear_cache()
    yield zoneinfo.ZoneInfo("SynthTwo")
    zoneinfo.ZoneInfo.clear_cache()
    zoneinfo.reset_tzpath()


@pytest.fixture
def synth_tz(tmp_path, monkeypatch):
    yield from _synth_zoneinfo(tmp_path, monkeypatch)


def test_synth_two_transition_fiber_contract(synth_tz):
    """_fiber counts transitions: gap size 0, fold size 2, plain size 1; bounding
    gap offsets are the ones adjacent to the gap transition, never far ends."""
    tz = synth_tz
    br = lambda t: t.astimezone(tz).replace(tzinfo=None)

    # size 0: 00:30 wall is inside the T1 gap; B (+1h) already applies from T1,
    # A (-1h) projects before it, so neither offset reaches back to 00:30.
    naive = datetime(2026, 6, 1, 0, 30)
    members = oracle_mod._fiber(naive, tz)
    assert members == []
    T1, T2 = datetime(2026, 6, 1, tzinfo=timezone.utc), datetime(2026, 6, 1, 12, tzinfo=timezone.utc)
    centre = naive.replace(tzinfo=timezone.utc)
    pre, post = centre - timedelta(hours=-1), centre - timedelta(hours=1)  # offsets A=-1h, B=+1h
    assert (min(pre, post), max(pre, post)) == (datetime(2026, 5, 31, 23, 30, tzinfo=timezone.utc),
                                                datetime(2026, 6, 1, 1, 30, tzinfo=timezone.utc))
    assert resolve(naive, "SynthTwo")[0] == "nonexistent"
    assert resolve(naive, "SynthTwo")[1:] == (min(pre, post), max(pre, post))
    kind, earlier, later = classify(naive, "SynthTwo")
    assert kind == "nonexistent" and (earlier, later) == (min(pre, post), max(pre, post))
    # brute force: no minute instant in +-30h projects back to 00:30
    assert not [t for t in (naive.replace(tzinfo=timezone.utc) + timedelta(minutes=k) for k in range(-1800, 1801)) if br(t) == naive]

    # size 2: 12:30 wall is in the T2 fold (B then C both project back)
    naive = datetime(2026, 6, 1, 12, 30)
    members = oracle_mod._fiber(naive, tz)
    assert members == [datetime(2026, 6, 1, 11, 30, tzinfo=timezone.utc),
                       datetime(2026, 6, 1, 12, 30, tzinfo=timezone.utc)]
    kind, earlier, later = classify(naive, "SynthTwo")
    assert kind == "ambiguous" and (earlier, later) == (members[0], members[1])
    r = resolve(naive, "SynthTwo")
    assert r[0] == "ambiguous" and r[1:] == (members[0], members[1])

    # size 1: 15:00 wall exists only under C
    naive = datetime(2026, 6, 1, 15, 0)
    members = oracle_mod._fiber(naive, tz)
    assert members == [datetime(2026, 6, 1, 15, 0, tzinfo=timezone.utc)]
    kind, earlier, later = classify(naive, "SynthTwo")
    assert kind == "unique" and earlier == members[0]
    assert resolve(naive, "SynthTwo") == ("unique", members[0])


REAL_WINDOWS = [
    # (zone, naive wall, expected kind) — measured pre-change; see ticket charly-gdz
    ("Australia/Lord_Howe", datetime(2025, 10, 5, 2, 15), "nonexistent"),
    ("Australia/Lord_Howe", datetime(2026, 4, 5, 1, 45), "ambiguous"),
    ("Pacific/Apia", datetime(2011, 12, 30, 12, 0), "nonexistent"),
    ("America/Havana", datetime(2026, 3, 8, 0, 30), "nonexistent"),
]


@pytest.mark.parametrize("zone,naive,expected_kind", REAL_WINDOWS)
def test_real_window_regression(zone, naive, expected_kind):
    """Pinned real windows classify identically under oracle and brute force."""
    r = resolve(naive, zone)
    kind, earlier, later = classify(naive, zone)
    assert r[0] == expected_kind == kind
    assert r[1] == earlier and (later is None or earlier < later)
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
def test_scan_transitions_drift_guard(tmp_path):
    """Full-tzdb drift guard: no two successive transitions within 48h, within 120s."""
    t0 = datetime.now()
    r = subprocess.run(
        [sys.executable, "scan_transitions.py"],
        capture_output=True, text=True, timeout=120,
    )
    elapsed = (datetime.now() - t0).total_seconds()
    assert r.returncode == 0, f"drift alarm:\n{r.stderr}"
    zones = pairs = None
    for line in r.stdout.splitlines():
        if line.startswith("zones:"):
            zones = int(line.split(":")[1])
        if line.startswith("pairs within"):
            pairs = int(line.split(":")[-1])
    assert zones is not None and zones >= 500
    assert pairs == 0
    assert elapsed <= 120
