//! Search throughput on a fixed set of positions, so speeds can be compared over time.
use crate::spec::Spec;
use jungle_core::tables::random32;
use jungle_core::{Engine, Limits, Match, RED, SearchOptions, Tables};
use std::time::Instant;

/// The positions of the throughput test: the opening and three later points of one
/// seeded random game. The set never changes, so results compare across releases.
pub fn samples(tables: &Tables) -> Vec<(String, Match)> {
    let mut game = Match::opening(RED, tables);
    let mut state = 2026u32;
    let mut out = vec![("opening".to_owned(), game.clone())];
    for (plies, name) in [(10usize, "move 10"), (30, "move 30"), (60, "move 60")] {
        while game.is_playing() && game.history.len() < plies {
            let legal = game.legal(tables);
            let pick = random32(&mut state) as usize % legal.len();
            game.commit(legal[pick], tables)
                .expect("a move from the legal list");
        }
        if !game.is_playing() {
            break;
        }
        out.push((name.to_owned(), game.clone()));
    }
    out
}

/// One measured search. `nodes` is what the search visited, at most the budget.
#[derive(Clone, Debug, PartialEq)]
pub struct Measurement {
    pub name: String,
    pub depth: i32,
    pub nodes: u64,
    pub millis: f64,
}
impl Measurement {
    pub fn nps(&self) -> f64 {
        self.nodes as f64 / (self.millis / 1000.0)
    }
}

/// Searches every sample once, with `nodes` as the budget and the rest of `spec` as is.
pub fn measure(spec: &Spec, nodes: u32) -> Vec<Measurement> {
    let tables = Tables::default();
    let mut engine = Engine::new(spec.tt_bits);
    samples(&tables)
        .into_iter()
        .map(|(name, game)| {
            let options = SearchOptions {
                limits: Limits {
                    nodes: Some(nodes),
                    ..spec.limits
                },
                seed: spec.seed,
                history: game.keys().to_vec(),
                quiet_plies: game.no_capture_plies,
                config: spec.config,
            };
            let started = Instant::now();
            let mut clock = || started.elapsed().as_secs_f64() * 1000.0;
            let result = engine
                .search(&game.position, &options, &mut clock, &mut |_| {})
                .expect("bench limits are valid");
            Measurement {
                name,
                depth: result.depth,
                nodes: result.nodes,
                millis: started.elapsed().as_secs_f64() * 1000.0,
            }
        })
        .collect()
}

/// Prints the throughput table and returns the mean nodes per second over the samples.
pub fn report(spec: &Spec, nodes: u32) -> f64 {
    let measurements = measure(spec, nodes);
    println!("budget: {nodes} nodes");
    println!(
        "  {:<10} {:>5} {:>9} {:>9} {:>12}",
        "position", "depth", "nodes", "ms", "nodes/s"
    );
    for measured in &measurements {
        println!(
            "  {:<10} {:>5} {:>9} {:>9.1} {:>12.0}",
            measured.name,
            measured.depth,
            measured.nodes,
            measured.millis,
            measured.nps()
        );
    }
    let mean = measurements.iter().map(Measurement::nps).sum::<f64>() / measurements.len() as f64;
    println!(
        "  mean nodes/s over {} positions: {mean:.0}",
        measurements.len()
    );
    mean
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sample_set_is_stable_and_starts_at_the_opening() {
        let tables = Tables::default();
        let a = samples(&tables);
        let b = samples(&tables);
        assert!(a.len() >= 2, "the random game must last past move 10");
        for (x, y) in a.iter().zip(&b) {
            assert_eq!(x.0, y.0);
            assert_eq!(x.1.position, y.1.position);
        }
        assert_eq!(a[0].0, "opening");
        assert!(a[0].1.history.is_empty());
    }

    #[test]
    fn every_measurement_stays_within_the_budget_and_reports_a_speed() {
        let measurements = measure(&Spec::default(), 5_000);
        assert_eq!(measurements.len(), samples(&Tables::default()).len());
        for measured in &measurements {
            assert!(
                measured.nodes > 0 && measured.nodes <= 5_000,
                "{measured:?}"
            );
            assert!(measured.millis > 0.0);
            assert!(measured.nps() > 0.0);
        }
    }
}
