//! Native strength tooling: search throughput, paired duels between engine variants, a
//! coordinate sweep over the evaluation weights, and a duel against the previous release.
//!
//! ```text
//! jungle-bench nps      [--nodes N] [--spec SPEC]
//! jungle-bench duel     --a SPEC --b SPEC [--games N] [--opening-plies K] [--seed S]
//!                       [--workers W] [--quiet] [--json]
//! jungle-bench sweep    [--weights a,b,c] [--games N] ...
//!                       Every weight at two candidate values, each against the defaults.
//! jungle-bench baseline --time MS [--games N] ...   (feature "baseline")
//! jungle-bench help
//! ```
//!
//! A SPEC is a comma-separated list such as `default`, `nodes=5000`, `no-lmr-aggressive`
//! or `w.den_threat=120`. An engine change earns its place only when the 95% interval of
//! its paired duel excludes an even score.
mod duel;
mod nps;
mod player;
mod spec;
mod stats;

#[cfg(feature = "baseline")]
mod baseline;

use duel::DuelOptions;
use jungle_core::{Reason, Tables, Weights};
use player::EnginePlayer;
use spec::Spec;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

const USAGE: &str = "jungle-bench: strength tooling

  nps      [--nodes N] [--spec SPEC]
           Search throughput on fixed positions.
  duel     --a SPEC --b SPEC [--games N] [--opening-plies K] [--seed S] [--workers W]
           [--quiet] [--json]
           Paired games with swapped colours. A SPEC is a comma-separated list such as
           'default', 'nodes=5000' or 'nodes=1000,no-lmr-aggressive,tt=16'.
  sweep    [--weights a,b,c] [--games N] ...
           Every evaluation weight at two candidate values, each in a duel against the
           defaults. Lines ending in a verdict are the ones worth a second look.
  baseline --time MS [--games N] ...
           The current engine against the v2.0.0 engine at equal time per move.
           Needs the 'baseline' feature.
  help     Print this text.";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let options = Options::parse(&args[1..]);
    let code = match args.first().map(String::as_str) {
        Some("nps") => nps_command(&options),
        Some("duel") => duel_command(&options),
        Some("sweep") => sweep_command(&options),
        #[cfg(feature = "baseline")]
        Some("baseline") => baseline_command(&options),
        Some("help") | None => {
            println!("{USAGE}");
            Ok(())
        }
        Some(other) => Err(format!("unknown command {other:?}")),
    };
    if let Err(problem) = code {
        eprintln!("jungle-bench: {problem}\n\n{USAGE}");
        std::process::exit(1);
    }
}

/// Command-line options after the command name: `--key value` or a bare `--flag`.
struct Options {
    values: Vec<(String, String)>,
    flags: Vec<String>,
}
impl Options {
    fn parse(args: &[String]) -> Self {
        let mut options = Self {
            values: Vec::new(),
            flags: Vec::new(),
        };
        let mut index = 0;
        while let Some(arg) = args.get(index) {
            let Some(key) = arg.strip_prefix("--") else {
                options.flags.push(arg.clone());
                index += 1;
                continue;
            };
            match args.get(index + 1).filter(|next| !next.starts_with("--")) {
                Some(value) => {
                    options.values.push((key.to_owned(), value.clone()));
                    index += 2;
                }
                None => {
                    options.flags.push(key.to_owned());
                    index += 1;
                }
            }
        }
        options
    }
    fn value(&self, key: &str) -> Option<&str> {
        self.values
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
    }
    fn number<T: std::str::FromStr>(&self, key: &str, fallback: T) -> Result<T, String> {
        match self.value(key) {
            None => Ok(fallback),
            Some(value) => value
                .parse()
                .map_err(|_| format!("--{key} {value:?} is not a number")),
        }
    }
    fn required(&self, key: &str) -> Result<&str, String> {
        self.value(key)
            .ok_or_else(|| format!("--{key} is required"))
    }
    fn flag(&self, key: &str) -> bool {
        self.flags.iter().any(|flag| flag == key)
    }
}

