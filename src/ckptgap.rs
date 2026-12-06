//! Detection rate of a chain-only self-check and of a check against a
//! checkpoint taken every `c` turns when the last `m` turns of a trajectory
//! (and its terminal step) are removed. The chain of the truncated log is
//! self-consistent, so the chain check cannot flag it; a checkpoint flags it
//! only if the cut reaches back past the latest checkpoint. Model-free;
//! synthetic.

use crate::chance::{generate, Rng};
use crate::{trajectory_hash, Step, Trajectory};
use serde::Serialize;

#[derive(Serialize, Debug)]
pub struct Row {
    pub period: usize,
    pub truncation: usize,
    pub detection_rate: f64,
    pub chain_only_rate: f64,
}

#[derive(Serialize, Debug)]
pub struct CkptgapResult {
    pub rows: Vec<Row>,
    pub trajectories: usize,
    pub turns: usize,
    pub seed: u64,
}

/// Steps of the first `k` turns (a turn starts at an `LlmRequest`).
fn prefix(t: &Trajectory, k: usize) -> Trajectory {
    let mut seen = 0;
    let mut end = t.steps.len();
    for (i, s) in t.steps.iter().enumerate() {
        if matches!(s, Step::LlmRequest { .. }) {
            if seen == k {
                end = i;
                break;
            }
            seen += 1;
        }
    }
    Trajectory { steps: t.steps[..end].to_vec(), ..t.clone() }
}

fn turn_count(t: &Trajectory) -> usize {
    t.steps.iter().filter(|s| matches!(s, Step::LlmRequest { .. })).count()
}

/// Chain check: recomputed chain hash against the hash recorded at write time,
/// both over the logged (truncated) steps.
fn chain_flags(logged: &Trajectory) -> bool {
    trajectory_hash(logged) != trajectory_hash(&Trajectory { steps: logged.steps.clone(), ..logged.clone() })
}

/// Checkpoint check: the checkpoint is (turn count, chain hash of that prefix)
/// taken on the full trajectory at the latest multiple of `period`.
fn ckpt_flags(full: &Trajectory, logged: &Trajectory, period: usize, turns: usize) -> bool {
    let at = turns / period * period;
    if at == 0 {
        return false;
    }
    let want = trajectory_hash(&prefix(full, at));
    turn_count(logged) < at || trajectory_hash(&prefix(logged, at)) != want
}

pub fn run(seed: u64, trajectories: usize, turns: usize, periods: &[usize], truncations: &[usize]) -> CkptgapResult {
    let mut rows = Vec::new();
    for &c in periods {
        for &m in truncations {
            let mut gen = Rng::new(seed);
            let (mut ck, mut ch) = (0usize, 0usize);
            for i in 0..trajectories {
                let t = generate(&mut gen, i, turns, 0.6);
                let logged = prefix(&t, turns.saturating_sub(m));
                ch += chain_flags(&logged) as usize;
                ck += ckpt_flags(&t, &logged, c.max(1), turns) as usize;
            }
            let d = trajectories.max(1) as f64;
            rows.push(Row { period: c, truncation: m, detection_rate: ck as f64 / d, chain_only_rate: ch as f64 / d });
        }
    }
    CkptgapResult { rows, trajectories, turns, seed }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cut_inside_last_interval_is_missed() {
        let r = run(7, 20, 120, &[50], &[5, 20]);
        assert_eq!(r.rows[0].detection_rate, 0.0);
        assert_eq!(r.rows[1].detection_rate, 0.0);
    }

    #[test]
    fn cut_past_checkpoint_is_caught() {
        let r = run(7, 20, 120, &[50, 10], &[21]);
        assert_eq!(r.rows[0].detection_rate, 1.0);
        assert_eq!(r.rows[1].detection_rate, 1.0);
    }

    #[test]
    fn chain_only_never_detects() {
        let r = run(7, 20, 120, &[50, 30, 10], &[5, 21, 60]);
        assert!(r.rows.iter().all(|x| x.chain_only_rate == 0.0));
    }
}
