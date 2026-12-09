//! Engine specifications on the command line, such as `default` or `nodes=5000,no-lmr`.
//!
//! A specification is a comma-separated list. `nodes`, `depth`, `time`, `tt` and `seed`
//! take a number. Each search feature is switched on by its bare name or `name=1`, and
//! off by `no-name` or `name=0`. `w.name=value` overrides one evaluation weight.
//! `default` is the Arena's budget with default features and weights.
use jungle_core::{Limits, SearchConfig, Weights};

/// Everything a duel needs to build one engine.
#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    pub limits: Limits,
    pub config: SearchConfig,
    /// Evaluation weights that differ from the defaults.
    pub weights: Vec<(String, f64)>,
    /// Transposition table size as a power of two.
    pub tt_bits: u32,
    pub seed: u32,
}
impl Default for Spec {
    fn default() -> Self {
        Self {
            limits: Limits {
                // The Arena's default node budget.
                nodes: Some(20_000),
                depth: None,
                time_ms: None,
            },
            config: SearchConfig::default(),
            weights: Vec::new(),
            tt_bits: 18,
            seed: 0,
        }
    }
}

/// Parses a specification. Unknown settings are an error, so a typo cannot silently
/// compare two identical engines.
pub fn parse(text: &str) -> Result<Spec, String> {
    let mut spec = Spec::default();
    let mut nodes_given = false;
    for token in text
        .split(',')
        .map(str::trim)
        .filter(|token| !token.is_empty())
    {
        if token == "default" {
            continue;
        }
        let (key, value) = match token.split_once('=') {
            Some((key, value)) => (key.trim(), Some(value.trim())),
            None => (token, None),
        };
        match key {
            "nodes" => {
                spec.limits.nodes = Some(required(value, key)?);
                nodes_given = true;
            }
            "depth" => spec.limits.depth = Some(required(value, key)?),
            "time" => spec.limits.time_ms = Some(required(value, key)?),
            "tt" => spec.tt_bits = required(value, key)?,
            "seed" => spec.seed = required(value, key)?,
            weight if weight.starts_with("w.") => {
                let name = &weight[2..];
                if !Weights::NAMES.contains(&name) {
                    return Err(format!(
                        "unknown weight {name:?}; names are like den_threat"
                    ));
                }
                let value: f64 = required(value, weight)?;
                if !value.is_finite() {
                    return Err(format!("{weight} must be a finite number"));
                }
                spec.weights.push((name.to_owned(), value));
            }
            _ => {
                let (name, on) = match (key.strip_prefix("no-"), value) {
                    (Some(name), None) => (name, false),
                    _ => (key, switch(value, key)?),
                };
                set_feature(&mut spec.config, name, on)?;
            }
        }
    }
    // A time limit of its own makes the clock the limit. Every specification starts from
    // the Arena's node budget, which would otherwise cut the search short of that time.
    if spec.limits.time_ms.is_some() && !nodes_given {
        spec.limits.nodes = None;
    }
    Ok(spec)
}

/// The two values a sweep tries around a weight's `default`: a small weight moves by
/// one, a larger one to half and to one and a half times its value.
pub fn candidates(name: &str, default: f64) -> Vec<f64> {
    let _ = name;
    if default.abs() < 4.0 {
        vec![default - 1.0, default + 1.0]
    } else {
        vec![default / 2.0, default * 1.5]
    }
}

