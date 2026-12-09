//! Score, confidence interval and Elo for a set of games.

/// Result of one game for engine A.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Win,
    Draw,
    Loss,
}
impl Outcome {
    /// Points scored: 1, 0.5 or 0.
    pub fn points(self) -> f64 {
        match self {
            Self::Win => 1.0,
            Self::Draw => 0.5,
            Self::Loss => 0.0,
        }
    }
    /// The outcome of a finished game in which A played `a_side`.
    pub fn of(winner: Option<u8>, a_side: u8) -> Self {
        match winner {
            Some(side) if side == a_side => Self::Win,
            Some(_) => Self::Loss,
            None => Self::Draw,
        }
    }
    pub fn describe(self) -> &'static str {
        match self {
            Self::Win => "win",
            Self::Draw => "draw",
            Self::Loss => "loss",
        }
    }
}

/// Two-sided 95% normal quantile.
pub const Z_95: f64 = 1.96;

/// Aggregated result of the games engine A played.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Summary {
    pub games: usize,
    pub wins: usize,
    pub draws: usize,
    pub losses: usize,
    /// `(wins + draws / 2) / games`, between 0 and 1.
    pub score: f64,
    /// Half-width of the 95% confidence interval of the score, rounded outward to cover
    /// the interval on both sides.
    pub margin: f64,
    /// Lower and upper end of the 95% confidence interval of the score.
    pub interval: (f64, f64),
    /// Elo difference against an even score; `None` when the score is 0 or 1.
    pub elo: Option<f64>,
}

/// Converts a score strictly between 0 and 1 into an Elo difference.
pub fn elo(score: f64) -> Option<f64> {
    (score > 0.0 && score < 1.0).then(|| 400.0 * (score / (1.0 - score)).log10())
}

/// Lower and upper end of the Wilson score interval with `wins` points out of `games`.
pub fn wilson(points: f64, games: usize) -> (f64, f64) {
    if games == 0 {
        return (0.0, 1.0);
    }
    let games = games as f64;
    let share = points / games;
    let z_squared = Z_95 * Z_95;
    let shrink = 1.0 + z_squared / games;
    let center = (share + z_squared / (2.0 * games)) / shrink;
    let half =
        Z_95 / shrink * (share * (1.0 - share) / games + z_squared / (4.0 * games * games)).sqrt();
    (center - half, center + half)
}

/// Summarises single games, whichever pairings they came from.
///
/// The interval is the Wilson score interval over single games. Games that share an
/// opening are correlated, which can only make this interval too wide, never too narrow,
/// so a result it calls significant is significant.
pub fn summarize_games(outcomes: &[Outcome]) -> Summary {
    let games = outcomes.len();
    let wins = outcomes
        .iter()
        .filter(|outcome| **outcome == Outcome::Win)
        .count();
    let draws = outcomes
        .iter()
        .filter(|outcome| **outcome == Outcome::Draw)
        .count();
    let losses = games - wins - draws;
    let points: f64 = outcomes.iter().map(|outcome| outcome.points()).sum();
    let score = if games == 0 {
        0.5
    } else {
        points / games as f64
    };
    let (low, high) = wilson(points, games);
    Summary {
        games,
        wins,
        draws,
        losses,
        score,
        margin: (score - low).max(high - score),
        interval: (low, high),
        elo: elo(score),
    }
}

