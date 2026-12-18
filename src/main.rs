//! signo — the time management CLI of the charly-vibes fleet.
//!
//! Thin clap layer over the pure `signo` lib: parse, compute, print.
//! Usage errors exit 2 with the offending input on stderr; everything
//! successful goes to stdout as a single line.

use clap::{Parser, Subcommand, ValueEnum};
use signo::{
    add_duration, format_in_zone, human_in_zone, humanize, parse_datetime, parse_duration, to_iso,
};

#[derive(Parser)]
#[command(
    name = "signo",
    version,
    about = "Time management — timestamps, durations, and time-zone arithmetic",
    long_about = None,
    after_help = "Hurry, before it's too late."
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
    /// Unix epoch seconds — of now, or of a given datetime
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
    /// Add a duration to a datetime, RFC 3339 out (UTC)
    Add {
        /// Base datetime
        datetime: String,
        /// humantime span: 90m, 2d 3h, 1h 30m 10s
        duration: String,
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

fn unwrap_option_or_die<T>(r: Option<T>, err: signo::SignoError) -> T {
    match r {
        Some(v) => v,
        None => die(err),
    }
}

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::Now { utc, tz, format } => {
            let instant = if utc || tz.is_some() {
                signo::now_utc()
            } else {
                chrono::Local::now().with_timezone(&chrono::Utc)
            };
            let out = match tz.as_deref() {
                Some(zone) => match format {
                    Format::Human => human_in_zone(&instant, zone),
                    Format::Iso | Format::Epoch => format_in_zone(&instant, zone),
                },
                None => match format {
                    Format::Human => Ok(instant.format("%Y-%m-%d %H:%M:%S %Z").to_string()),
                    Format::Iso => Ok(to_iso(&instant)),
                    Format::Epoch => Ok(instant.timestamp().to_string()),
                },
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
            let next = unwrap_option_or_die(
                add_duration(dt, d),
                signo::SignoError::UnrecognizedDuration(duration),
            );
            println!("{}", to_iso(&next));
        }
        Commands::In { duration, tz } => {
            let d = unwrap_or_die(parse_duration(&duration));
            let deadline = unwrap_option_or_die(
                add_duration(signo::now_utc(), d),
                signo::SignoError::UnrecognizedDuration(duration),
            );
            let out = match tz.as_deref() {
                Some(zone) => format_in_zone(&deadline, zone),
                None => Ok(to_iso(&deadline)),
            };
            println!("{}", unwrap_or_die(out));
        }
    }
}
