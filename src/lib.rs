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
//! - Machine output is RFC 3339 with a `Z` suffix for UTC; local wall times
//!   render in RFC 9557 wire form with the critical `[!Zone]` flag so a later
//!   tzdb rule change is detectable instead of silently absorbed.
//! - Durations on instants are ELAPSED time (`90m`, `1w 2d 3h`; `d` = 24h).
//!   Calendar units (`month`, `year`) need a zone and are refused here.
//! - Zone rendering refuses sub-minute offsets (RFC 3339 cannot carry them);
//!   the check is instant-dependent, so it runs on the RESOLVED candidates of
//!   every zone path (`resolve`, `format_in_zone`, `human_in_zone`), not just
//!   rendering.
//! - Zones are named IANA names only (L11): signed numeric offset forms
//!   (`+01:00`, `-05:00`, compact `+0100`, `[+01:00]` suffixes) are refused
//!   with `OffsetOnlyZone` by [`require_named_zone`] on every zone-string
//!   entry point.
//! - Calendar shift ([`shift_calendar`]) moves a wall time by whole months
//!   (`P1M`, `P1Y`). When the target month has no such day of month, a
//!   [`MonthEndPolicy`] decides: `Reject` (default) errors with
//!   [`SignoError::NoMonthEndCounterpart`], `Constrain` clamps to the month's
//!   last day, `Overflow` rolls the surplus into the next month (L12,
//!   charly-jju). The vocabulary is signo's own — no standard (RFC 5545,
//!   Temporal) defines month-end arithmetic; a deliberate deviation like D1
//!   — and it composes with [`Policy`]: the shifted wall time resolves
//!   through zone rules with the given disambiguation policy.
//!
//! Rationale: the name-form and sub-minute checks are split (design
//! Decision 1) because the sub-minute verdict depends on the instant: a shared
//! instant-taking helper (`refuse_sub_minute_offset`) composes with the
//! name-only parser at every call site so the paths cannot drift
//! (charly-4bx). tzdb version and RFC 9557 rendering are exposed so the CLI
//! resolve surface can stamp every envelope and emit wire forms whose
//! critical `[!Zone]` flag makes tzdb drift detectable (charly-wxo). The
//! month-end vocabulary is deliberately signo's own (design Decision 2,
//! charly-jju): `reject` matches the house default of never guessing.
//! Out-of-range values (epoch bounds, duration overflow) get a dedicated
//! [`SignoError::RangeOverflow`] instead of conflating with the
//! unrecognized-input error, whose message would recommend the very input
//! form that failed (L14, charly-6sv).

pub mod civil;

