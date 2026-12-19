//! signo — the time management CLI of the charly-vibes fleet.
//!
//! Thin clap layer over the pure `signo` lib: parse, compute, print.
//! `resolve` refuses RFC 9557-style suffixes (the zone comes solely from
//! --zone; an offset-bearing wall time is not a wall time) and maps the
//! resolve path's `UnrecognizedDatetime` to the D1 refusal naming
//! --zone/--policy (charly-3df).
//! Usage errors exit 2 with the offending input on stderr; everything
//! successful goes to stdout as a single line — `resolve` speaks the fleet
//! genesis envelope ({ok, envelope_version, cli_version, envelope_kind,
//! data, warnings, hints, meta}) with `ok ⇔ verdict == "unique"` and exit
//! 0 only on the unique verdict (genesis-r13).
//!
//! Rationale: `resolve` is a thin surface over the conformance-verified
//! library resolve map; the envelope is serialized by hand because serde
//! is a dev-dependency only, keeping the runtime dependency set untouched
//! (charly-wxo). Out-of-range epoch values and duration-overflow errors go
//! through the typed `RangeOverflow` and exit 2 echoing the input, so the
//! CLI never mislabels a range failure as unrecognized input (L14 —
//! charly-6sv).

use chrono::TimeZone;
use clap::{Parser, Subcommand, ValueEnum};
use signo::{
    add_duration, format_in_zone, human_in_zone, humanize, parse_datetime, parse_duration, to_iso,
};

#[derive(Parser)]
#[command(
    name = "signo",
    version,
    about = "Timescale: UTC; epoch seconds POSIX-approximate; leap seconds (:60) refused. \
             Subcommands manage timestamps, durations, and zone arithmetic",
    long_about = "signo — time management: timestamps, durations, time-zone arithmetic.\n\
                  Timescale: UTC. Epoch seconds are POSIX-approximate; leap seconds (:60) are refused."
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Current time, human-readable by default
    Now {
        /// Print in UTC instead of the machine's local zone
        #[arg(long)]
        utc: bool,
        /// Render in this IANA zone (e.g. Europe/Madrid), overrides --utc
        #[arg(long)]
        tz: Option<String>,
        /// Output format
        #[arg(long, value_enum, default_value = "human")]
        format: Format,
    },
    /// Unix epoch seconds — of now, or of a given datetime.
    /// Timescale: UTC; epoch seconds are POSIX-approximate; :60 refused.
    Epoch {
        /// RFC 3339, YYYY-MM-DD, epoch seconds, or `now` (default)
        datetime: Option<String>,
    },
    /// Humanized span between two datetimes
    Diff {
        /// Earlier reference (sign flips when from > to)
        from: String,
        /// Later reference
        to: String,
    },
    /// Add a duration to a datetime, RFC 3339 out (UTC).
    /// Timescale: UTC; epoch seconds are POSIX-approximate; :60 refused.
    Add {
        /// Base datetime
        datetime: String,
        /// humantime span: 90m, 2d 3h, 1h 30m 10s
        duration: String,
    },
    /// Resolve a local wall time in an IANA zone (genesis envelope out)
    Resolve {
        /// Wall time: YYYY-MM-DDTHH:MM[:SS]
        wall_time: String,
        /// IANA zone the wall time lives in
        #[arg(long)]
        zone: String,
        /// Disambiguation policy (Temporal vocabulary; `reject` is signo's
        /// deliberate deviation from Temporal's `compatible` default)
        #[arg(long, value_enum, default_value_t = ResolvePolicy::Reject)]
        policy: ResolvePolicy,
    },
    /// The timestamp `duration` from now — deadlines, made visible
    In {
        /// humantime span from now
        duration: String,
        /// Render in this IANA zone (default UTC)
        #[arg(long)]
        tz: Option<String>,
    },
}

#[derive(ValueEnum, Clone, Copy)]
enum Format {
    /// Date, time, zone name
    Human,
    /// RFC 3339 (UTC, Z suffix)
    Iso,
    /// Unix epoch seconds
    Epoch,
}

/// Resolve-side policy vocabulary; mirrors `signo::Policy` as a `ValueEnum`.
#[derive(ValueEnum, Clone, Copy)]
enum ResolvePolicy {
    /// Refuse to guess when the wall time is not unique (default)
    Reject,
    /// Fold: first occurrence; gap: interpretation after the jump
    Earlier,
    /// Fold: second occurrence; gap: interpretation before the jump
    Later,
    /// RFC 5545: fold → first occurrence; gap → offset before the gap
    Compatible,
}

impl ResolvePolicy {
    fn name(self) -> &'static str {
        match self {
            Self::Reject => "reject",
            Self::Earlier => "earlier",
            Self::Later => "later",
            Self::Compatible => "compatible",
        }
    }

    fn signo_policy(self) -> signo::Policy {
        match self {
            Self::Reject => signo::Policy::Reject,
            Self::Earlier => signo::Policy::Earlier,
            Self::Later => signo::Policy::Later,
            Self::Compatible => signo::Policy::Compatible,
        }
    }
}

