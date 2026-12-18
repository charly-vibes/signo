//! Property tests (Hegel). Tooling smoke for now: proves the engine runs and
//! pins the first laws that already hold on pure instants (L1, L3, L4 in the
//! wai design). Resolution/DST laws (L5-L10) come with the `resolve` feature.
//!
//! Oracle note: these are self-consistency properties. The independent oracle
//! (Python zoneinfo) lives in `evals/` per design decision D4.

use hegel::TestCase;
use hegel::generators as gs;
use signo::{Policy, Resolution, apply, format_in_zone, parse_datetime, resolve, to_iso};

/// Modern-era window: 1970-01-01 .. 2100-01-01. Pre-1970 zones can carry
/// sub-minute offsets (finding F1 below), which RFC 3339 cannot represent.
const MIN: i64 = 0;
const MAX: i64 = 4_102_444_800;

fn instant(tc: &TestCase) -> chrono::DateTime<chrono::Utc> {
    let secs = tc.draw(gs::integers::<i64>().min_value(MIN).max_value(MAX));
    chrono::DateTime::from_timestamp(secs, 0).expect("in range")
}

/// L1/L2 (UTC slice): printing an instant as RFC 3339 and parsing it back is lossless.
#[hegel::test]
fn rfc3339_round_trip(tc: TestCase) {
    let t = instant(&tc);
    assert_eq!(parse_datetime(&to_iso(&t)).unwrap(), t);
}

/// L1: projecting into a named zone denotes the same instant.
#[hegel::test]
fn projection_preserves_instant(tc: TestCase) {
    let t = instant(&tc);
    let zone = tc.draw(gs::sampled_from(vec![
        "UTC",
        "America/New_York",
        "America/Argentina/Buenos_Aires",
        "Asia/Tokyo",
        "Australia/Sydney",
        "Europe/London",
    ]));
    let rendered = format_in_zone(&t, zone).unwrap();
    assert_eq!(parse_datetime(&rendered).unwrap(), t);
}

/// L3: ordering of instants is invariant under projection.
#[hegel::test]
fn projection_preserves_order(tc: TestCase) {
    let a = instant(&tc);
    let b = instant(&tc);
    let ra = parse_datetime(&format_in_zone(&a, "America/New_York").unwrap()).unwrap();
    let rb = parse_datetime(&format_in_zone(&b, "America/New_York").unwrap()).unwrap();
    assert_eq!(a.cmp(&b), ra.cmp(&rb));
}

/// FINDING F1 (found by Hegel on first run, 2026-12-18; design H-016/L2).
/// In 1920 Buenos Aires used a mean-time offset of about -04:16:48. RFC 3339
/// (and RFC 9557, which reuses it) offsets have MINUTE resolution, so rendering
/// truncates 12 seconds silently and the round trip fails. Required behavior:
/// refuse (loud error) instead of truncating. Fixed: refused with `SubMinuteOffset`.
#[test]
fn historical_subminute_offset_is_refused_not_truncated() {
    let t = chrono::DateTime::from_timestamp(-1_567_453_393, 0).unwrap();
    let rendered = format_in_zone(&t, "America/Argentina/Buenos_Aires");
    assert!(
        rendered.is_err(),
        "must refuse sub-minute offset, got {rendered:?}"
    );
}

const ZONES: &[&str] = &[
    "America/New_York",
    "Europe/London",
    "Australia/Sydney",
    "America/Argentina/Buenos_Aires",
    "Asia/Tokyo",
];

fn plain_datetime(tc: &TestCase) -> String {
    // 1990-01-01 .. 2060-01-01 on a minute grid (transitions fall on minutes).
    let mins = tc.draw(
        gs::integers::<i64>()
            .min_value(631_152_000 / 60)
            .max_value(2_840_140_800 / 60),
    );
    let dt = chrono::DateTime::from_timestamp(mins * 60, 0)
        .unwrap()
        .naive_utc();
    dt.format("%Y-%m-%dT%H:%M:%S").to_string()
}

/// L5/L10: `reject` succeeds exactly when the wall time is unique, and a
/// unique resolution projects back to the same wall time.
#[hegel::test]
fn reject_succeeds_iff_unique(tc: TestCase) {
    let naive = plain_datetime(&tc);
    let zone = tc.draw(gs::sampled_from(ZONES.to_vec()));
    let r = resolve(&naive, zone).unwrap();
    let rejected = apply(Policy::Reject, &r);
    assert_eq!(rejected.is_ok(), matches!(r, Resolution::Unique(_)));
    if let Resolution::Unique(t) = r {
        let back = format_in_zone(&t, zone).unwrap();
        assert!(back.starts_with(&naive), "{back} vs {naive}");
    }
}

/// Soundness (mirrors Lean `apply_sound`): non-reject policies pick a real candidate.
#[hegel::test]
fn policies_select_never_invent(tc: TestCase) {
    let naive = plain_datetime(&tc);
    let zone = tc.draw(gs::sampled_from(ZONES.to_vec()));
    let r = resolve(&naive, zone).unwrap();
    let cands: Vec<_> = match &r {
        Resolution::Unique(t) => vec![*t],
        Resolution::Ambiguous { earlier, later } | Resolution::Nonexistent { earlier, later } => {
            vec![*earlier, *later]
        }
    };
    for p in [Policy::Earlier, Policy::Later, Policy::Compatible] {
        assert!(cands.contains(&apply(p, &r).unwrap()));
    }
}