use chrono::{DateTime, NaiveDate, NaiveDateTime, Offset, SecondsFormat, TimeDelta, TimeZone, Utc};
use chrono::{Datelike, Timelike};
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
    /// A syntactically valid value sits outside the representable datetime
    /// range (epoch seconds beyond the i64/chrono bounds; duration addition
    /// that would overflow). Carries the offending input (L14 — charly-6sv).
    RangeOverflow(String),
    /// Zone offset with a seconds component (pre-1970 mean-time zones).
    SubMinuteOffset {
        zone: String,
        offset_seconds: i32,
    },
    /// A signed numeric offset (`+01:00`, `-05:00`, `+0100`, `[+01:00]`)
    /// where a named IANA zone is required.
    OffsetOnlyZone(String),
    /// Wall time occurs twice and the policy refuses to choose.
    Ambiguous,
    /// Wall time was skipped by a clock change and the policy refuses to choose.
    Nonexistent,
    /// The shifted day of month has no counterpart in the target month
    /// (e.g. January 31 shifted by `P1M`: February has no day 31) and the
    /// month-end policy is `Reject`.
    NoMonthEndCounterpart {
        target_month: u32,
        day: u32,
    },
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
            Self::OffsetOnlyZone(s) => write!(
                f,
                "`{s}` is an offset, not a zone — a named IANA zone is required \
                 (e.g. Europe/Madrid); an offset cannot name a zone"
            ),
            Self::MissingOffset(s) => write!(
                f,
                "`{s}` has no offset or zone, so it is not an instant — add `Z` or a numeric \
                 offset, or resolve it with a zone and policy"
            ),
            Self::LeapSecond(s) => write!(f, "leap second in `{s}` is not supported"),
            Self::RangeOverflow(s) => write!(
                f,
                "`{s}` is out of the representable datetime range \
                 (±262143 years around the epoch)"
            ),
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
            Self::NoMonthEndCounterpart { target_month, day } => write!(
                f,
                "day {day} does not exist in month {target_month} — declare a month-end \
                 policy (constrain clamps to the month end, overflow rolls into the next month)"
            ),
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

    // Bare epoch seconds (POSIX; approximates elapsed seconds, ignores leap
    // seconds). Digit-shaped input that fails the i64 or chrono bounds is a
    // typed range error echoing the input, NOT an unrecognized datetime —
    // the old message recommended "epoch seconds" for exactly these values
    // (L14 — charly-6sv).
    let digits = s.strip_prefix('-').unwrap_or(s);
    if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
        return s
            .parse::<i64>()
            .ok()
            .and_then(|secs| DateTime::from_timestamp(secs, 0))
            .ok_or_else(|| SignoError::RangeOverflow(s.to_string()));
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
/// Leap seconds (`:60`) are refused: chrono parses them leap-naive (second
/// 60 becomes nanosecond ≥ 1e9), which would silently resolve on the
/// resolve path instead of refusing (charly-3df).
pub fn parse_plain_datetime(s: &str) -> Result<NaiveDateTime, SignoError> {
    let s = s.trim();
    for fmt in ["%Y-%m-%dT%H:%M:%S", "%Y-%m-%dT%H:%M"] {
        if let Ok(n) = NaiveDateTime::parse_from_str(s, fmt) {
            if n.nanosecond() >= 1_000_000_000 {
                return Err(SignoError::LeapSecond(s.to_string()));
            }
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

/// Add a (already parsed) duration to an instant. Overflow is a typed
/// [`SignoError::RangeOverflow`] echoing the operands — never a panic, wrap,
/// or silent saturation, and never conflated with unrecognized input
/// (L14 — charly-6sv).
pub fn add_duration(dt: DateTime<Utc>, d: StdDuration) -> Result<DateTime<Utc>, SignoError> {
    let overflow = || SignoError::RangeOverflow(format!("{dt} + {}s", d.as_secs()));
    let span = TimeDelta::from_std(d).map_err(|_| overflow())?;
    dt.checked_add_signed(span).ok_or_else(overflow)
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

/// Parse a zone STRING as a named IANA zone, refusing offset-only forms (L11).
/// Signed numeric offsets in every spelled form — `+HH:MM`, `-HH:MM`, compact
/// `+HHMM`, and RFC 9557-style offset-only suffixes `[+HH:MM]` — are refused
/// with [`SignoError::OffsetOnlyZone`] echoing the input; anything that is
/// still not an IANA name falls through to [`SignoError::UnknownZone`].
/// Name-form rejection ONLY: the sub-minute verdict is instant-dependent and
/// lives in [`refuse_sub_minute_offset`] (design Decision 1).
pub fn require_named_zone(zone: &str) -> Result<Tz, SignoError> {
    let z = zone.trim();
    let inner = z.strip_prefix('[').and_then(|s| s.strip_suffix(']'));
    let candidate = inner.unwrap_or(z);
    let is_offset_form = (candidate.starts_with('+') || candidate.starts_with('-'))
        && candidate.len() > 1
        && candidate[1..]
            .bytes()
            .all(|b| b.is_ascii_digit() || b == b':');
    if is_offset_form {
        return Err(SignoError::OffsetOnlyZone(z.to_string()));
    }
    candidate
        .parse()
        .map_err(|_| SignoError::UnknownZone(z.to_string()))
}

/// Refuse zones whose offset at `instant` has a seconds component (pre-1970
/// mean-time zones): RFC 3339 cannot carry them. The sub-minute verdict is
/// instant-dependent, so every zone path calls this on its resolved
/// candidate(s) (design Decision 1, charly-4bx).
pub fn refuse_sub_minute_offset(tz: Tz, instant: DateTime<Utc>) -> Result<(), SignoError> {
    let offset_seconds = instant.with_timezone(&tz).offset().fix().local_minus_utc();
    if offset_seconds % 60 != 0 {
        return Err(SignoError::SubMinuteOffset {
            zone: tz.name().to_string(),
            offset_seconds,
        });
    }
    Ok(())
}

/// Render an instant in a named IANA zone as RFC 3339 (UTC gets a bare `Z`).
/// Refuses offset-only zone forms and zones whose offset at that instant has
/// a seconds component.
pub fn format_in_zone(dt: &DateTime<Utc>, zone: &str) -> Result<String, SignoError> {
    let tz = require_named_zone(zone)?;
    refuse_sub_minute_offset(tz, *dt)?;
    let local = dt.with_timezone(&tz);
    let use_z = tz == chrono_tz::UTC;
    Ok(local.to_rfc3339_opts(SecondsFormat::Secs, use_z))
}

/// Render an instant in a named IANA zone for humans: date, time, zone name.
pub fn human_in_zone(dt: &DateTime<Utc>, zone: &str) -> Result<String, SignoError> {
    let tz = require_named_zone(zone)?;
    refuse_sub_minute_offset(tz, *dt)?;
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
/// The zone must be a named IANA name (`require_named_zone`), and every
/// resolved candidate instant is checked for sub-minute offsets
/// (`refuse_sub_minute_offset`) — an LMT-era wall time is refused, not
/// silently resolved (charly-4bx).
pub fn resolve(naive: &str, zone: &str) -> Result<Resolution, SignoError> {
    let n = parse_plain_datetime(naive)?;
    let tz = require_named_zone(zone)?;
    let check = |t: DateTime<Utc>| refuse_sub_minute_offset(tz, t);
    Ok(match tz.from_local_datetime(&n) {
        chrono::LocalResult::Single(t) => {
            check(t.with_timezone(&Utc))?;
            Resolution::Unique(t.with_timezone(&Utc))
        }
        chrono::LocalResult::Ambiguous(a, b) => {
            let (a, b) = (a.with_timezone(&Utc), b.with_timezone(&Utc));
            check(a)?;
            check(b)?;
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
            check(pre)?;
            check(post)?;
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

/// Month-end vocabulary (signo's own; no standard defines month-end
/// arithmetic). `Reject` is signo's default (like D1): shifting a day of
/// month that the target month does not have is an error, never a guess.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MonthEndPolicy {
    #[default]
    Reject,
    /// Clamp to the target month's last day (`2026-01-31` + `P1M` → `02-28`).
    Constrain,
    /// Roll the surplus days into the following month (`01-31` + `P1M` → `03-03`).
    Overflow,
}

/// Parse a CALENDAR duration: ISO 8601 `PnM` / `PnY` (and combinations
/// like `P1Y6M`), as a total number of months. Elapsed forms belong to
/// [`parse_duration`]; calendar units are exactly what this accepts.
pub fn parse_calendar_duration(s: &str) -> Result<i64, SignoError> {
    let bad = || SignoError::UnrecognizedDuration(s.trim().to_string());
    let body = s.trim().strip_prefix('P').ok_or_else(bad)?;
    let (mut months, mut num, mut seen) = (0i64, String::new(), false);
    for c in body.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_digit() {
            num.push(c);
            continue;
        }
        if num.is_empty() {
            // trailing sentinel after a complete designator, or stray separators
            if c == ' ' && seen {
                break;
            }
            return Err(bad());
        }
        let n: i64 = num.parse().map_err(|_| bad())?;
        num.clear();
        match c {
            'Y' => {
                months += n * 12;
                seen = true;
            }
            'M' => {
                months += n;
                seen = true;
            }
            _ => return Err(bad()),
        }
    }
    if !seen {
        return Err(bad());
    }
    Ok(months)
}

/// Calendar shift: move the wall time `naive` (in IANA `zone`) by whole
/// `months`, per the [`MonthEndPolicy`], then resolve the resulting wall
/// time through zone rules with the disambiguation `policy` — a shift that
/// lands in a fold or gap answers through the same [`Policy`] semantics as
/// [`resolve`] (L12). The zone must be a named IANA name; sub-minute offsets
/// at the resolved instant are refused like every zone path.
pub fn shift_calendar(
    naive: &str,
    zone: &str,
    months: i64,
    month_end: MonthEndPolicy,
    policy: Policy,
) -> Result<DateTime<Utc>, SignoError> {
    let n = parse_plain_datetime(naive)?;
    let total = n.year() as i64 * 12 + (n.month() as i64 - 1) + months;
    let (ty, tm0) = (total.div_euclid(12), total.rem_euclid(12));
    let (mut ty, mut tm) = (ty as i32, (tm0 + 1) as u32);
    let mut day = n.day();
    let last = days_in_month(ty, tm);
    if day > last {
        match month_end {
            MonthEndPolicy::Reject => {
                return Err(SignoError::NoMonthEndCounterpart {
                    target_month: tm,
                    day,
                });
            }
            MonthEndPolicy::Constrain => day = last,
            MonthEndPolicy::Overflow => {
                // One roll suffices: day <= 31 and every month has >= 28 days.
                day -= last;
                if tm == 12 {
                    tm = 1;
                    ty += 1;
                } else {
                    tm += 1;
                }
            }
        }
    }
    let shifted = format!("{ty:04}-{tm:02}-{day:02}T{}", n.format("%H:%M:%S"));
    apply(policy, &resolve(&shifted, zone)?)
}

/// Days in a month (proleptic Gregorian), for month-end clamping.
fn days_in_month(year: i32, month: u32) -> u32 {
    let next_year = if month == 12 { year + 1 } else { year };
    let next_month = if month == 12 { 1 } else { month + 1 };
    (NaiveDate::from_ymd_opt(next_year, next_month, 1).expect("valid first-of-month")
        - NaiveDate::from_ymd_opt(year, month, 1).expect("valid first-of-month"))
    .num_days() as u32
}

/// Version of the IANA tzdb compiled into this binary (via chrono-tz).
/// Reported on EVERY resolve envelope, success or failure.
pub fn tzdb_version() -> &'static str {
    chrono_tz::IANA_TZDB_VERSION
}

/// RFC 9557 wire form: `<local-offset>[!<Zone>]` — the `!` marks the zone
/// suffix as CRITICAL, so consumers must reject a time whose zone rules no
/// longer produce this offset (RFC 9557 §3.4).
pub fn to_rfc9557(dt: &DateTime<Tz>) -> String {
    format!(
        "{}[!{}]",
        dt.format("%Y-%m-%dT%H:%M:%S%:z"),
        dt.timezone().name()
    )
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
    fn tzdb_version_is_non_empty() {
        assert!(!tzdb_version().is_empty());
    }

    #[test]
    fn rfc9557_carries_offset_and_critical_zone() {
        // design §2 example: the post-gap EDT time renders with its offset
        // and the critical `[!Zone]` suffix.
        let tz: Tz = "America/New_York".parse().expect("zone parses");
        let dt = tz
            .from_local_datetime(
                &parse_plain_datetime("2026-03-08T03:30:00").expect("wall time parses"),
            )
            .unwrap();
        assert_eq!(
            to_rfc9557(&dt),
            "2026-03-08T03:30:00-04:00[!America/New_York]"
        );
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
    fn parse_plain_datetime_rejects_leap_second() {
        // chrono parses `:60` leap-naive; the resolve-path parser must refuse.
        assert_eq!(
            parse_plain_datetime("2026-06-30T23:59:60"),
            Err(SignoError::LeapSecond("2026-06-30T23:59:60".into()))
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
    fn month_end_trichotomy_madrid_p1m() {
        // Spec Req 2: the three Madrid 2026-01-31T12:00 + P1M outcomes.
        assert_eq!(
            shift_calendar(
                "2026-01-31T12:00:00",
                "Europe/Madrid",
                1,
                MonthEndPolicy::Reject,
                Policy::Reject
            ),
            Err(SignoError::NoMonthEndCounterpart {
                target_month: 2,
                day: 31
            })
        );
        assert_eq!(
            shift_calendar(
                "2026-01-31T12:00:00",
                "Europe/Madrid",
                1,
                MonthEndPolicy::Constrain,
                Policy::Reject
            )
            .unwrap(),
            utc("2026-02-28T11:00:00Z")
        );
        assert_eq!(
            shift_calendar(
                "2026-01-31T12:00:00",
                "Europe/Madrid",
                1,
                MonthEndPolicy::Overflow,
                Policy::Reject
            )
            .unwrap(),
            utc("2026-03-03T11:00:00Z")
        );
    }

    #[test]
    fn month_end_leap_february_trichotomy() {
        // 2024-01-31 + P1M: constrain clamps to 02-29, overflow rolls to 03-02.
        let shift = |me| shift_calendar("2024-01-31T12:00:00", "Asia/Tokyo", 1, me, Policy::Reject);
        assert_eq!(
            shift(MonthEndPolicy::Reject),
            Err(SignoError::NoMonthEndCounterpart {
                target_month: 2,
                day: 31
            })
        );
        assert_eq!(
            shift(MonthEndPolicy::Constrain).unwrap(),
            utc("2024-02-29T03:00:00Z")
        );
        assert_eq!(
            shift(MonthEndPolicy::Overflow).unwrap(),
            utc("2024-03-02T03:00:00Z")
        );
    }

    #[test]
    fn month_end_leap_day_shifted_by_p1y() {
        // 2024-02-29 + P1Y: 2025 has no day 29; overflow rolls one day to 03-01.
        assert_eq!(
            shift_calendar(
                "2024-02-29T12:00:00",
                "Europe/Madrid",
                12,
                MonthEndPolicy::Reject,
                Policy::Reject
            ),
            Err(SignoError::NoMonthEndCounterpart {
                target_month: 2,
                day: 29
            })
        );
        assert_eq!(
            shift_calendar(
                "2024-02-29T12:00:00",
                "Europe/Madrid",
                12,
                MonthEndPolicy::Constrain,
                Policy::Reject
            )
            .unwrap(),
            utc("2025-02-28T11:00:00Z")
        );
        assert_eq!(
            shift_calendar(
                "2024-02-29T12:00:00",
                "Europe/Madrid",
                12,
                MonthEndPolicy::Overflow,
                Policy::Reject
            )
            .unwrap(),
            utc("2025-03-01T11:00:00Z")
        );
    }

    #[test]
    fn shift_calendar_resolves_gap_and_fold_through_policy() {
        // 2026-02-08T02:30 NY + P1M lands in the 03-08 gap; 2026-10-08T01:30
        // + P1M lands in the 11-01 fold. Disambiguation is the existing Policy.
        let shift = |wall: &str, p: Policy| {
            shift_calendar(wall, "America/New_York", 1, MonthEndPolicy::Constrain, p)
        };
        let gap = resolve("2026-03-08T02:30:00", "America/New_York").unwrap();
        let fold = resolve("2026-11-01T01:30:00", "America/New_York").unwrap();
        assert_eq!(
            shift("2026-02-08T02:30:00", Policy::Reject),
            apply(Policy::Reject, &gap)
        );
        assert_eq!(
            shift("2026-02-08T02:30:00", Policy::Earlier),
            apply(Policy::Earlier, &gap)
        );
        assert_eq!(
            shift("2026-02-08T02:30:00", Policy::Later),
            apply(Policy::Later, &gap)
        );
        assert_eq!(
            shift("2026-02-08T02:30:00", Policy::Compatible),
            apply(Policy::Compatible, &gap)
        );
        assert_eq!(
            shift("2026-10-01T01:30:00", Policy::Reject),
            apply(Policy::Reject, &fold)
        );
        assert_eq!(
            shift("2026-10-01T01:30:00", Policy::Earlier),
            apply(Policy::Earlier, &fold)
        );
        assert_eq!(
            shift("2026-10-01T01:30:00", Policy::Later),
            apply(Policy::Later, &fold)
        );
        assert_eq!(
            shift("2026-10-01T01:30:00", Policy::Compatible),
            apply(Policy::Compatible, &fold)
        );
    }

    #[test]
    fn calendar_duration_parses_iso_forms() {
        assert_eq!(parse_calendar_duration("P1M"), Ok(1));
        assert_eq!(parse_calendar_duration("P12M"), Ok(12));
        assert_eq!(parse_calendar_duration("P1Y"), Ok(12));
        assert_eq!(parse_calendar_duration("P1Y6M"), Ok(18));
        assert_eq!(
            parse_calendar_duration("90m"),
            Err(SignoError::UnrecognizedDuration("90m".into()))
        );
        assert_eq!(
            parse_calendar_duration("P"),
            Err(SignoError::UnrecognizedDuration("P".into()))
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
