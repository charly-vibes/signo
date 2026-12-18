//! signo — time management core.
//!
//! Pure datetime arithmetic: parsing, humanizing, zone rendering. Every
//! function is deterministic given its inputs (only [`now_utc`] touches the
//! clock) so both the unit tests and the CLI tests use fixed fixtures.
//!
//! Conventions (documented behavior, not accidents):
//! - `parse_datetime` accepts only INSTANTS: RFC 3339 with `Z` or a numeric
//!   offset, bare epoch seconds, or `now`. Date-only and offset-less stamps are
//!   REFUSED (`MissingOffset`): they are not instants, and guessing UTC hides
//!   bugs (design decision D1). Leap seconds (`:60`) are refused too.
//! - Local civil times go through [`resolve`] with a zone and a [`Policy`]
//!   (default `reject`); a wall time resolves to 0, 1 or 2 instants.
//! - Machine output is RFC 3339 with a `Z` suffix for UTC.
//! - Durations on instants are ELAPSED time (`90m`, `1w 2d 3h`; `d` = 24h).
//!   Calendar units (`month`, `year`) need a zone and are refused here.
//! - Zone rendering refuses sub-minute offsets (RFC 3339 cannot carry them).

pub mod civil;

use chrono::Timelike;
use chrono::{DateTime, NaiveDateTime, Offset, SecondsFormat, TimeDelta, TimeZone, Utc};
use chrono_tz::Tz;
use std::fmt;
use std::time::Duration as StdDuration;

/// Everything that can go wrong, carrying the offending input so the CLI
/// can point at what the user actually typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignoError {
    UnrecognizedDatetime(String),
    UnrecognizedDuration(String),
    UnknownZone(String),
    /// Date-only or offset-less input where an instant is required.
    MissingOffset(String),
    /// `:60` seconds; v1 does not model the UTC leap-second scale.
    LeapSecond(String),
    /// `month`/`year` units are calendar arithmetic, not elapsed time.
    CalendarDuration(String),
    /// Zone offset with a seconds component (pre-1970 mean-time zones).
    SubMinuteOffset {
        zone: String,
        offset_seconds: i32,
    },
    /// Wall time occurs twice and the policy refuses to choose.
    Ambiguous,
    /// Wall time was skipped by a clock change and the policy refuses to choose.
    Nonexistent,
}

impl fmt::Display for SignoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnrecognizedDatetime(s) => write!(
                f,
                "unrecognized datetime `{s}` — use RFC 3339, YYYY-MM-DD, \
                 epoch seconds, or `now`"
            ),
            Self::UnrecognizedDuration(s) => write!(
                f,
                "unrecognized duration `{s}` — use forms like 90m or 2d 3h"
            ),
            Self::UnknownZone(s) => write!(f, "unknown time zone `{s}`"),
            Self::MissingOffset(s) => write!(
                f,
                "`{s}` has no offset or zone, so it is not an instant — add `Z` or a numeric \
                 offset, or resolve it with a zone and policy"
            ),
            Self::LeapSecond(s) => write!(f, "leap second in `{s}` is not supported"),
            Self::CalendarDuration(s) => write!(
                f,
                "`{s}` uses a calendar unit (month/year); calendar arithmetic needs a zone — \
                 use elapsed units (s, m, h, d, w)"
            ),
            Self::SubMinuteOffset {
                zone,
                offset_seconds,
            } => write!(
                f,
                "zone `{zone}` had a sub-minute offset ({offset_seconds}s) at that instant, \
                 which RFC 3339 cannot represent"
            ),
            Self::Ambiguous => write!(f, "wall time occurs twice (clock fold); choose a policy"),
            Self::Nonexistent => write!(f, "wall time does not exist (clock gap); choose a policy"),
        }
    }
}

impl std::error::Error for SignoError {}

/// The current instant. The one function in the crate that reads the clock.
pub fn now_utc() -> DateTime<Utc> {
    Utc::now()
}

/// Parse an INSTANT: RFC 3339 with offset, epoch seconds, or `now`.
/// Offset-less and date-only input is refused, never guessed.
pub fn parse_datetime(s: &str) -> Result<DateTime<Utc>, SignoError> {
    let s = s.trim();

    if s == "now" {
        return Ok(now_utc());
    }

    // Bare epoch seconds (POSIX; approximates elapsed seconds, ignores leap seconds).
    if let Ok(secs) = s.parse::<i64>() {
        return DateTime::from_timestamp(secs, 0)
            .ok_or_else(|| SignoError::UnrecognizedDatetime(s.to_string()));
    }

    // RFC 3339 with explicit offset (also covers trailing Z).
    if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
        if dt.nanosecond() >= 1_000_000_000 {
            return Err(SignoError::LeapSecond(s.to_string()));
        }
        return Ok(dt.with_timezone(&Utc));
    }

    // Recognizable civil forms without an offset: refuse with a useful reason.
    if chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok() || parse_plain_datetime(s).is_ok() {
        return Err(SignoError::MissingOffset(s.to_string()));
    }
    for fmt in ["%Y-%m-%d %H:%M:%S", "%Y-%m-%d %H:%M"] {
        if NaiveDateTime::parse_from_str(s, fmt).is_ok() {
            return Err(SignoError::MissingOffset(s.to_string()));
        }
    }

    Err(SignoError::UnrecognizedDatetime(s.to_string()))
}