/// Summarises the games engine A played, two per pairing.
pub fn summarize(pairs: &[[Outcome; 2]]) -> Summary {
    summarize_games(&pairs.iter().flatten().copied().collect::<Vec<_>>())
}
impl Summary {
    /// Lower and upper end of the 95% confidence interval of the Elo difference. An end
    /// beyond a finite score is infinite.
    pub fn elo_interval(&self) -> (f64, f64) {
        (
            elo(self.interval.0).unwrap_or(f64::NEG_INFINITY),
            elo(self.interval.1).unwrap_or(f64::INFINITY),
        )
    }
    /// One line, such as `W 102  D 31  L 67   score 58.8% ± 3.1%   +62 Elo (95%: +40 to +84)`.
    pub fn line(&self) -> String {
        let (low, high) = self.elo_interval();
        let elo = match self.elo {
            Some(elo) => format!("{elo:+.0} Elo (95%: {low:+.0} to {high:+.0})"),
            None => "Elo infinite".to_owned(),
        };
        format!(
            "W {:>4}  D {:>3}  L {:>4}   score {:>5.1}% ± {:.1}%   {}",
            self.wins,
            self.draws,
            self.losses,
            100.0 * self.score,
            100.0 * self.margin,
            elo
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_even_result_has_zero_elo_and_reports_every_game() {
        let summary = summarize(&[
            [Outcome::Win, Outcome::Loss],
            [Outcome::Draw, Outcome::Draw],
            [Outcome::Loss, Outcome::Win],
        ]);
        assert_eq!(
            (summary.games, summary.wins, summary.draws, summary.losses),
            (6, 2, 2, 2)
        );
        assert_eq!(summary.score, 0.5);
        assert_eq!(summary.elo, Some(0.0));
        // Pairings that all split 1-1 still leave real uncertainty about the strength.
        assert!(summary.margin > 0.2, "margin {}", summary.margin);
        assert!(summary.line().contains("± "));
    }

    #[test]
    fn a_perfect_result_is_reported_as_at_least_the_interval_lower_end() {
        let summary = summarize(&[[Outcome::Win, Outcome::Win]; 40]);
        assert_eq!(summary.score, 1.0);
        assert_eq!(summary.elo, None);
        // 80 wins in 80 games: the lower end of the interval is n / (n + z^2).
        assert!((0.94..0.96).contains(&summary.interval.0), "{summary:?}");
        assert!(summary.margin > 0.04, "never claims certainty: {summary:?}");
        assert!(summary.line().contains("infinite"));
        let (low, high) = summary.elo_interval();
        assert!(low > 300.0 && high == f64::INFINITY, "{low} {high}");
    }

    #[test]
    fn the_interval_brackets_the_score_and_stays_inside_the_unit_interval() {
        let mut pairs = vec![[Outcome::Win, Outcome::Loss]; 30];
        pairs.extend(vec![[Outcome::Win, Outcome::Win]; 10]);
        let summary = summarize(&pairs);
        assert_eq!(summary.score, 0.625);
        let (low, high) = summary.interval;
        assert!(low < summary.score && summary.score < high, "{summary:?}");
        assert!((0.0..=1.0).contains(&low) && (0.0..=1.0).contains(&high));
        assert!(summary.margin > 0.05 && summary.margin < 0.2, "{summary:?}");
        let (elo_low, elo_high) = summary.elo_interval();
        assert!(elo_low < summary.elo.unwrap() && summary.elo.unwrap() < elo_high);
    }

    #[test]
    fn wilson_matches_reference_values() {
        // Expected values computed independently with the formula from the definition.
        let (low, high) = wilson(81.0, 110);
        assert!((low - 0.64706).abs() < 0.0005, "{low}");
        assert!((high - 0.80972).abs() < 0.0005, "{high}");
        assert_eq!(wilson(0.0, 0), (0.0, 1.0));
        let (low, high) = wilson(0.0, 50);
        assert_eq!(low, 0.0);
        assert!((high - 0.07135).abs() < 0.0005, "{high}");
        let (low, high) = wilson(3.0, 6);
        assert!((low - 0.18761).abs() < 0.0005 && (high - 0.81239).abs() < 0.0005);
    }

    #[test]
    fn elo_maps_known_scores_and_refuses_the_ends() {
        assert_eq!(elo(0.5), Some(0.0));
        let diff = elo(0.64).unwrap();
        assert!((99.0..101.0).contains(&diff), "{diff}");
        assert_eq!(elo(0.0), None);
        assert_eq!(elo(1.0), None);
        assert_eq!(elo(1.5), None);
        assert_eq!(elo(f64::NAN), None);
        assert!(elo(0.99).unwrap() > 600.0);
    }

    #[test]
    fn outcomes_follow_the_winner_and_a_s_side() {
        use jungle_core::{BLUE, RED};
        assert_eq!(Outcome::of(Some(RED), RED), Outcome::Win);
        assert_eq!(Outcome::of(Some(BLUE), RED), Outcome::Loss);
        assert_eq!(Outcome::of(None, BLUE), Outcome::Draw);
        assert_eq!(Outcome::of(Some(BLUE), BLUE), Outcome::Win);
        assert_eq!(Outcome::Loss.points(), 0.0);
        assert_eq!(Outcome::Draw.describe(), "draw");
    }
}
