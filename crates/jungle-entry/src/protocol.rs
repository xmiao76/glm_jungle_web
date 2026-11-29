//! Messages between the standalone shell and its engine worker.
//!
//! The shell sends a position exactly as the Arena would, with the host's sorted legal
//! list, and asks for the index of a move. A request is limited in one of two ways. With
//! a node budget it is the Arena's own search, limited as the Arena limits a level and
//! by no clock, so it gets the Arena component's answer. With a time left it is the
//! standalone game's search: the level's time budget, less what messaging has already
//! spent. In JSON a request reads
//! `{"type":"search","id":7,"state":{…},"legal":[[42,35],…],"level":"hard",…}`.
use crate::{Decision, Level, Limits, Snapshot};
use jungle_core::Proof;
use serde::{Deserialize, Serialize};

/// A message from the shell to the worker.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ToWorker {
    /// Search for one move for the side to play.
    #[serde(rename_all = "camelCase")]
    Search {
        /// Identifies the request; the answer carries the same number.
        id: u64,
        state: Snapshot,
        /// The legal moves, sorted by source and then destination.
        legal: Vec<(u8, u8)>,
        /// The level asked for. It sets the limits of a search by nodes exactly as it
        /// does in the Arena; a search by time is limited by the time and depth given.
        level: Level,
        seed: u32,
        /// The Arena's budget for one move, in nodes: a search by nodes, which reads
        /// no clock. `level` turns it into limits as it does in a match.
        nodes: Option<u32>,
        /// The time the search has left, in milliseconds, from when the worker reads
        /// this: a search by time, which ends when the time runs out or the depth is
        /// reached. Without a node budget a search always has a clock, even a spent one.
        remaining_ms: Option<f64>,
        /// A cap on how deep a search by time may go, for the levels that hold back.
        max_depth: Option<u8>,
    },
}

/// A message from the worker to the shell.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum FromWorker {
    /// Sent once the worker can take requests.
    #[serde(rename_all = "camelCase")]
    Ready {
        engine: String,
        version: String,
        runtime: String,
    },
    /// A deeper iteration has completed; the search goes on.
    #[serde(rename_all = "camelCase")]
    Progress {
        id: u64,
        depth: i32,
        score: f64,
        nodes: u64,
    },
    /// The search is over.
    #[serde(rename_all = "camelCase")]
    Result {
        id: u64,
        index: u32,
        depth: i32,
        score: f64,
        nodes: u64,
        elapsed_ms: f64,
        proven: Option<Proof>,
    },
    /// The request could not be answered.
    Error { id: Option<u64>, message: String },
}

impl ToWorker {
    /// The request's number, which its answer carries back.
    pub fn id(&self) -> u64 {
        match self {
            ToWorker::Search { id, .. } => *id,
        }
    }
    /// The position the request is about and the legal moves it offers.
    pub fn position(&self) -> (&Snapshot, &[(u8, u8)]) {
        match self {
            ToWorker::Search { state, legal, .. } => (state, legal),
        }
    }
    /// The seed the request asks the search to use.
    pub fn seed(&self) -> u32 {
        match self {
            ToWorker::Search { seed, .. } => *seed,
        }
    }
    /// The limits a request asks for: the Arena's rule when it has a node budget, and
    /// otherwise the time and depth the shell gives.
    pub fn limits(&self) -> Limits {
        match self {
            ToWorker::Search {
                level,
                nodes: Some(budget),
                ..
            } => crate::limits(*level, *budget),
            ToWorker::Search {
                remaining_ms,
                max_depth,
                ..
            } => Limits {
                nodes: None,
                depth: *max_depth,
                time_ms: Some(remaining_ms.unwrap_or(0.0).max(0.0)),
            },
        }
    }
    /// True when the request is the Arena's search, limited by nodes and by no clock.
    pub fn by_nodes(&self) -> bool {
        matches!(self, ToWorker::Search { nodes: Some(_), .. })
    }
}

impl FromWorker {
    /// The handshake of a worker that is up, naming the engine from the identity module.
    pub fn ready() -> FromWorker {
        FromWorker::Ready {
            engine: jungle_identity::title(),
            version: jungle_identity::ENGINE_VERSION.to_owned(),
            runtime: jungle_identity::RUNTIME.to_owned(),
        }
    }
}

