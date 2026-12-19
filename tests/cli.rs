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
    for date in ["2016-12-31T23:59:60Z", "2026-06-30T23:59:60Z"] {
        cmd()
            .args(["epoch", date])
            .assert()
            .failure()
            .stderr(predicate::str::contains("leap second"));
    }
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
// ── signo resolve ─────────────────────────────────────────────────────

#[cfg(test)]
mod resolve {
    use super::*;
    use serde_json::Value;

    /// Run `signo resolve` and return (exit code, parsed stdout envelope).
    /// Failures keep the envelope; only missing output fails the test.
    fn run(args: &[&str]) -> (i32, Value) {
        let out = cmd().args(args).output().expect("signo runs");
        let stdout = std::str::from_utf8(&out.stdout).expect("utf8 stdout");
        let v: Value = serde_json::from_str(stdout.trim())
            .unwrap_or_else(|e| panic!("stdout is one JSON envelope: {e}; got: {stdout}"));
        (out.status.code().unwrap_or(-1), v)
    }

    fn assert_envelope_shell(v: &Value) {
        let mut keys: Vec<&str> = v
            .as_object()
            .expect("envelope is an object")
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "cli_version",
                "data",
                "envelope_kind",
                "envelope_version",
                "hints",
                "meta",
                "ok",
                "warnings"
            ],
            "envelope keys match the genesis shape exactly"
        );
    }

    #[test]
    fn resolve_unique_envelope_field_for_field() {
        let (code, v) = run(&["resolve", "2026-06-01T12:30:00", "--zone", "Europe/Madrid"]);
        assert_eq!(code, 0);
        assert_envelope_shell(&v);
        assert_eq!(v["ok"], true);
        assert_eq!(v["envelope_kind"], "ok");
        let d = &v["data"];
        assert_eq!(d["verdict"], "unique");
        assert_eq!(d["input"], "2026-06-01T12:30:00");
        assert_eq!(d["instant"], "2026-06-01T10:30:00Z");
        assert_eq!(d["zoned"], "2026-06-01T12:30:00+02:00[!Europe/Madrid]");
        assert_eq!(d["epoch"], 1780309800i64);
        assert_eq!(d["tzdb_version"], signo::tzdb_version());
        assert!(!d["tzdb_version"].as_str().unwrap().is_empty());
    }

    #[test]
    fn resolve_policy_defaults_to_reject_and_is_echoed() {
        let (code, v) = run(&["resolve", "2026-06-01T12:30:00", "--zone", "Europe/Madrid"]);
        assert_eq!(code, 0);
        assert_eq!(v["data"]["policy"], "reject");

        let (_, v) = run(&[
            "resolve",
            "2026-06-01T12:30:00",
            "--zone",
            "Europe/Madrid",
            "--policy",
            "reject",
        ]);
        assert_eq!(v["data"]["policy"], "reject");
    }

    #[test]
    fn resolve_exit_contract_zero_iff_unique() {
        let (code, v) = run(&["resolve", "2026-06-01T12:30:00", "--zone", "Europe/Madrid"]);
        assert_eq!(code, 0);
        assert_eq!(v["data"]["verdict"], "unique");
        assert_eq!(v["ok"], true);

        // Scaffolding for the failure path: any non-unique verdict exits
        // non-zero with an error envelope that still carries tzdb_version.
        let (code, v) = run(&["resolve", "2026-06-01T12:30:00", "--zone", "Europe/Mars"]);
        assert_ne!(code, 0);
        assert_envelope_shell(&v);
        assert_eq!(v["ok"], false);
        assert_eq!(v["envelope_kind"], "error");
        assert_eq!(v["data"]["verdict"], "error");
        assert_eq!(v["data"]["input"], "2026-06-01T12:30:00");
        assert!(v["data"]["error"].as_str().unwrap().contains("Europe/Mars"));
        assert_eq!(v["data"]["tzdb_version"], signo::tzdb_version());
    }

    /// charly-3df: fold under `reject` → `ambiguous` with both fold
    /// candidates as RFC 3339 instants, exit non-zero, ok:false.
    #[test]
    fn resolve_fold_reject_lists_both_candidates() {
        let (code, v) = run(&[
            "resolve",
            "2026-11-01T01:30:00",
            "--zone",
            "America/New_York",
        ]);
        assert_ne!(code, 0);
        assert_envelope_shell(&v);
        assert_eq!(v["ok"], false);
        assert_eq!(v["envelope_kind"], "error");
        let d = &v["data"];
        assert_eq!(d["verdict"], "ambiguous");
        assert_eq!(d["input"], "2026-11-01T01:30:00");
        assert_eq!(d["policy"], "reject");
        assert_eq!(d["tzdb_version"], signo::tzdb_version());
        let cands = d["candidates"].as_array().unwrap();
        assert_eq!(cands.len(), 2);
        assert_eq!(cands[0], "2026-11-01T05:30:00Z"); // EDT interpretation
        assert_eq!(cands[1], "2026-11-01T06:30:00Z"); // EST interpretation
        assert_eq!(d["candidate_epochs"][0], 1793511000i64);
        assert_eq!(d["candidate_epochs"][1], 1793514600i64);
        assert!(d["error"].as_str().unwrap().contains("occurs twice"));
    }

    /// charly-3df: gap under `reject` → `nonexistent` with both gap
    /// interpretations, exit non-zero.
    #[test]
    fn resolve_gap_reject_lists_both_interpretations() {
        let (code, v) = run(&[
            "resolve",
            "2026-03-08T02:30:00",
            "--zone",
            "America/New_York",
        ]);
        assert_ne!(code, 0);
        assert_eq!(v["ok"], false);
        assert_eq!(v["envelope_kind"], "error");
        let d = &v["data"];
        assert_eq!(d["verdict"], "nonexistent");
        assert_eq!(d["input"], "2026-03-08T02:30:00");
        let cands = d["candidates"].as_array().unwrap();
        assert_eq!(cands.len(), 2);
        assert_eq!(cands[0], "2026-03-08T06:30:00Z"); // post-transition (EDT)
        assert_eq!(cands[1], "2026-03-08T07:30:00Z"); // pre-gap offset (EST)
        assert_eq!(d["candidate_epochs"][0], 1772951400i64);
        assert_eq!(d["candidate_epochs"][1], 1772955000i64);
        assert!(d["error"].as_str().unwrap().contains("does not exist"));
    }

    /// charly-3df (CLAR-001): `earlier`/`later` pick a candidate into
    /// `data.instant`, but the verdict tracks the FIBER (`ambiguous`) and
    /// the exit stays non-zero — the ambiguity is surfaced, never hidden.
    #[test]
    fn resolve_earlier_and_later_pick_a_side() {
        for (policy, instant, epoch) in [
            ("earlier", "2026-11-01T05:30:00Z", 1793511000i64),
            ("later", "2026-11-01T06:30:00Z", 1793514600i64),
        ] {
            let (code, v) = run(&[
                "resolve",
                "2026-11-01T01:30:00",
                "--zone",
                "America/New_York",
                "--policy",
                policy,
            ]);
            assert_ne!(code, 0, "{policy}");
            assert_eq!(v["ok"], false, "{policy}");
            assert_eq!(v["envelope_kind"], "error", "{policy}");
            let d = &v["data"];
            assert_eq!(d["verdict"], "ambiguous", "{policy}");
            assert_eq!(d["instant"], instant, "{policy}");
            assert_eq!(d["epoch"], epoch, "{policy}");
            assert_eq!(d["candidates"].as_array().unwrap().len(), 2, "{policy}");
        }
    }

    /// charly-3df: `compatible` on a fold → first occurrence (RFC 5545),
    /// still surfaced as `ambiguous` with non-zero exit.
    #[test]
    fn resolve_fold_compatible_picks_first_occurrence() {
        let (code, v) = run(&[
            "resolve",
            "2026-11-01T01:30:00",
            "--zone",
            "America/New_York",
            "--policy",
            "compatible",
        ]);
        assert_ne!(code, 0);
        assert_eq!(v["data"]["verdict"], "ambiguous");
        assert_eq!(v["data"]["instant"], "2026-11-01T05:30:00Z");
        assert_eq!(v["data"]["epoch"], 1793511000i64);
    }

    /// charly-3df (L6): `compatible` on a gap → the pre-gap offset; the
    /// skipped 02:30 EST-side interpretation is 2007-03-11T07:30:00Z
    /// (03:30 EDT, UTC−4 after the jump). Verdict stays `nonexistent`,
    /// exit non-zero.
    #[test]
    fn resolve_gap_compatible_uses_pre_gap_offset() {
        let (code, v) = run(&[
            "resolve",
            "2007-03-11T02:30:00",
            "--zone",
            "America/New_York",
            "--policy",
            "compatible",
        ]);
        assert_ne!(code, 0);
        assert_eq!(v["data"]["verdict"], "nonexistent");
        assert_eq!(v["data"]["instant"], "2007-03-11T07:30:00Z");
        assert_eq!(v["data"]["epoch"], 1173598200i64);
    }

    /// charly-3df (L15): `:60` is refused on the resolve path, not
    /// silently accepted as a leap-naive second.
    #[test]
    fn resolve_refuses_leap_second() {
        let (code, v) = run(&["resolve", "2026-06-30T23:59:60", "--zone", "UTC"]);
        assert_ne!(code, 0);
        assert_eq!(v["ok"], false);
        assert_eq!(v["data"]["verdict"], "error");
        assert!(v["data"]["error"].as_str().unwrap().contains("leap second"));
        assert_eq!(v["data"]["input"], "2026-06-30T23:59:60");
        assert_eq!(v["data"]["tzdb_version"], signo::tzdb_version());
    }

    /// charly-3df (D1): date-only input is refused naming the missing
    /// --zone/--policy context, not with the generic datetime message.
    #[test]
    fn resolve_refuses_date_only_naming_zone_and_policy() {
        let (code, v) = run(&["resolve", "2026-11-01", "--zone", "America/New_York"]);
        assert_ne!(code, 0);
        assert_eq!(v["data"]["verdict"], "error");
        let err = v["data"]["error"].as_str().unwrap();
        assert!(err.contains("--zone"), "{err}");
        assert!(err.contains("--policy"), "{err}");
        assert!(
            !err.contains("use RFC 3339"),
            "generic message leaked: {err}"
        );
    }

    /// charly-3df (D1): a Z-suffixed instant is not a wall time; refused.
    #[test]
    fn resolve_refuses_offset_bearing_instead_of_wall_time() {
        for input in ["2026-11-01T01:30:00Z", "2026-11-01T01:30:00+01:00"] {
            let (code, v) = run(&["resolve", input, "--zone", "America/New_York"]);
            assert_ne!(code, 0, "{input}");
            assert_eq!(v["data"]["verdict"], "error", "{input}");
            let err = v["data"]["error"].as_str().unwrap();
            assert!(err.contains("--zone"), "{input}: {err}");
            assert_eq!(v["data"]["input"], input);
        }
    }

    /// charly-3df (L11): an offset-only RFC 9557 suffix is refused — an
    /// offset is not a zone; the zone comes from --zone.
    #[test]
    fn resolve_refuses_offset_only_zone_suffix() {
        let (code, v) = run(&[
            "resolve",
            "2026-06-01T12:30:00[+01:00]",
            "--zone",
            "Europe/Madrid",
        ]);
        assert_ne!(code, 0);
        assert_eq!(v["data"]["verdict"], "error");
        let err = v["data"]["error"].as_str().unwrap();
        assert!(err.contains("[+01:00]"), "{err}");
        assert!(err.contains("--zone"), "{err}");
    }

    /// charly-3df: unknown zone keeps echoing the offending input.
    #[test]
    fn resolve_unknown_zone_echoes_input() {
        let (code, v) = run(&["resolve", "2026-06-01T12:30:00", "--zone", "Europe/Mars"]);
        assert_ne!(code, 0);
        assert_eq!(v["data"]["verdict"], "error");
        assert!(v["data"]["error"].as_str().unwrap().contains("Europe/Mars"));
        assert_eq!(v["data"]["input"], "2026-06-01T12:30:00");
    }

    /// charly-3df (genesis-r13): the contract is total — `ok` iff
    /// `verdict == "unique"` and `envelope_kind` agrees, on every path.
    #[test]
    fn resolve_ok_iff_unique_across_all_paths() {
        let cases: [&[&str]; 9] = [
            &["resolve", "2026-06-01T12:30:00", "--zone", "Europe/Madrid"],
            &[
                "resolve",
                "2026-11-01T01:30:00",
                "--zone",
                "America/New_York",
            ],
            &[
                "resolve",
                "2026-11-01T01:30:00",
                "--zone",
                "America/New_York",
                "--policy",
                "compatible",
            ],
            &[
                "resolve",
                "2026-03-08T02:30:00",
                "--zone",
                "America/New_York",
            ],
            &["resolve", "2026-06-30T23:59:60", "--zone", "UTC"],
            &["resolve", "2026-11-01", "--zone", "America/New_York"],
            &[
                "resolve",
                "2026-06-01T12:30:00[+01:00]",
                "--zone",
                "Europe/Madrid",
            ],
            &["resolve", "2026-06-01T12:30:00", "--zone", "Europe/Mars"],
            &[
                "resolve",
                "2007-03-11T02:30:00",
                "--zone",
                "America/New_York",
                "--policy",
                "compatible",
            ],
        ];
        for args in cases {
            let (code, v) = run(args);
            let d = &v["data"];
            let unique = d["verdict"] == "unique";
            assert_eq!(v["ok"].as_bool().unwrap(), unique, "{args:?}");
            assert_eq!(
                v["envelope_kind"],
                if unique { "ok" } else { "error" },
                "{args:?}"
            );
            assert_eq!((code == 0), unique, "{args:?}");
            assert_eq!(
                d["tzdb_version"].as_str().unwrap(),
                signo::tzdb_version(),
                "{args:?}"
            );
            assert!(d["input"].as_str().is_some(), "{args:?}");
            assert!(d["policy"].as_str().is_some(), "{args:?}");
        }
    }

    /// charly-3df: the README refusal table documents the implemented
    /// resolve rows (README-presence assertion).
    #[test]
    fn readme_documents_resolve_refusal_rows() {
        let readme = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md"))
            .expect("README.md exists next to the crate");
        for needle in [
            "`--policy earlier` / `later` / `compatible`",
            "Date-only",
            "Leap second (`:60`)",
            "`[+01:00]`",
            "Unknown IANA zone",
            "reject",
        ] {
            assert!(readme.contains(needle), "README missing row/term: {needle}");
        }
    }

    // ── charly-4bx: named IANA zones everywhere (L11) ────────────────────

    /// Signed numeric offset forms are not zones; every form is refused with
    /// an error that names the offending input.
    #[test]
    fn resolve_refuses_signed_offset_zone_forms() {
        for zone in ["+01:00", "-05:00", "+0100", "-0500"] {
            // `=` form: `-05:00` would otherwise parse as a flag.
            let (code, v) = run(&["resolve", "2026-06-01T12:30:00", &format!("--zone={zone}")]);
            assert_ne!(code, 0, "zone `{zone}` must be refused");
            assert_eq!(v["data"]["verdict"], "error", "zone `{zone}`");
            let err = v["data"]["error"].as_str().unwrap();
            assert!(err.contains(zone), "`{err}` must echo `{zone}`");
            assert!(
                err.to_lowercase().contains("offset"),
                "`{err}` must name the offset-only refusal"
            );
        }
    }

    /// The sub-minute refusal is instant-dependent, so the resolve path must
    /// apply it to its resolved candidate: an LMT-era wall time (pre-1883 New
    /// York, offset ≈ −4:56) is refused, not silently resolved.
    #[test]
    fn resolve_refuses_sub_minute_offset_from_lmt_zone() {
        let (code, v) = run(&[
            "resolve",
            "1883-06-01T12:00:00",
            "--zone",
            "America/New_York",
        ]);
        assert_ne!(code, 0);
        assert_eq!(v["data"]["verdict"], "error");
        let err = v["data"]["error"].as_str().unwrap();
        assert!(err.contains("sub-minute"), "{err}");
        assert!(err.contains("America/New_York"), "{err}");
    }

    /// Zone-taking flags on other subcommands go through the same refusal:
    /// `now --tz +01:00` is an offset, not a zone.
    #[test]
    fn now_refuses_offset_only_tz() {
        cmd()
            .args(["now", "--tz", "+01:00", "--format", "iso"])
            .assert()
            .failure()
            .code(2)
            .stderr(predicate::str::contains("+01:00"))
            .stderr(predicate::str::contains("offset"));
    }

    /// Positive controls: named zones keep working on every zone path.
    #[test]
    fn named_zones_still_accepted_everywhere() {
        let (code, v) = run(&["resolve", "2026-06-01T12:30:00", "--zone", "Europe/Madrid"]);
        assert_eq!(code, 0);
        assert_eq!(v["data"]["verdict"], "unique");
        cmd()
            .args(["now", "--tz", "Asia/Tokyo", "--format", "iso"])
            .assert()
            .success()
            .stdout(predicate::str::contains("+09:00"));
    }

    /// charly-4bx: README Conventions states the L11 named-zone law.
    #[test]
    fn readme_documents_named_zone_law() {
        let readme = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md"))
            .expect("README.md exists next to the crate");
        for needle in ["named IANA zone", "sub-minute"] {
            assert!(readme.contains(needle), "README missing: {needle}");
        }
    }

    /// charly-sr4: README Conventions states the L15 timescale law.
    #[test]
    fn readme_documents_timescale_law() {
        let readme = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md"))
            .expect("README.md exists next to the crate");
        for needle in ["The timescale is UTC", "approximate elapsed seconds", ":60"] {
            assert!(readme.contains(needle), "README missing: {needle}");
        }
        // Help strings carry the one-line timescale declaration.
        for args in [
            vec!["--help"],
            vec!["epoch", "--help"],
            vec!["add", "--help"],
        ] {
            let out = cmd().args(&args).output().unwrap();
            let text = String::from_utf8(out.stdout).unwrap();
            assert!(
                text.contains("UTC") && text.contains("POSIX-approximate") && text.contains(":60"),
                "{:?} missing timescale declaration",
                args
            );
        }
    }

    #[test]
    fn resolve_accepts_wall_time_grammar() {
        // With and without seconds.
        for input in ["2026-06-01T12:30", "2026-06-01T12:30:00"] {
            let (code, v) = run(&["resolve", input, "--zone", "Europe/Madrid"]);
            assert_eq!(code, 0, "input `{input}` resolves uniquely");
            assert_eq!(v["data"]["verdict"], "unique");
            assert_eq!(v["data"]["input"], input);
        }
    }
}