/// JSON string literal with minimal escaping — the envelope data is
/// programmer-controlled plus echoed user input, which may carry quotes.
fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Emit one genesis envelope and exit with the resolve exit contract:
/// exit 0 only for `ok` (verdict `unique`), else 2. The envelope shape is
/// total — every resolve result carries the same top-level keys and
/// `data.tzdb_version`, success or failure (genesis-r13).
fn emit_resolve_envelope(unique: bool, data_fields: &str) -> ! {
    let kind = if unique { "ok" } else { "error" };
    let version = json_str(env!("CARGO_PKG_VERSION"));
    println!(
        r#"{{"ok":{ok},"envelope_version":{version},"cli_version":{version},"envelope_kind":"{kind}","data":{{{data}}},"warnings":[],"hints":[],"meta":{{"duration_ms":0,"tx":null,"request_id":null}}}}"#,
        ok = unique,
        kind = kind,
        data = data_fields,
    );
    if unique {
        std::process::exit(0);
    } else {
        std::process::exit(2);
    }
}

/// Shared data fields on every resolve envelope: echoed input, the policy
/// asked for, and the tzdb version — present on success AND failure.
fn resolve_common_fields(input: &str, policy: ResolvePolicy) -> String {
    format!(
        r#""input":{},"policy":{},"tzdb_version":{}"#,
        json_str(input),
        json_str(policy.name()),
        json_str(signo::tzdb_version())
    )
}

/// Unique-resolution envelope: the chosen instant, its Unix epoch seconds
/// (one-step wall→epoch: agents must not hand-bridge `instant` to `epoch`),
/// and its RFC 9557 zoned form. Reached directly on a unique fiber, or
/// after a non-`reject` policy picked a side — the exit contract stays
/// `ok ⇔ unique`.
fn emit_unique(instant: chrono::DateTime<chrono::Utc>, zone: &str, common: &str) -> ! {
    let tz: chrono_tz::Tz = zone.parse().expect("zone already validated by resolve");
    let local = tz.from_utc_datetime(&instant.naive_utc());
    let fields = format!(
        "{common},\"verdict\":\"unique\",\"instant\":{},\"zoned\":{},\"epoch\":{}",
        json_str(&signo::to_iso(&instant)),
        json_str(&signo::to_rfc9557(&local)),
        instant.timestamp(),
    );
    emit_resolve_envelope(true, &fields)
}

/// Non-unique fiber envelope (CLAR-001): the verdict names the fiber, the
/// two candidates are always listed, and `instant` is present only when a
/// selecting policy picked a side. Always ok:false, exit ≠ 0.
fn emit_fiber_verdict(
    verdict: &str,
    why: &str,
    earlier: chrono::DateTime<chrono::Utc>,
    later: chrono::DateTime<chrono::Utc>,
    chosen: Result<chrono::DateTime<chrono::Utc>, signo::SignoError>,
    zone: &str,
    common: &str,
) -> ! {
    let instant = if let Ok(t) = chosen {
        let tz: chrono_tz::Tz = zone.parse().expect("zone already validated by resolve");
        let local = tz.from_utc_datetime(&t.naive_utc());
        format!(
            r#","instant":{},"zoned":{},"epoch":{}"#,
            json_str(&signo::to_iso(&t)),
            json_str(&signo::to_rfc9557(&local)),
            t.timestamp(),
        )
    } else {
        String::new()
    };
    let fields = format!(
        r#"{common},"verdict":"{verdict}"{instant},"candidates":[{},{}],"candidate_epochs":[{},{}],"error":{}"#,
        json_str(&signo::to_iso(&earlier)),
        json_str(&signo::to_iso(&later)),
        earlier.timestamp(),
        later.timestamp(),
        json_str(why),
    );
    emit_resolve_envelope(false, &fields)
}

/// Error envelope with a bespoke message (D1 refusals, suffix refusal).
fn refuse(common: &str, msg: String) -> ! {
    let fields = format!(
        "{common},\"verdict\":\"error\",\"error\":{}",
        json_str(&msg)
    );
    emit_resolve_envelope(false, &fields)
}

