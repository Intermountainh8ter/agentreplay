//! Share of forked runs that reach a tool call with no recording, by fork
//! depth. After the fork turn the simulated agent takes a novel (never
//! recorded) call with a per-call probability, or swaps a call with its
//! neighbour; a swap reuses recorded calls and is not an unrecorded route.
//! Model-free; synthetic.

use crate::chance::{generate, Rng};
use crate::Step;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize, Debug)]
pub struct UnrecordedResult {
    pub unrecorded_route_share_by_depth: BTreeMap<String, f64>,
    pub reorder_only_share_by_depth: BTreeMap<String, f64>,
    pub forked_calls_by_depth: BTreeMap<String, usize>,
    pub trajectories: usize,
    pub turns: usize,
    pub call_share: f64,
    pub novel_prob: f64,
    pub reorder_prob: f64,
    pub seed: u64,
}

/// Per-call flags for the calls at turns >= depth: (any_novel, any_reorder, calls).
fn one(rng: &mut Rng, steps: &[Step], depth: usize, novel: f64, reorder: f64) -> (bool, bool, usize) {
    // `turn` is the 1-based turn of the latest LlmRequest; calls at turns after `depth` are forked.
    let mut turn = 0usize;
    let (mut nov, mut reo, mut calls) = (false, false, 0usize);
    for s in steps {
        match s {
            Step::LlmRequest { .. } => turn += 1,
            Step::LlmResponse { .. } => {}
            Step::ToolCall { .. } => {
                if turn > depth {
                    calls += 1;
                    if rng.unit() < novel {
                        nov = true;
                    }
                    if rng.unit() < reorder {
                        reo = true;
                    }
                }
            }
            Step::ToolResult { .. } => {}
            Step::Terminal { .. } => {}
        }
    }
    (nov, reo, calls)
}

pub fn run(seed: u64, trajectories: usize, turns: usize, call_share: f64, novel: f64, reorder: f64, depths: &[usize]) -> UnrecordedResult {
    let mut share = BTreeMap::new();
    let mut reo_only = BTreeMap::new();
    let mut calls = BTreeMap::new();
    for (di, &d) in depths.iter().enumerate() {
        let key = format!("d{d}");
        let mut gen = Rng::new(seed);
        let mut rng = Rng::new(seed.wrapping_add(1 + di as u64 * 1_000_003));
        let (mut n_nov, mut n_reo, mut n_calls) = (0usize, 0usize, 0usize);
        for i in 0..trajectories {
            let t = generate(&mut gen, i, turns, call_share);
            let (nov, reo, c) = one(&mut rng, &t.steps, d, novel, reorder);
            n_calls += c;
            if nov {
                n_nov += 1;
            } else if reo {
                n_reo += 1;
            }
        }
        let n = trajectories.max(1) as f64;
        share.insert(key.clone(), n_nov as f64 / n);
        reo_only.insert(key.clone(), n_reo as f64 / n);
        calls.insert(key, n_calls);
    }
    UnrecordedResult {
        unrecorded_route_share_by_depth: share,
        reorder_only_share_by_depth: reo_only,
        forked_calls_by_depth: calls,
        trajectories,
        turns,
        call_share,
        novel_prob: novel,
        reorder_prob: reorder,
        seed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_at_full_depth_and_monotone() {
        let r = run(7, 100, 40, 0.6, 0.05, 0.05, &[0, 20, 40]);
        let s = &r.unrecorded_route_share_by_depth;
        assert_eq!(s["d40"], 0.0);
        assert!(s["d0"] >= s["d20"] && s["d20"] >= s["d40"]);
        assert!(s["d0"] > 0.0);
    }

    #[test]
    fn no_novel_means_zero_share() {
        let r = run(7, 50, 40, 0.6, 0.0, 0.5, &[0]);
        assert_eq!(r.unrecorded_route_share_by_depth["d0"], 0.0);
        assert!(r.reorder_only_share_by_depth["d0"] > 0.5);
    }

    #[test]
    fn deterministic() {
        let a = run(7, 20, 30, 0.6, 0.02, 0.05, &[10]);
        let b = run(7, 20, 30, 0.6, 0.02, 0.05, &[10]);
        assert_eq!(a.unrecorded_route_share_by_depth, b.unrecorded_route_share_by_depth);
    }
}
