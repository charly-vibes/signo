//! Proleptic Gregorian civil-date arithmetic on plain integers.
//!
//! Purpose: the pure, loop-free core of date arithmetic (the "simplest tier" of
//! the design's difficulty ranking), small enough for exhaustive proof.
//! Responsibilities: leap years, month lengths, days-since-1970 <-> (y, m, d).
//! Rationale: Kani proves the round trip for ALL dates in range (no sampling);
//! Hegel samples it across the wider i64 domain; Lean states it abstractly.
//! Algorithm: Howard Hinnant's `days_from_civil` / `civil_from_days`.

/// Gregorian leap-year rule.
pub const fn is_leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

/// Days in month `m` (1..=12) of year `y`.
pub const fn days_in_month(y: i64, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap(y) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// Is (y, m, d) a real Gregorian date?
pub const fn is_valid(y: i64, m: u32, d: u32) -> bool {
    m >= 1 && m <= 12 && d >= 1 && d <= days_in_month(y, m)
}

/// Days since 1970-01-01 of a valid civil date.
pub const fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400; // [0, 399]
    let mp = (m as i64 + 9) % 12; // March = 0
    let doy = (153 * mp + 2) / 5 + d as i64 - 1; // [0, 365]
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy; // [0, 146096]
    era * 146_097 + doe - 719_468
}

/// Civil date of a day count since 1970-01-01.
pub const fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epoch_is_day_zero() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(civil_from_days(0), (1970, 1, 1));
    }

    #[test]
    fn known_dates() {
        assert_eq!(days_from_civil(2000, 2, 29), 11_016);
        assert_eq!(days_from_civil(2026, 1, 1), 20_454); // 1767225600 / 86400
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
    }

    #[test]
    fn leap_rule_edge_years() {
        assert!(is_leap(2000) && is_leap(2024) && !is_leap(1900) && !is_leap(2100));
    }

    #[test]
    fn feb_29_only_in_leap_years() {
        assert!(is_valid(2024, 2, 29) && !is_valid(2023, 2, 29) && !is_valid(1900, 2, 29));
    }
}

/// Kani proofs (`cargo kani`): quantify over ALL inputs in the stated bounds.
#[cfg(kani)]
mod proofs {
    use super::*;

    /// Round trip: every valid date in [-9999, 9999] survives date -> days -> date.
    #[kani::proof]
    fn civil_round_trip() {
        let y: i64 = kani::any();
        let m: u32 = kani::any();
        let d: u32 = kani::any();
        kani::assume((-9999..=9999).contains(&y));
        kani::assume(is_valid(y, m, d));
        assert_eq!(civil_from_days(days_from_civil(y, m, d)), (y, m, d));
    }

    /// Inverse direction: every day count in range maps to a valid date.
    #[kani::proof]
    fn days_round_trip_and_valid() {
        let z: i64 = kani::any();
        kani::assume((-4_000_000..=4_000_000).contains(&z));
        let (y, m, d) = civil_from_days(z);
        assert!(is_valid(y, m, d));
        assert_eq!(days_from_civil(y, m, d), z);
    }

    /// Consecutive days differ by exactly one day (monotone, no gaps, no repeats).
    #[kani::proof]
    fn consecutive_days_are_adjacent() {
        let y: i64 = kani::any();
        let m: u32 = kani::any();
        let d: u32 = kani::any();
        kani::assume((-9999..=9999).contains(&y));
        kani::assume(is_valid(y, m, d));
        let n = days_from_civil(y, m, d);
        let (y2, m2, d2) = civil_from_days(n + 1);
        let next_in_month = d < days_in_month(y, m);
        if next_in_month {
            assert_eq!((y2, m2, d2), (y, m, d + 1));
        } else if m < 12 {
            assert_eq!((y2, m2, d2), (y, m + 1, 1));
        } else {
            assert_eq!((y2, m2, d2), (y + 1, 1, 1));
        }
    }
}
