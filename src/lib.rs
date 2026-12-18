//! signo — time management core.
//!
//! Pure datetime arithmetic: parsing, humanizing, zone rendering. Every
//! function is deterministic given its inputs (only [`now_utc`] touches the
//! clock) so both the unit tests and the CLI tests use fixed fixtures.
//!
//! Conventions (documented behavior, not accidents):
//! - `parse_datetime` accepts RFC 3339, `YYYY-MM-DD` (UTC midnight), bare
//!   epoch seconds, `now`, and naive `YYYY-MM-DD[ T]HH:MM[:SS]` — naive
//!   stamps are read as **UTC**, never local, so scripts are reproducible
//!   across machines.
//! - Machine output is RFC 3339 with a `Z` suffix for UTC.
//! - Durations are humantime syntax: `90m`, `2d 3h`, `1h 30m 10s`.

pub mod civil;

use chrono::{DateTime, SecondsFormat, TimeDelta, Utc};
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
        }
    }
}

impl std::error::Error for SignoError {}

/// The current instant. The one function in the crate that reads the clock.
pub fn now_utc() -> DateTime<Utc> {
    Utc::now()
}

/// Parse a datetime from any of the accepted forms (see crate docs).
pub fn parse_datetime(s: &str) -> Result<DateTime<Utc>, SignoError> {
    let s = s.trim();

    if s == "now" {
        return Ok(now_utc());
    }

    // Bare epoch seconds (all digits, optionally signed).
    if let Ok(secs) = s.parse::<i64>() {
        return DateTime::from_timestamp(secs, 0)
            .ok_or_else(|| SignoError::UnrecognizedDatetime(s.to_string()));
    }

    // RFC 3339 with explicit offset (also covers trailing Z).
    if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
        return Ok(dt.with_timezone(&Utc));
    }

    // Date-only: UTC midnight.
    if let Ok(date) = chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        return Ok(date.and_hms_opt(0, 0, 0).unwrap().and_utc());
    }

    // Naive local-ish stamp without offset — read as UTC.
    for fmt in [
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%dT%H:%M:%S",
        "%Y-%m-%d %H:%M",
        "%Y-%m-%dT%H:%M",
    ] {
        if let Ok(naive) = chrono::NaiveDateTime::parse_from_str(s, fmt) {
            return Ok(naive.and_utc());
        }
    }

    Err(SignoError::UnrecognizedDatetime(s.to_string()))
}

/// Parse a humantime duration string into a chrono span.
pub fn parse_duration(s: &str) -> Result<StdDuration, SignoError> {
    humantime::parse_duration(s.trim()).map_err(|_| SignoError::UnrecognizedDuration(s.to_string()))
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
pub fn format_in_zone(dt: &DateTime<Utc>, zone: &str) -> Result<String, SignoError> {
    let tz: Tz = zone
        .parse()
        .map_err(|_| SignoError::UnknownZone(zone.to_string()))?;
    let use_z = tz == chrono_tz::UTC;
    Ok(dt
        .with_timezone(&tz)
        .to_rfc3339_opts(SecondsFormat::Secs, use_z))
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
    fn parse_date_only_is_utc_midnight() {
        assert_eq!(utc("2026-01-01"), utc("2026-01-01T00:00:00Z"));
    }

    #[test]
    fn parse_epoch_seconds_round_trips() {
        assert_eq!(utc("1767225600"), utc("2026-01-01T00:00:00Z"));
    }

    #[test]
    fn parse_naive_is_utc_not_local() {
        // Deterministic regardless of the machine's TZ.
        assert_eq!(utc("2026-01-01 05:00"), utc("2026-01-01T05:00:00Z"));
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
