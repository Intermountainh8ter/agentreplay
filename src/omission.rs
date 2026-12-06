//! Omission detection. One seeded fault per trajectory copy: post-hash
//! modification of a step, post-hash deletion of a step, and pre-hash omission
//! of a `LlmResponse` step (the recorder drops the event before the chain is
//! computed). A chain-only check recomputes the chained SHA-256 over the stored
//! steps and compares it with the stored hashes. A witness-assisted check also
//! compares the stored steps with an independent witness record that captured
//! each original step with probability `witness_capture`. Model-free; synthetic.

use crate::chance::{generate, Rng};
use crate::{step_hashes, Step, Trajectory};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize, Debug, Default, Clone)]
pub struct FaultScore {
    pub trajectories: usize,
    pub chain_only_detected: usize,
    pub chain_only_detected_rate: f64,
    pub witness_detected: usize,
    pub witness_detected_rate: f64,
}

#[derive(Serialize, Debug)]
pub struct OmissionResult {
    pub per_fault: BTreeMap<String, FaultScore>,
    pub witness_capture: f64,
    pub trajectories: usize,
    pub turns: usize,
    pub seed: u64,
}

/// Stored record: steps as handed to the verifier plus the hashes stored with them.
struct Stored {
    steps: Vec<Step>,
    hashes: Vec<String>,
}

fn chain_flags(s: &Stored) -> bool {
    let t = Trajectory { run_id: String::new(), steps: s.steps.clone() };
    step_hashes(&t) != s.hashes
}

/// Witness flags when the witness holds the original step at `at` and the
/// stored record does not contain it at that position.
fn witness_flags(captured: bool, differs: bool) -> bool {
    captured && differs
}

pub fn run(seed: u64, trajectories: usize, turns: usize, witness_capture: f64) -> OmissionResult {
    let mut gen = Rng::new(seed);
    let mut frng = Rng::new(seed ^ 0x0A17);
    let mut wrng = Rng::new(seed ^ 0x717E);
    let mut per: BTreeMap<String, FaultScore> = Default::default();
    for i in 0..trajectories {
        let t = generate(&mut gen, i, turns, 0.6);
        let orig_hashes = step_hashes(&t);
        let n = t.steps.len();
        let resp: Vec<usize> = t
            .steps
            .iter()
            .enumerate()
            .filter(|(_, s)| matches!(s, Step::LlmResponse { .. }))
            .map(|(k, _)| k)
            .collect();
        for kind in ["modification", "deletion", "omission"] {
            let (stored, at) = match kind {
                "modification" => {
                    let at = (frng.next_u64() % n as u64) as usize;
                    let mut steps = t.steps.clone();
                    steps[at] = Step::Terminal { outcome: "tampered".into() };
                    (Stored { steps, hashes: orig_hashes.clone() }, at)
                }
                "deletion" => {
                    let at = (frng.next_u64() % n as u64) as usize;
                    let mut steps = t.steps.clone();
                    steps.remove(at);
                    let mut hashes = orig_hashes.clone();
                    hashes.pop();
                    (Stored { steps, hashes }, at)
                }
                _ => {
                    let at = resp[(frng.next_u64() % resp.len() as u64) as usize];
                    let mut steps = t.steps.clone();
                    steps.remove(at);
                    let hashes = step_hashes(&Trajectory { run_id: String::new(), steps: steps.clone() });
                    (Stored { steps, hashes }, at)
                }
            };
            let captured = wrng.unit() < witness_capture;
            let differs = stored.steps.get(at) != t.steps.get(at);
            let chain = chain_flags(&stored);
            let e = per.entry(kind.to_string()).or_default();
            e.trajectories += 1;
            if chain {
                e.chain_only_detected += 1;
            }
            if chain || witness_flags(captured, differs) {
                e.witness_detected += 1;
            }
        }
    }
    for s in per.values_mut() {
        let d = s.trajectories.max(1) as f64;
        s.chain_only_detected_rate = s.chain_only_detected as f64 / d;
        s.witness_detected_rate = s.witness_detected as f64 / d;
    }
    OmissionResult { per_fault: per, witness_capture, trajectories, turns, seed }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chain_misses_prehash_omission_but_catches_post_hash_faults() {
        let r = run(7, 60, 30, 0.9);
        assert_eq!(r.per_fault["omission"].chain_only_detected, 0);
        assert_eq!(r.per_fault["modification"].chain_only_detected, 60);
        assert_eq!(r.per_fault["deletion"].chain_only_detected, 60);
    }

    #[test]
    fn full_witness_catches_every_omission_and_none_when_zero() {
        assert_eq!(run(3, 40, 20, 1.0).per_fault["omission"].witness_detected, 40);
        assert_eq!(run(3, 40, 20, 0.0).per_fault["omission"].witness_detected, 0);
    }

    #[test]
    fn deterministic() {
        let a = run(7, 40, 20, 0.9);
        let b = run(7, 40, 20, 0.9);
        assert_eq!(a.per_fault["omission"].witness_detected, b.per_fault["omission"].witness_detected);
    }
}
