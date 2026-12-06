//! Detection rate of a chain-only check and a witness-assisted check against
//! the fraction of response steps dropped before logging. A step dropped
//! before hashing never enters the chain, so the logged trajectory is
//! self-consistent and the chain check cannot flag it; an independent witness
//! that captured the step with some probability can. Model-free; synthetic.

use crate::chance::{generate, Rng};
use crate::{trajectory_hash, Step, Trajectory};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize, Debug)]
pub struct Rates {
    pub chain_only: f64,
    pub witness: f64,
    pub trajectories_with_drop: usize,
}

#[derive(Serialize, Debug)]
pub struct DropfracResult {
    pub detection_rate_by_drop_fraction: BTreeMap<String, Rates>,
    pub final_step_drop: Rates,
    pub trajectories: usize,
    pub turns: usize,
    pub witness_capture: f64,
    pub seed: u64,
}

/// Chain check: the log's recomputed chain hash against the hash recorded when
/// the log was written. Both are computed over the logged (post-drop) steps.
fn chain_flags(logged: &Trajectory) -> bool {
    let at_write = trajectory_hash(logged);
    let at_verify = trajectory_hash(&Trajectory { steps: logged.steps.clone(), ..logged.clone() });
    at_write != at_verify
}

/// Returns (chain_detected, witness_detected, any_drop) for one trajectory;
/// `only_last` drops exactly the final response step instead of sampling.
fn one(rng: &mut Rng, t: &Trajectory, frac: f64, capture: f64, only_last: bool) -> (bool, bool, bool) {
    let last_resp = t.steps.iter().rposition(|s| matches!(s, Step::LlmResponse { .. }));
    let mut logged = Vec::new();
    let (mut any, mut witnessed) = (false, false);
    for (i, s) in t.steps.iter().enumerate() {
        if matches!(s, Step::LlmResponse { .. }) {
            let drop = if only_last { Some(i) == last_resp } else { rng.unit() < frac };
            if drop {
                any = true;
                if rng.unit() < capture {
                    witnessed = true;
                }
                continue;
            }
        }
        logged.push(s.clone());
    }
    let lt = Trajectory { steps: logged, ..t.clone() };
    (any && chain_flags(&lt), witnessed, any)
}

fn rates(chain: usize, wit: usize, n: usize) -> Rates {
    let d = n.max(1) as f64;
    Rates { chain_only: chain as f64 / d, witness: wit as f64 / d, trajectories_with_drop: n }
}

pub fn run(seed: u64, trajectories: usize, turns: usize, capture: f64, fractions: &[f64]) -> DropfracResult {
    let mut by = BTreeMap::new();
    for (fi, &f) in fractions.iter().enumerate() {
        let mut gen = Rng::new(seed);
        let mut rng = Rng::new(seed.wrapping_add(1 + fi as u64 * 1_000_003));
        let (mut c, mut w, mut n) = (0, 0, 0);
        for i in 0..trajectories {
            let t = generate(&mut gen, i, turns, 0.6);
            let (ch, wi, any) = one(&mut rng, &t, f, capture, false);
            if any {
                n += 1;
                c += ch as usize;
                w += wi as usize;
            }
        }
        by.insert(format!("f{f}"), rates(c, w, n));
    }
    let mut gen = Rng::new(seed);
    let mut rng = Rng::new(seed.wrapping_add(7_777_777));
    let (mut c, mut w) = (0, 0);
    for i in 0..trajectories {
        let t = generate(&mut gen, i, turns, 0.6);
        let (ch, wi, _) = one(&mut rng, &t, 0.0, capture, true);
        c += ch as usize;
        w += wi as usize;
    }
    DropfracResult {
        detection_rate_by_drop_fraction: by,
        final_step_drop: rates(c, w, trajectories),
        trajectories,
        turns,
        witness_capture: capture,
        seed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chain_never_detects_and_witness_rises() {
        let r = run(7, 200, 60, 0.9, &[0.01, 0.05]);
        let m = &r.detection_rate_by_drop_fraction;
        assert_eq!(m["f0.01"].chain_only, 0.0);
        assert_eq!(m["f0.05"].chain_only, 0.0);
        assert!(m["f0.05"].witness >= m["f0.01"].witness);
        assert_eq!(r.final_step_drop.chain_only, 0.0);
    }

    #[test]
    fn zero_capture_witness_detects_nothing() {
        let r = run(7, 50, 40, 0.0, &[0.05]);
        assert_eq!(r.detection_rate_by_drop_fraction["f0.05"].witness, 0.0);
    }

    #[test]
    fn deterministic() {
        let a = run(7, 30, 30, 0.9, &[0.02]);
        let b = run(7, 30, 30, 0.9, &[0.02]);
        assert_eq!(a.final_step_drop.witness, b.final_step_drop.witness);
    }
}