// ── charly-6sv: out-of-range arithmetic fails loud (L14) ─────────────
//
// Rationale: epoch values beyond the i64/chrono bounds and duration
// addition that overflows are typed range errors echoing the input —
// never a panic, wrap, silent saturation, or a mislabel as an
// unrecognized datetime.

#[test]
fn epoch_overflow_is_a_range_error_echoing_input() {
    cmd()
        .args(["epoch", "99999999999999999999"])
        .assert()
        .failure()
        .code(2)
        .stderr(predicate::str::contains("99999999999999999999"))
        .stderr(predicate::str::contains("out of the representable"))
        // The mislabel this fixes: the unrecognized-datetime Display
        // recommends "epoch seconds", useless for an out-of-range value.
        .stderr(predicate::str::contains("unrecognized datetime").not());
}

#[test]
fn epoch_extreme_representable_values_still_work() {
    cmd().args(["epoch", "0"]).assert().success().stdout("0\n");
    // clap consumes a leading `-` as a flag; `--` escapes it.
    cmd()
        .args(["epoch", "--", "-1"])
        .assert()
        .success()
        .stdout("-1\n");
    let min = chrono::DateTime::<chrono::Utc>::MIN_UTC
        .timestamp()
        .to_string();
    cmd()
        .args(["epoch", "--", &min])
        .assert()
        .success()
        .stdout(format!("{min}\n"));
}

#[test]
fn add_overflow_is_a_typed_range_error() {
    // Fits u64 (so humantime parses it) but exceeds chrono's range.
    let secs = "9223372036854775807s";
    cmd()
        .args(["add", "2026-01-01T00:00:00Z", secs])
        .assert()
        .failure()
        .code(2)
        .stderr(predicate::str::contains("9223372036854775807"))
        .stderr(predicate::str::contains("out of the representable"))
        .stderr(predicate::str::contains("unrecognized duration").not());
}

#[test]
fn readme_documents_range_error_row() {
    let readme = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md"))
        .expect("README.md exists next to the crate");
    for needle in ["Out-of-range value", "range error", "charly-6sv"] {
        assert!(readme.contains(needle), "README missing: {needle}");
    }
}