/// Parse a floating (plain) datetime: `YYYY-MM-DDTHH:MM[:SS]`, no offset.
pub fn parse_plain_datetime(s: &str) -> Result<NaiveDateTime, SignoError> {
    let s = s.trim();
    for fmt in ["%Y-%m-%dT%H:%M:%S", "%Y-%m-%dT%H:%M"] {
        if let Ok(n) = NaiveDateTime::parse_from_str(s, fmt) {
            return Ok(n);
        }
    }
    Err(SignoError::UnrecognizedDatetime(s.to_string()))
}

/// Parse an ELAPSED duration (humantime syntax). Calendar units are refused.
pub fn parse_duration(s: &str) -> Result<StdDuration, SignoError> {
    let trimmed = s.trim();
    let mut run = String::new();
    let mut units = Vec::new();
    for c in trimmed.chars().chain(std::iter::once(' ')) {
        if c.is_alphabetic() {
            run.push(c);
        } else if !run.is_empty() {
            units.push(std::mem::take(&mut run));
        }
    }
    let calendar = |u: &str| {
        u == "M"
            || matches!(
                u.to_lowercase().as_str(),
                "month" | "months" | "y" | "year" | "years"
            )
    };
    if units.iter().any(|u| calendar(u)) {
        return Err(SignoError::CalendarDuration(s.to_string()));
    }
    humantime::parse_duration(trimmed).map_err(|_| SignoError::UnrecognizedDuration(s.to_string()))
}

/// Add a (already parsed) duration to an instant.
pub fn add_duration(dt: DateTime<Utc>, d: StdDuration) -> Option<DateTime<Utc>> {
    let span = TimeDelta::from_std(d).ok()?;
    dt.checked_add_signed(span)
}

/// Humanize a span: `1d 1h 30m`, `-1d`, `0s`. Zero-valued units are
/// omitted; the result is never empty (`0s` for an instant).
pub fn humanize(span: TimeDelta) -> String {
    let mut out = String::new();
    let mut rest = span;

    if rest < TimeDelta::zero() {
        out.push('-');
        rest = -rest;
    }

    let days = rest.num_days();
    rest -= TimeDelta::days(days);
    let hours = rest.num_hours();
    rest -= TimeDelta::hours(hours);
    let minutes = rest.num_minutes();
    rest -= TimeDelta::minutes(minutes);
    let seconds = rest.num_seconds();

    if days > 0 {
        out.push_str(&format!("{days}d "));
    }
    if hours > 0 {
        out.push_str(&format!("{hours}h "));
    }
    if minutes > 0 {
        out.push_str(&format!("{minutes}m "));
    }
    if seconds > 0 {
        out.push_str(&format!("{seconds}s "));
    }

    let trimmed = out.trim_end().to_string();
    if trimmed == "-" {
        "-0s".into()
    } else if trimmed.is_empty() {
        "0s".into()
    } else {
        trimmed
    }
}

/// Render an instant in a named IANA zone as RFC 3339 (UTC gets a bare `Z`).
/// Refuses zones whose offset at that instant has a seconds component.
pub fn format_in_zone(dt: &DateTime<Utc>, zone: &str) -> Result<String, SignoError> {
    let tz: Tz = zone
        .parse()
        .map_err(|_| SignoError::UnknownZone(zone.to_string()))?;
    let local = dt.with_timezone(&tz);
    let offset_seconds = local.offset().fix().local_minus_utc();
    if offset_seconds % 60 != 0 {
        return Err(SignoError::SubMinuteOffset {
            zone: zone.to_string(),
            offset_seconds,
        });
    }
    let use_z = tz == chrono_tz::UTC;
    Ok(local.to_rfc3339_opts(SecondsFormat::Secs, use_z))
}

/// Render an instant in a named IANA zone for humans: date, time, zone name.
pub fn human_in_zone(dt: &DateTime<Utc>, zone: &str) -> Result<String, SignoError> {
    let tz: Tz = zone
        .parse()
        .map_err(|_| SignoError::UnknownZone(zone.to_string()))?;
    Ok(dt
        .with_timezone(&tz)
        .format("%Y-%m-%d %H:%M:%S %Z")
        .to_string())
}

