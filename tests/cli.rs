//! Tests define the contract before the implementation exists (RED first).
//!
//! Every assertion here targets a pure lib function or an observable CLI
//! behavior — no wall-clock dependence: all fixtures use fixed datetimes.

use assert_cmd::Command;
use predicates::prelude::*;

fn cmd() -> Command {
    Command::cargo_bin("signo").expect("signo binary builds")
}

// ── signo now ─────────────────────────────────────────────────────────

#[test]
fn now_epoch_prints_unix_seconds() {
    cmd()
        .args(["now", "--format", "epoch"])
        .assert()
        .success()
        .stdout(predicate::function(|v: &[u8]| {
            std::str::from_utf8(v)
                .unwrap()
                .trim()
                .parse::<i64>()
                .is_ok()
        }));
}

#[test]
fn now_iso_is_rfc3339_utc() {
    cmd()
        .args(["now", "--utc", "--format", "iso"])
        .assert()
        .success()
        .stdout(predicate::str::ends_with("Z\n"));
}

#[test]
fn now_human_prints_zone() {
    cmd()
        .args(["now", "--tz", "UTC"])
        .assert()
        .success()
        .stdout(predicate::str::contains("UTC"));
}

// ── signo epoch ───────────────────────────────────────────────────────

#[test]
fn epoch_of_known_instant() {
    cmd()
        .args(["epoch", "2026-01-01T00:00:00Z"])
        .assert()
        .success()
        .stdout("1767225600\n");
}

#[test]
fn epoch_without_argument_is_now() {
    cmd()
        .args(["epoch"])
        .assert()
        .success()
        .stdout(predicate::function(|v: &[u8]| {
            std::str::from_utf8(v)
                .unwrap()
                .trim()
                .parse::<i64>()
                .is_ok()
        }));
}

#[test]
fn epoch_rejects_garbage() {
    cmd()
        .args(["epoch", "not-a-date"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("not-a-date"));
}

// ── signo diff ────────────────────────────────────────────────────────

#[test]
fn diff_humanizes_the_span() {
    cmd()
        .args(["diff", "2026-01-01T00:00:00Z", "2026-01-02T01:30:00Z"])
        .assert()
        .success()
        .stdout("1d 1h 30m\n");
}

#[test]
fn diff_negative_span_is_signed() {
    cmd()
        .args(["diff", "2026-01-02T00:00:00Z", "2026-01-01T00:00:00Z"])
        .assert()
        .success()
        .stdout("-1d\n");
}

#[test]
fn diff_rejects_from_after_unparseable() {
    cmd()
        .args(["diff", "bogus", "2026-01-02T00:00:00Z"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("bogus"));
}

// ── signo add ─────────────────────────────────────────────────────────

#[test]
fn add_ninety_minutes() {
    cmd()
        .args(["add", "2026-01-01T00:00:00Z", "90m"])
        .assert()
        .success()
        .stdout("2026-01-01T01:30:00Z\n");
}

#[test]
fn add_days_and_hours() {
    cmd()
        .args(["add", "2026-01-01T00:00:00Z", "2d 3h"])
        .assert()
        .success()
        .stdout("2026-01-03T03:00:00Z\n");
}

#[test]
fn add_rejects_bad_duration() {
    cmd()
        .args(["add", "2026-01-01T00:00:00Z", "soonish"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("soonish"));
}

// ── signo in (deadline arithmetic) ────────────────────────────────────

#[test]
fn in_prints_a_future_rfc3339_stamp() {
    cmd()
        .args(["in", "45m", "--tz", "UTC"])
        .assert()
        .success()
        .stdout(predicate::str::ends_with("Z\n"));
}

#[test]
fn in_rejects_bad_duration() {
    cmd().args(["in", "whenever"]).assert().failure();
}

// ── surface ───────────────────────────────────────────────────────────

#[test]
fn help_works() {
    cmd().arg("--help").assert().success();
}

#[test]
fn version_works() {
    cmd().arg("--version").assert().success();
}

// ── review fixes: refuse to guess (D1), leap seconds, calendar units ──

#[test]
fn epoch_refuses_date_only_and_naive_input() {
    for input in ["2026-03-08", "2026-03-08T02:30:00", "2026-01-01 05:00"] {
        cmd()
            .args(["epoch", input])
            .assert()
            .failure()
            .stderr(predicate::str::contains("offset"));
    }
}

#[test]
fn add_refuses_naive_base() {
    cmd()
        .args(["add", "2026-01-01", "1h"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("offset"));
}

#[test]
fn epoch_refuses_leap_second() {
    cmd()
        .args(["epoch", "2016-12-31T23:59:60Z"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("leap second"));
}

#[test]
fn add_refuses_calendar_units_on_instants() {
    for dur in ["1month", "1y", "2 years", "3M"] {
        cmd()
            .args(["add", "2026-01-31T00:00:00Z", dur])
            .assert()
            .failure()
            .stderr(predicate::str::contains("calendar"));
    }
}

#[test]
fn add_accepts_elapsed_units() {
    cmd()
        .args(["add", "2026-01-01T00:00:00Z", "1w 2d 3h 4m 5s"])
        .assert()
        .success()
        .stdout("2026-01-10T03:04:05Z\n");
}

#[test]
fn now_epoch_with_tz_is_numeric() {
    cmd()
        .args(["now", "--tz", "UTC", "--format", "epoch"])
        .assert()
        .success()
        .stdout(predicate::function(|v: &[u8]| {
            std::str::from_utf8(v)
                .unwrap()
                .trim()
                .parse::<i64>()
                .is_ok()
        }));
}

#[test]
fn now_default_prints_local_zone_not_utc() {
    cmd()
        .env("TZ", "America/Argentina/Buenos_Aires")
        .args(["now"])
        .assert()
        .success()
        .stdout(predicate::str::ends_with("-03:00\n"));
}

#[test]
fn now_utc_flag_prints_utc() {
    cmd()
        .env("TZ", "America/Argentina/Buenos_Aires")
        .args(["now", "--utc"])
        .assert()
        .success()
        .stdout(predicate::str::ends_with("UTC\n"));
}