fn nps_command(options: &Options) -> Result<(), String> {
    let spec = spec::parse(options.value("spec").unwrap_or("default"))?;
    let nodes = options.number("nodes", 1_000_000u32)?;
    nps::report(&spec, nodes);
    Ok(())
}

/// Settings shared by every kind of duel.
fn duel_options(options: &Options) -> Result<DuelOptions, String> {
    let games = options.number("games", 200usize)?;
    if games == 0 || games % 2 != 0 {
        return Err("--games must be an even, non-zero number: every pairing is two games".into());
    }
    let opening_plies = options.number("opening-plies", 6usize)?;
    Ok(DuelOptions {
        pairs: games / 2,
        opening_plies,
        seed: options.number("seed", 1u32)?,
        workers: options.number("workers", 8usize)?.clamp(1, 64),
        max_plies: 1200,
    })
}

fn duel_command(options: &Options) -> Result<(), String> {
    let a_text = options.required("a")?.to_owned();
    let b_text = options.required("b")?.to_owned();
    let a = spec::parse(&a_text)?;
    let b = spec::parse(&b_text)?;
    let report = play_duel(
        options,
        &a_text,
        &b_text,
        &player_factory(a),
        &player_factory(b),
    )?;
    print_report(&report, options);
    Ok(())
}

/// A factory that builds the same engine for every pairing.
fn player_factory(spec: Spec) -> impl Fn() -> Box<dyn player::Player> {
    move || Box::new(EnginePlayer::new(spec.clone()))
}

#[cfg(feature = "baseline")]
fn baseline_command(options: &Options) -> Result<(), String> {
    let time: f64 = options.number("time", 100.0)?;
    if !time.is_finite() || time <= 0.0 {
        return Err("--time must be a positive number of milliseconds".into());
    }
    let current = spec::parse(&format!("time={time}"))?;
    let report = play_duel(
        options,
        &format!("time={time}"),
        &format!("v2.0.0 engine, time={time}"),
        &player_factory(current),
        &|| Box::new(baseline::BaselinePlayer::new(time)),
    )?;
    print_report(&report, options);
    Ok(())
}

/// Tries every weight at two values, each against the defaults.
fn sweep_command(options: &Options) -> Result<(), String> {
    let only: Option<Vec<&str>> = options
        .value("weights")
        .map(|list| list.split(',').map(str::trim).collect());
    let defaults = Weights::default();
    let games = duel_options(options)?.pairs * 2;
    println!(
        "sweep: each candidate against the defaults, {games} games per duel, {} nodes",
        Spec::default().limits.nodes.unwrap_or(0)
    );
    for name in Weights::NAMES {
        if let Some(only) = &only
            && !only.contains(name)
        {
            continue;
        }
        for value in spec::candidates(name, defaults.get(name)) {
            let candidate = Spec {
                weights: vec![((*name).to_owned(), value)],
                ..Spec::default()
            };
            let text = format!("w.{name}={value}");
            let report = play_duel(
                options,
                &text,
                "default",
                &player_factory(candidate),
                &player_factory(Spec::default()),
            )?;
            println!("{}", report.one_line());
        }
    }
    Ok(())
}

/// The outcome of one duel.
struct Report {
    a_name: String,
    b_name: String,
    settings: DuelOptions,
    summary: stats::Summary,
    endings: Vec<(&'static str, usize)>,
    /// The games no seat forfeited. A seat forfeits when it names a move the rules do not
    /// allow, which an engine written for other rules does: that says more about the
    /// rules than about the engines, so these games are summed up on their own.
    on_board: Vec<stats::Outcome>,
    seconds: f64,
}
impl Report {
    /// Whether the 95% interval lies entirely on one side of an even score.
    fn verdict(&self) -> &'static str {
        let (low, high) = self.summary.interval;
        if low > 0.5 {
            "A is better"
        } else if high < 0.5 {
            "A is worse"
        } else {
            "no difference shown"
        }
    }
    /// One line: the two engines and A's result.
    fn one_line(&self) -> String {
        format!(
            "{:<24} vs {:<8} {}   {}",
            self.a_name,
            self.b_name,
            self.summary.line(),
            self.verdict()
        )
    }
}