/// Result of resolving a wall time in a zone (mirrors `lean/SignoModel/Resolution.lean`).
/// `earlier`/`later` are in time order; in a gap they are the two interpretations
/// (post-transition offset gives the earlier instant, pre-transition the later).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolution {
    Unique(DateTime<Utc>),
    Ambiguous {
        earlier: DateTime<Utc>,
        later: DateTime<Utc>,
    },
    Nonexistent {
        earlier: DateTime<Utc>,
        later: DateTime<Utc>,
    },
}

/// Disambiguation vocabulary (Temporal). `Reject` is signo's default (D1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Policy {
    #[default]
    Reject,
    Earlier,
    Later,
    /// RFC 5545: fold -> first occurrence; gap -> offset before the gap.
    Compatible,
}

/// Resolve a plain datetime (`YYYY-MM-DDTHH:MM[:SS]`) in an IANA zone.
pub fn resolve(naive: &str, zone: &str) -> Result<Resolution, SignoError> {
    let n = parse_plain_datetime(naive)?;
    let tz: Tz = zone
        .parse()
        .map_err(|_| SignoError::UnknownZone(zone.to_string()))?;
    Ok(match tz.from_local_datetime(&n) {
        chrono::LocalResult::Single(t) => Resolution::Unique(t.with_timezone(&Utc)),
        chrono::LocalResult::Ambiguous(a, b) => {
            let (a, b) = (a.with_timezone(&Utc), b.with_timezone(&Utc));
            Resolution::Ambiguous {
                earlier: a.min(b),
                later: a.max(b),
            }
        }
        chrono::LocalResult::None => {
            // Interpret the skipped wall time with the offset in force just
            // before and just after the jump (a day either side is enough for
            // any single transition).
            let off = |d: TimeDelta| {
                tz.offset_from_utc_datetime(&(n + d))
                    .fix()
                    .local_minus_utc()
            };
            let pre = n.and_utc() - TimeDelta::seconds(off(TimeDelta::days(-1)) as i64);
            let post = n.and_utc() - TimeDelta::seconds(off(TimeDelta::days(1)) as i64);
            Resolution::Nonexistent {
                earlier: pre.min(post),
                later: pre.max(post),
            }
        }
    })
}

/// Apply a policy to a resolution. `Reject` succeeds only on a unique resolution.
pub fn apply(policy: Policy, r: &Resolution) -> Result<DateTime<Utc>, SignoError> {
    match (policy, *r) {
        (_, Resolution::Unique(t)) => Ok(t),
        (Policy::Reject, Resolution::Ambiguous { .. }) => Err(SignoError::Ambiguous),
        (Policy::Reject, Resolution::Nonexistent { .. }) => Err(SignoError::Nonexistent),
        (Policy::Earlier, Resolution::Ambiguous { earlier, .. })
        | (Policy::Earlier, Resolution::Nonexistent { earlier, .. })
        | (Policy::Compatible, Resolution::Ambiguous { earlier, .. }) => Ok(earlier),
        (Policy::Later, Resolution::Ambiguous { later, .. })
        | (Policy::Later, Resolution::Nonexistent { later, .. })
        | (Policy::Compatible, Resolution::Nonexistent { later, .. }) => Ok(later),
    }
}