/// The `signo resolve` pipeline: refuse suffixes → parse → resolve → apply
/// → emit (charly-3df, CLAR-001). The verdict tracks the FIBER, never the
/// selection: 1 instant → `unique` (exit 0), 2 → `ambiguous`,
/// 0 → `nonexistent` (both non-zero, ok:false). On a non-unique fiber a
/// selecting policy (`earlier`/`later`/`compatible`) sets `data.instant`
/// to the chosen candidate, but the verdict and non-zero exit surface the
/// ambiguity — it is never hidden. `reject` lists both candidates instead.
fn resolve_cmd(wall_time: &str, zone: &str, policy: ResolvePolicy) -> ! {
    let common = resolve_common_fields(wall_time, policy);

    // RFC 9557-style suffixes are refused on the resolve path: the zone
    // comes solely from --zone (offset-only `[+01:00]` cannot name a zone;
    // a named suffix that disagrees with --zone is a critical mismatch,
    // RFC 9557 §3.4, and is rejected rather than resolved).
    if let Some(open) = wall_time.find('[')
        && wall_time.ends_with(']')
    {
        let suffix = &wall_time[open..];
        let inner = &wall_time[open + 1..wall_time.len() - 1];
        let msg = if inner.parse::<chrono_tz::Tz>().is_err() {
            format!(
                "`{wall_time}` carries an offset-only zone suffix `{suffix}` — an offset \
                 is not a zone; pass an IANA name with --zone"
            )
        } else {
            format!(
                "`{wall_time}` carries a zone suffix `{suffix}`, but the zone comes \
                 from --zone; a disagreement would be a critical mismatch (RFC 9557 \
                 §3.4), so suffixes are rejected on the resolve path"
            )
        };
        refuse(&common, msg);
    }

    match signo::resolve(wall_time, zone) {
        Ok(signo::Resolution::Unique(instant)) => emit_unique(instant, zone, &common),
        Ok(resolution @ signo::Resolution::Ambiguous { earlier, later }) => {
            let verdict = "ambiguous";
            let why = format!(
                "`{wall_time}` occurs twice in `{zone}` (clock fold); \
                 refusing to guess — pass --policy earlier|later|compatible"
            );
            let chosen = signo::apply(policy.signo_policy(), &resolution);
            emit_fiber_verdict(verdict, &why, earlier, later, chosen, zone, &common)
        }
        Ok(resolution @ signo::Resolution::Nonexistent { earlier, later }) => {
            let verdict = "nonexistent";
            let why = format!(
                "`{wall_time}` does not exist in `{zone}` (clock gap); \
                 refusing to guess — pass --policy earlier|later|compatible"
            );
            let chosen = signo::apply(policy.signo_policy(), &resolution);
            emit_fiber_verdict(verdict, &why, earlier, later, chosen, zone, &common)
        }
        // parse_plain_datetime never emits MissingOffset; date-only and
        // offset-bearing/Z-suffixed input surface as UnrecognizedDatetime,
        // which the resolve path maps to the D1 refusal naming what is
        // missing instead of the generic datetime Display (design D1).
        Err(signo::SignoError::UnrecognizedDatetime(s)) => refuse(
            &common,
            format!(
                "`{s}` is not a plain wall time (YYYY-MM-DDTHH:MM[:SS]) — resolve needs a \
                 wall time, --zone and --policy; date-only input lacks a time, and \
                 instants carrying Z or an offset are not wall times"
            ),
        ),
        Err(e) => refuse(&common, e.to_string()),
    }
}

fn die(err: signo::SignoError) -> ! {
    eprintln!("{err}");
    std::process::exit(2);
}

/// `unwrap_or_else` can't take a diverging fn directly — route through a
/// match so `!` coerces at the arm.
fn unwrap_or_die<T>(r: Result<T, signo::SignoError>) -> T {
    match r {
        Ok(v) => v,
        Err(e) => die(e),
    }
}

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::Now { utc, tz, format } => {
            let instant = signo::now_utc();
            let out = match (format, tz.as_deref()) {
                (Format::Epoch, _) => Ok(instant.timestamp().to_string()),
                (Format::Iso, Some(zone)) => format_in_zone(&instant, zone),
                (Format::Iso, None) => Ok(to_iso(&instant)),
                (Format::Human, Some(zone)) => human_in_zone(&instant, zone),
                (Format::Human, None) if utc => {
                    Ok(instant.format("%Y-%m-%d %H:%M:%S %Z").to_string())
                }
                // Default: the machine's local zone, labelled as such.
                (Format::Human, None) => Ok(chrono::Local::now()
                    .format("%Y-%m-%d %H:%M:%S %Z")
                    .to_string()),
            };
            println!("{}", unwrap_or_die(out));
        }
        Commands::Epoch { datetime } => {
            let instant = match datetime {
                Some(s) => unwrap_or_die(parse_datetime(&s)),
                None => signo::now_utc(),
            };
            println!("{}", instant.timestamp());
        }
        Commands::Diff { from, to } => {
            let from = unwrap_or_die(parse_datetime(&from));
            let to = unwrap_or_die(parse_datetime(&to));
            println!("{}", humanize(to - from));
        }
        Commands::Add { datetime, duration } => {
            let dt = unwrap_or_die(parse_datetime(&datetime));
            let d = unwrap_or_die(parse_duration(&duration));
            let next = unwrap_or_die(add_duration(dt, d));
            println!("{}", to_iso(&next));
        }
        Commands::Resolve {
            wall_time,
            zone,
            policy,
        } => resolve_cmd(&wall_time, &zone, policy),
        Commands::In { duration, tz } => {
            let d = unwrap_or_die(parse_duration(&duration));
            let deadline = unwrap_or_die(add_duration(signo::now_utc(), d));
            let out = match tz.as_deref() {
                Some(zone) => format_in_zone(&deadline, zone),
                None => Ok(to_iso(&deadline)),
            };
            println!("{}", unwrap_or_die(out));
        }
    }
}