fn required<T: std::str::FromStr>(value: Option<&str>, key: &str) -> Result<T, String> {
    let value = value.ok_or_else(|| format!("{key} needs a value, as in {key}=1000"))?;
    value
        .parse()
        .map_err(|_| format!("{value:?} is not a number, for {key}"))
}
fn switch(value: Option<&str>, key: &str) -> Result<bool, String> {
    match value {
        None | Some("1" | "on" | "true") => Ok(true),
        Some("0" | "off" | "false") => Ok(false),
        Some(other) => Err(format!("{key} has the value {other:?}; use 0 or 1")),
    }
}
fn set_feature(config: &mut SearchConfig, name: &str, on: bool) -> Result<(), String> {
    let slot = match name {
        "aspiration" => &mut config.aspiration,
        "rfp" => &mut config.rfp,
        "futility" => &mut config.futility,
        "null-move" => &mut config.null_move,
        "lmr-aggressive" => &mut config.lmr_aggressive,
        "countermove" => &mut config.countermove,
        "qsee-prune" => &mut config.qsee_prune,
        "den-extension" => &mut config.den_extension,
        other => return Err(format!("unknown setting {other:?}")),
    };
    *slot = on;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_is_the_arena_budget_with_default_features() {
        assert_eq!(parse("default").unwrap(), Spec::default());
        assert_eq!(parse("").unwrap(), Spec::default());
        assert_eq!(Spec::default().limits.nodes, Some(20_000));
        assert_eq!(Spec::default().config, SearchConfig::default());
    }

    #[test]
    fn limits_flags_and_sizes_are_parsed() {
        let spec =
            parse("nodes=5000, depth=6, no-lmr-aggressive, rfp=1, futility=off, tt=16, seed=9")
                .unwrap();
        assert_eq!(spec.limits.nodes, Some(5000));
        assert_eq!(spec.limits.depth, Some(6));
        assert_eq!(spec.limits.time_ms, None);
        assert!(!spec.config.lmr_aggressive);
        assert!(spec.config.rfp);
        assert!(!spec.config.futility);
        assert!(spec.config.aspiration && spec.config.den_extension);
        assert_eq!(spec.tt_bits, 16);
        assert_eq!(spec.seed, 9);
        assert_eq!(parse("time=100").unwrap().limits.time_ms, Some(100.0));
    }

    #[test]
    fn a_time_limit_alone_leaves_the_default_node_budget_out() {
        // A specification starts from the Arena's budget. Given a time limit and no node
        // budget of its own, the engine is limited by time alone: otherwise a duel "at
        // equal time" would quietly be one at 20,000 nodes against the clock.
        let spec = parse("time=100").unwrap();
        assert_eq!(spec.limits.time_ms, Some(100.0));
        assert_eq!(spec.limits.nodes, None);
    }

    #[test]
    fn a_time_limit_and_a_node_budget_are_both_kept() {
        for text in ["time=100,nodes=5000", "nodes=5000,time=100"] {
            let spec = parse(text).unwrap();
            assert_eq!(
                (spec.limits.time_ms, spec.limits.nodes),
                (Some(100.0), Some(5000)),
                "{text}"
            );
        }
        // Without a time limit, the Arena's budget stays as it is.
        assert_eq!(parse("default").unwrap().limits.nodes, Some(20_000));
        assert_eq!(parse("nodes=5000").unwrap().limits.nodes, Some(5000));
    }

    #[test]
    fn unknown_settings_and_bad_values_are_errors() {
        for text in [
            "nodes=abc",
            "nodes",
            "turbo",
            "rfp=maybe",
            "depth=-1",
            "no-turbo",
            "no-rfp=1",
        ] {
            assert!(parse(text).is_err(), "{text:?} should not parse");
        }
    }

    #[test]
    fn every_feature_can_be_switched_both_ways() {
        let off = parse("no-aspiration,no-rfp,no-futility,no-null-move,no-countermove,no-qsee-prune,no-den-extension")
            .unwrap();
        let config = off.config;
        assert!(
            !config.aspiration
                && !config.rfp
                && !config.futility
                && !config.null_move
                && !config.countermove
                && !config.qsee_prune
                && !config.den_extension
        );
        let on = parse("aspiration,rfp,futility,null-move,countermove,qsee-prune,den-extension")
            .unwrap();
        let config = on.config;
        assert!(
            config.aspiration
                && config.rfp
                && config.futility
                && config.null_move
                && config.countermove
                && config.qsee_prune
                && config.den_extension
        );
        assert!(!parse("no-lmr-aggressive").unwrap().config.lmr_aggressive);
        assert!(!parse("lmr-aggressive=0").unwrap().config.lmr_aggressive);
    }

    #[test]
    fn weights_are_overridden_by_name() {
        let spec = parse("w.den_threat=120,w.material_scale=8.5").unwrap();
        assert_eq!(
            spec.weights,
            vec![
                ("den_threat".to_owned(), 120.0),
                ("material_scale".to_owned(), 8.5)
            ]
        );
        assert_eq!(Spec::default().weights, Vec::new());
    }

    #[test]
    fn sweep_candidates_bracket_the_default_without_changing_its_sign() {
        assert_eq!(candidates("rat_ele", 40.0), vec![20.0, 60.0]);
        assert_eq!(candidates("ele_water_adjacent", -6.0), vec![-3.0, -9.0]);
        assert_eq!(candidates("adv_w_cat", 1.0), vec![0.0, 2.0]);
        assert_eq!(candidates("center_file", 2.0), vec![1.0, 3.0]);
        // Every candidate parses back into a specification.
        for name in Weights::NAMES {
            for value in candidates(name, Weights::default().get(name)) {
                let text = format!("w.{name}={value}");
                let spec = parse(&text).unwrap_or_else(|problem| panic!("{text}: {problem}"));
                assert_eq!(spec.weights[0].1, value, "{text}");
            }
        }
    }

    #[test]
    fn unknown_or_unusable_weights_are_errors() {
        assert!(parse("w.den_threats=1").is_err());
        assert!(parse("w.=1").is_err());
        assert!(parse("w.den_threat").is_err());
        assert!(parse("w.den_threat=abc").is_err());
        assert!(parse("w.den_threat=inf").is_err());
        assert!(parse("w.den_threat=NaN").is_err());
    }
}