/// RFC 3339 (UTC, `Z` suffix) — the machine-readable output format.
pub fn to_iso(dt: &DateTime<Utc>) -> String {
    dt.to_rfc3339_opts(SecondsFormat::Secs, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utc(s: &str) -> DateTime<Utc> {
        parse_datetime(s).expect("fixture parses")
    }

    #[test]
    fn parse_accepts_rfc3339_with_offset() {
        // 01:30 in +01:00 is 00:30 UTC.
        assert_eq!(
            utc("2026-01-01T01:30:00+01:00"),
            utc("2026-01-01T00:30:00Z")
        );
    }

    #[test]
    fn parse_refuses_date_only() {
        assert_eq!(
            parse_datetime("2026-01-01"),
            Err(SignoError::MissingOffset("2026-01-01".into()))
        );
    }

    #[test]
    fn parse_epoch_seconds_round_trips() {
        assert_eq!(utc("1767225600"), utc("2026-01-01T00:00:00Z"));
    }

    #[test]
    fn parse_refuses_naive_stamps() {
        for s in [
            "2026-01-01 05:00",
            "2026-01-01T05:00:00",
            "2026-01-01T05:00",
        ] {
            assert_eq!(
                parse_datetime(s),
                Err(SignoError::MissingOffset(s.into())),
                "{s}"
            );
        }
    }

    #[test]
    fn parse_refuses_leap_second() {
        assert_eq!(
            parse_datetime("2016-12-31T23:59:60Z"),
            Err(SignoError::LeapSecond("2016-12-31T23:59:60Z".into()))
        );
    }

    #[test]
    fn duration_refuses_calendar_units() {
        for s in ["1month", "2 months", "1y", "3 years", "1M"] {
            assert_eq!(
                parse_duration(s),
                Err(SignoError::CalendarDuration(s.into())),
                "{s}"
            );
        }
        assert!(parse_duration("90m").is_ok() && parse_duration("1w 2d").is_ok());
    }

    #[test]
    fn zone_rendering_refuses_subminute_offsets() {
        // 1920 Buenos Aires used about -04:16:48; RFC 3339 offsets are minute-resolution.
        let dt = utc("1920-05-01T04:16:47Z");
        assert!(matches!(
            format_in_zone(&dt, "America/Argentina/Buenos_Aires"),
            Err(SignoError::SubMinuteOffset { .. })
        ));
    }

    #[test]
    fn resolve_new_york_gap_fold_unique() {
        let gap = resolve("2026-03-08T02:30:00", "America/New_York").unwrap();
        assert_eq!(
            gap,
            Resolution::Nonexistent {
                earlier: utc("2026-03-08T06:30:00Z"),
                later: utc("2026-03-08T07:30:00Z"),
            }
        );
        let fold = resolve("2026-11-01T01:30:00", "America/New_York").unwrap();
        assert_eq!(
            fold,
            Resolution::Ambiguous {
                earlier: utc("2026-11-01T05:30:00Z"),
                later: utc("2026-11-01T06:30:00Z"),
            }
        );
        assert!(matches!(
            resolve("2026-07-04T12:00:00", "America/New_York").unwrap(),
            Resolution::Unique(_)
        ));
    }

    #[test]
    fn policy_reject_refuses_and_compatible_matches_rfc5545() {
        let gap = resolve("2007-03-11T02:30:00", "America/New_York").unwrap();
        let fold = resolve("2007-11-04T01:30:00", "America/New_York").unwrap();
        assert_eq!(apply(Policy::Reject, &gap), Err(SignoError::Nonexistent));
        assert_eq!(apply(Policy::Reject, &fold), Err(SignoError::Ambiguous));
        // RFC 5545 s3.3.5: gap -> 03:30 EDT (07:30Z); fold -> first occurrence, EDT (05:30Z).
        assert_eq!(
            apply(Policy::Compatible, &gap).unwrap(),
            utc("2007-03-11T07:30:00Z")
        );
        assert_eq!(
            apply(Policy::Compatible, &fold).unwrap(),
            utc("2007-11-04T05:30:00Z")
        );
    }

    #[test]
    fn parse_rejects_garbage() {
        assert_eq!(
            parse_datetime("not-a-date"),
            Err(SignoError::UnrecognizedDatetime("not-a-date".into()))
        );
    }

    #[test]
    fn humanize_full_breakdown() {
        let span = utc("2026-01-02T01:30:00Z") - utc("2026-01-01T00:00:00Z");
        assert_eq!(humanize(span), "1d 1h 30m");
    }

    #[test]
    fn humanize_negative_is_signed() {
        let span = utc("2026-01-01T00:00:00Z") - utc("2026-01-02T00:00:00Z");
        assert_eq!(humanize(span), "-1d");
    }

    #[test]
    fn humanize_zero_is_explicit() {
        assert_eq!(humanize(TimeDelta::zero()), "0s");
    }

    #[test]
    fn humanize_seconds_only() {
        assert_eq!(humanize(TimeDelta::seconds(45)), "45s");
    }

    #[test]
    fn add_arithmetic() {
        let dt = utc("2026-01-01T00:00:00Z");
        let d = parse_duration("90m").unwrap();
        assert_eq!(add_duration(dt, d).unwrap(), utc("2026-01-01T01:30:00Z"));
    }

    #[test]
    fn zone_rendering_utc_gets_bare_z() {
        let dt = utc("2026-01-01T00:00:00Z");
        assert_eq!(format_in_zone(&dt, "UTC").unwrap(), "2026-01-01T00:00:00Z");
    }

    #[test]
    fn zone_rendering_offset_zone() {
        let dt = utc("2026-01-01T00:00:00Z");
        assert_eq!(
            format_in_zone(&dt, "America/Argentina/Buenos_Aires").unwrap(),
            "2025-12-31T21:00:00-03:00"
        );
    }

    #[test]
    fn zone_rendering_rejects_unknown() {
        let dt = utc("2026-01-01T00:00:00Z");
        assert_eq!(
            format_in_zone(&dt, "Bogus/Zone"),
            Err(SignoError::UnknownZone("Bogus/Zone".into()))
        );
    }
}
