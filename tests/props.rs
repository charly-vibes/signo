//! Property tests (Hegel). Tooling smoke for now: proves the engine runs and
//! pins the first laws that already hold on pure instants (L1, L3, L4 in the
//! wai design). Resolution/DST laws (L5-L10) come with the `resolve` feature.
//!
//! Oracle note: these are self-consistency properties. The independent oracle
//! (Python zoneinfo) lives in `evals/` per design decision D4.

use hegel::TestCase;
use hegel::generators as gs;
use signo::{format_in_zone, parse_datetime, to_iso};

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
/// refuse (loud error) instead of truncating. Un-ignore when `project` exists.
#[test]
#[ignore = "F1: sub-minute historical offsets are truncated silently; needs typed refusal"]
fn historical_subminute_offset_is_refused_not_truncated() {
    let t = chrono::DateTime::from_timestamp(-1_567_453_393, 0).unwrap();
    let rendered = format_in_zone(&t, "America/Argentina/Buenos_Aires");
    assert!(
        rendered.is_err(),
        "must refuse sub-minute offset, got {rendered:?}"
    );
}