impl FromWorker {
    /// The message that answers a finished search.
    pub fn result(id: u64, decision: &Decision) -> FromWorker {
        FromWorker::Result {
            id,
            index: decision.index,
            depth: decision.depth,
            score: decision.score,
            nodes: decision.nodes,
            elapsed_ms: decision.elapsed_ms,
            proven: decision.proven,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jungle_render::{Animal, Piece, Side};

    #[test]
    fn a_request_reads_like_the_arena_wire_with_a_deadline() {
        let request = ToWorker::Search {
            id: 7,
            state: Snapshot {
                rev: 1,
                board: {
                    // A red elephant on the first square, nothing anywhere else.
                    let mut board = vec![None; 63];
                    board[0] = Some(Piece {
                        side: Side::Red,
                        animal: Animal::Elephant,
                    });
                    board
                },
                first_side: Side::Red,
                to_play: Side::Blue,
                history: vec![(42, 35)],
                no_capture_plies: 1,
                status: crate::Status::Playing,
                winner: None,
                reason: String::new(),
            },
            legal: vec![(0, 1), (1, 2)],
            level: Level::Hard,
            seed: 3,
            nodes: None,
            remaining_ms: Some(900.0),
            max_depth: None,
        };
        let json = serde_json::to_value(&request).expect("serialises");
        let elephant = serde_json::json!({ "owner": "red", "kind": "elephant" });
        let mut board = vec![serde_json::Value::Null; 63];
        board[0] = elephant.clone();
        assert_eq!(
            json,
            serde_json::json!({
                "type": "search",
                "id": 7,
                "state": {
                    "rev": 1,
                    "board": board,
                    "firstSide": "red",
                    "toPlay": "blue",
                    "history": [[42, 35]],
                    "noCapturePlies": 1,
                    "status": "playing",
                    "winner": null,
                    "reason": ""
                },
                "legal": [[0, 1], [1, 2]],
                "level": "hard",
                "seed": 3,
                "nodes": null,
                "remainingMs": 900.0,
                "maxDepth": null
            })
        );
        assert_eq!(json["state"]["board"][0], elephant);
        assert_eq!(
            request.limits(),
            Limits {
                nodes: None,
                depth: None,
                time_ms: Some(900.0)
            }
        );
        let back: ToWorker = serde_json::from_value(json).expect("deserialises");
        assert_eq!(back, request);
    }

    /// A request for an empty board with the given limits.
    fn empty_request(level: Level, nodes: Option<u32>, remaining_ms: Option<f64>, max_depth: Option<u8>) -> ToWorker {
        ToWorker::Search {
            id: 1,
            state: Snapshot {
                board: vec![None; 63],
                ..Snapshot::default()
            },
            legal: Vec::new(),
            level,
            seed: 0,
            nodes,
            remaining_ms,
            max_depth,
        }
    }

    #[test]
    fn a_request_with_a_node_budget_is_limited_as_the_arena_limits_a_level() {
        for level in [Level::Easy, Level::Medium, Level::Hard] {
            let request = empty_request(level, Some(20_000), None, None);
            assert_eq!(request.limits(), crate::limits(level, 20_000), "{level:?}");
            // The depth and time the shell adds to a search by time play no part here.
            let extra = empty_request(level, Some(20_000), Some(900.0), Some(3));
            assert_eq!(extra.limits(), crate::limits(level, 20_000), "{level:?}");
        }
        let medium = empty_request(Level::Medium, Some(20_000), None, None).limits();
        assert_eq!(
            medium,
            Limits {
                nodes: Some(20_000 / crate::MEDIUM_SHARE),
                depth: Some(crate::MEDIUM_DEPTH),
                time_ms: None
            }
        );
        let hard = empty_request(Level::Hard, Some(20_000), None, None).limits();
        assert_eq!(hard.nodes, Some(20_000));
        assert_eq!((hard.depth, hard.time_ms), (None, None), "Hard has the whole budget and no cap");
    }

    #[test]
    fn a_request_by_time_is_limited_by_the_time_left_and_the_depth_cap() {
        let request = empty_request(Level::Easy, None, Some(170.0), Some(3));
        assert_eq!(
            request.limits(),
            Limits {
                nodes: None,
                depth: Some(3),
                time_ms: Some(170.0)
            }
        );
        // Time spent is never searched with, and never negative.
        let late = empty_request(Level::Hard, None, Some(-5.0), None);
        assert_eq!(late.limits().time_ms, Some(0.0));
        let none = empty_request(Level::Hard, None, None, None);
        assert_eq!(none.limits().time_ms, Some(0.0), "without a node budget, no time means no search");
    }

    #[test]
    fn the_handshake_names_the_engine_of_this_build() {
        let ready = FromWorker::ready();
        let json = serde_json::to_value(&ready).expect("serialises");
        assert_eq!(json["type"], "ready");
        assert_eq!(json["engine"], jungle_identity::title());
        assert_eq!(json["version"], jungle_identity::ENGINE_VERSION);
        assert_eq!(json["runtime"], jungle_identity::RUNTIME);
    }

    #[test]
    fn answers_carry_the_request_id_and_what_the_search_found() {
        let decision = Decision {
            index: 4,
            depth: 11,
            score: 12.5,
            nodes: 1_800_000,
            elapsed_ms: 880.0,
            proven: Some(Proof::Win),
        };
        let result = FromWorker::result(9, &decision);
        assert_eq!(
            serde_json::to_value(&result).expect("serialises"),
            serde_json::json!({
                "type": "result",
                "id": 9,
                "index": 4,
                "depth": 11,
                "score": 12.5,
                "nodes": 1800000,
                "elapsedMs": 880.0,
                "proven": "win"
            })
        );
        let ready = FromWorker::Ready {
            engine: "GLM-5.4 · ClaudeCode".to_owned(),
            version: "3.0.0".to_owned(),
            runtime: "Rust".to_owned(),
        };
        assert_eq!(serde_json::to_value(&ready).expect("serialises")["type"], "ready");
        let failure = FromWorker::Error {
            id: Some(3),
            message: "The position is not legal".to_owned(),
        };
        let json = serde_json::to_value(&failure).expect("serialises");
        assert_eq!(json["type"], "error");
        assert_eq!(json["message"], "The position is not legal");
        assert_eq!(serde_json::from_value::<FromWorker>(json).expect("reads"), failure);
    }
}