/// Plays a duel with progress on stderr.
fn play_duel(
    options: &Options,
    a_name: &str,
    b_name: &str,
    make_a: &duel::Factory,
    make_b: &duel::Factory,
) -> Result<Report, String> {
    let settings = duel_options(options)?;
    let tables = Tables::default();
    let done = AtomicUsize::new(0);
    let started = Instant::now();
    let endings: Mutex<BTreeMap<&'static str, usize>> = Mutex::new(BTreeMap::new());
    let on_board = Mutex::new(Vec::new());
    let listener =
        |index: usize, outcomes: [stats::Outcome; 2], reasons: [Option<Reason>; 2], plies: u32| {
            let finished = done.fetch_add(1, Ordering::Relaxed) + 1;
            {
                let mut endings = endings.lock().expect("endings lock");
                let mut on_board = on_board.lock().expect("on-board lock");
                for (outcome, reason) in outcomes.into_iter().zip(reasons) {
                    if let Some(reason) = reason {
                        *endings.entry(reason.as_str()).or_default() += 1;
                    }
                    // A game stopped by the ply cap has no reason, and was played on the board all the same.
                    if !reason.is_some_and(Reason::is_forfeit) {
                        on_board.push(outcome);
                    }
                }
            }
            if !options.flag("quiet") {
                eprintln!(
                    "[{finished}/{}] pair {index}: A as Red {}, as Blue {} ({} plies)",
                    settings.pairs,
                    outcomes[0].describe(),
                    outcomes[1].describe(),
                    plies
                );
            }
        };
    let results = duel::run(make_a, make_b, &settings, &tables, &listener);
    Ok(Report {
        a_name: a_name.to_owned(),
        b_name: b_name.to_owned(),
        settings,
        summary: stats::summarize(&results),
        endings: endings
            .into_inner()
            .expect("endings lock")
            .into_iter()
            .collect(),
        on_board: on_board.into_inner().expect("on-board lock"),
        seconds: started.elapsed().as_secs_f64(),
    })
}

/// Prints a duel report: the engines, the conditions, A's result and how games ended.
fn print_report(report: &Report, options: &Options) {
    let summary = &report.summary;
    let board = stats::summarize_games(&report.on_board);
    println!("A: {}", report.a_name);
    println!("B: {}", report.b_name);
    println!(
        "{} pairings ({} games), {} random opening plies, seed {}, {} workers, {:.1} s",
        report.settings.pairs,
        summary.games,
        report.settings.opening_plies,
        report.settings.seed,
        report.settings.workers,
        report.seconds
    );
    println!("A: {}", summary.line());
    let endings: Vec<String> = report
        .endings
        .iter()
        .map(|(reason, count)| format!("{reason} {count}"))
        .collect();
    println!("endings: {}", endings.join(", "));
    let forfeited = summary.games - board.games;
    if forfeited > 0 {
        println!(
            "on the board only: {} of the {} games, no seat having forfeited; {}",
            board.games, summary.games, board.line()
        );
    }
    println!("verdict: {}", report.verdict());
    if options.flag("json") {
        println!(
            "{{\"a\":{:?},\"b\":{:?},\"games\":{},\"wins\":{},\"draws\":{},\"losses\":{},\"score\":{:.4},\"low95\":{:.4},\"high95\":{:.4},\"elo\":{},\"forfeited\":{},\"onBoardGames\":{},\"onBoardScore\":{:.4},\"onBoardLow95\":{:.4},\"onBoardHigh95\":{:.4}}}",
            report.a_name,
            report.b_name,
            summary.games,
            summary.wins,
            summary.draws,
            summary.losses,
            summary.score,
            summary.interval.0,
            summary.interval.1,
            summary
                .elo
                .map_or("null".to_owned(), |elo| format!("{elo:.1}")),
            forfeited,
            board.games,
            board.score,
            board.interval.0,
            board.interval.1
        );
    }
}
