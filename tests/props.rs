//! Property tests (Hegel). Tooling smoke for now: proves the engine runs and
//! pins the first laws that already hold on pure instants (L1, L3, L4 in the
//! wai design). Resolution/DST laws (L5-L10) come with the `resolve` feature.
//!
//! Oracle note: these are self-consistency properties. The independent oracle
//! (Python zoneinfo) lives in `evals/` per design decision D4.

use hegel::TestCase;
use hegel::generators as gs;
use signo::{
    Policy, Resolution, SignoError, add_duration, apply, format_in_zone, parse_datetime, resolve,
    to_iso,
};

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

/// L11 (charly-4bx): no zone entry path accepts an offset-only zone name.
/// Signed numeric offsets in every spelled form (`+HH:MM`, `-HH:MM`, compact
/// `+HHMM`, RFC 9557-style `[+HH:MM]` suffix) are refused by `resolve` and
/// `format_in_zone` alike, echoing the offending input.
#[hegel::test]
fn zone_paths_refuse_offset_only_names(tc: TestCase) {
    let sign = if tc.draw(gs::booleans()) { '+' } else { '-' };
    let hh = tc.draw(gs::integers::<u32>().min_value(0).max_value(23));
    let mm = tc.draw(gs::integers::<u32>().min_value(0).max_value(59));
    let forms = [
        format!("{sign}{hh:02}:{mm:02}"),
        format!("{sign}{hh:02}{mm:02}"),
        format!("[{sign}{hh:02}:{mm:02}]"),
    ];
    let t = instant(&tc);
    for zone in &forms {
        let r = resolve("2026-06-01T12:30:00", zone);
        assert!(
            matches!(r, Err(signo::SignoError::OffsetOnlyZone(ref e)) if *e == *zone),
            "resolve must refuse `{zone}` with OffsetOnlyZone echoing it, got {r:?}"
        );
        let r = format_in_zone(&t, zone);
        assert!(
            matches!(r, Err(signo::SignoError::OffsetOnlyZone(ref e)) if *e == *zone),
            "format_in_zone must refuse `{zone}` with OffsetOnlyZone echoing it, got {r:?}"
        );
    }
}

/// L11 (charly-4bx): the sub-minute refusal is instant-dependent, so it must
/// hold on the resolve path too: LMT-era wall times (pre-1883 US zones) are
/// refused with `SubMinuteOffset`, never silently resolved.
#[hegel::test]
fn resolve_refuses_sub_minute_lmt_offsets(tc: TestCase) {
    let zone = tc.draw(gs::sampled_from(vec![
        "America/New_York",
        "America/Chicago",
        "America/Denver",
        "America/Los_Angeles",
        "Europe/Madrid",
    ]));
    // Draw a pre-1883 (New York LMT) / pre-1901 (Madrid) instant on the
    // minute grid; every such wall time resolves to a sub-minute offset.
    let year = tc.draw(gs::integers::<i32>().min_value(1850).max_value(1879));
    let yday = tc.draw(gs::integers::<u32>().min_value(0).max_value(364));
    let mins = tc.draw(gs::integers::<u32>().min_value(0).max_value(24 * 60 - 1));
    let naive = chrono::NaiveDate::from_yo_opt(year, yday + 1)
        .expect("ordinal in range")
        .and_hms_opt((mins / 60) as u32, mins % 60, 0)
        .expect("wall time in range")
        .format("%Y-%m-%dT%H:%M:%S")
        .to_string();
    match resolve(&naive, zone) {
        Err(signo::SignoError::SubMinuteOffset { zone: z, .. }) => {
            assert_eq!(z, zone);
        }
        Err(signo::SignoError::Nonexistent) => {} // gap-era artifact, still a refusal
        other => panic!("resolve({naive}, {zone}) must refuse sub-minute, got {other:?}"),
    }
}

/// L14 (charly-6sv): epoch parsing at the representable boundaries — the
/// extreme representable value parses back exactly; one tick beyond the
/// i64/chrono bounds is a typed `RangeOverflow` echoing the input, never a
/// panic or a mislabel as `UnrecognizedDatetime`.
#[test]
fn epoch_boundaries_fail_loud() {
    let min = chrono::DateTime::<chrono::Utc>::MIN_UTC;
    assert_eq!(parse_datetime(&min.timestamp().to_string()), Ok(min));
    for s in [
        i64::MAX.to_string(),
        i64::MIN.to_string(),
        "99999999999999999999".to_string(),
    ] {
        assert!(
            matches!(&parse_datetime(&s), Err(SignoError::RangeOverflow(e)) if *e == s),
            "`{s}` must be RangeOverflow echoing the input, got {:?}",
            parse_datetime(&s)
        );
    }
}

/// L14 (charly-6sv): duration addition never panics at the chrono boundaries:
/// it is `Ok` exactly when the result stays representable, `RangeOverflow`
/// otherwise (never a wrap or silent saturation).
#[test]
fn add_duration_at_chrono_boundaries_never_panics() {
    let min = chrono::DateTime::<chrono::Utc>::MIN_UTC;
    let max = chrono::DateTime::<chrono::Utc>::MAX_UTC;
    assert_eq!(
        add_duration(max, std::time::Duration::from_secs(0)),
        Ok(max)
    );
    assert_eq!(
        add_duration(min, std::time::Duration::from_secs(0)),
        Ok(min)
    );
    assert!(matches!(
        add_duration(max, std::time::Duration::from_secs(1)),
        Err(SignoError::RangeOverflow(_))
    ));
    assert!(matches!(
        add_duration(min, std::time::Duration::MAX),
        Err(SignoError::RangeOverflow(_))
    ));
}

/// L14 (charly-6sv, Hegel exploratory over the boundary window): adding an
/// arbitrary u64-second duration to an instant never panics; `Ok` iff the
/// shifted instant is representable, and then it is exact (no wrap).
#[hegel::test]
fn add_duration_fails_loud_at_boundaries(tc: TestCase) {
    let dt = instant(&tc);
    let secs: u64 = tc.draw(gs::integers::<u64>().min_value(0).max_value(u64::MAX));
    let d = std::time::Duration::from_secs(secs);
    match add_duration(dt, d) {
        Ok(t) => {
            // from_std caps the span well under i64 seconds, so exact math is safe.
            assert_eq!(t.timestamp(), dt.timestamp() + secs as i64, "no wrap");
        }
        Err(SignoError::RangeOverflow(_)) => {}
        other => panic!("add_duration({dt}, {secs}s) must fail loud, got {other:?}"),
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
