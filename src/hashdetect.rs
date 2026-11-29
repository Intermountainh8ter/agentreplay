//! Hash-detector score. The same seeded mutations as `driftscore` (byte flip,
//! adjacent response reorder, dropped response, tail truncation) are applied
//! to synthetic trajectories and detected by comparing the chained-SHA-256
//! `trajectory_hash` against the unmutated record, with a false-alarm rate on
//! unchanged copies. Model-free; synthetic data.

use crate::chance::{generate, Rng};
use crate::driftscore::{mutate, KINDS};
use crate::{step_hashes, trajectory_hash};
use serde::Serialize;
use std::collections::BTreeMap;

/// Name of the drift type a mutation kind belongs to.
pub fn drift_type(kind: &str) -> &'static str {
    match kind {
        "byte_flip" => "byte_flip",
        "reorder" => "ordering",
        "drop_step" => "dropped_response",
        _ => "tail_truncation",
    }
}

#[derive(Serialize, Debug, Default, Clone)]
pub struct TypeScore {
    pub trajectories: usize,
    pub detected: usize,
    pub detection_rate: f64,
    /// Trajectories whose first differing step hash is at the injected step.
    pub localised_exact: usize,
    pub localised_exact_rate: f64,
}

#[derive(Serialize, Debug)]
pub struct FalseAlarm {
    pub unchanged_copies: usize,
    pub flagged: usize,
    pub false_alarm_rate: f64,
}

#[derive(Serialize, Debug)]
pub struct HashResult {
    pub by_drift_type: BTreeMap<String, TypeScore>,
    pub false_alarm: FalseAlarm,
    pub skipped_inapplicable: usize,
    pub trajectories: usize,
    pub turns: usize,
    pub seed: u64,
}

pub fn run(seed: u64, trajectories: usize, turns: usize) -> HashResult {
    let mut gen = Rng::new(seed);
    let mut mrng = Rng::new(seed ^ 0xD81F);
    let mut by: BTreeMap<String, TypeScore> = Default::default();
    let (mut skipped, mut flagged_clean) = (0usize, 0usize);
    for i in 0..trajectories {
        let t = generate(&mut gen, i, turns, 0.6);
        let orig = trajectory_hash(&t);
        if trajectory_hash(&t.clone()) != orig {
            flagged_clean += 1;
        }
        let kind = KINDS[i % KINDS.len()];
        let Some((m, named)) = mutate(&t, kind, &mut mrng) else {
            skipped += 1;
            continue;
        };
        let e = by.entry(drift_type(kind).to_string()).or_default();
        e.trajectories += 1;
        if trajectory_hash(&m) != orig {
            e.detected += 1;
        }
        if let Some(at) = named {
            let (a, b) = (step_hashes(&t), step_hashes(&m));
            if a.iter().zip(b.iter()).position(|(x, y)| x != y) == Some(at) {
                e.localised_exact += 1;
            }
        }
    }
    for s in by.values_mut() {
        let d = s.trajectories.max(1) as f64;
        s.detection_rate = s.detected as f64 / d;
        s.localised_exact_rate = s.localised_exact as f64 / d;
    }
    HashResult {
        by_drift_type: by,
        false_alarm: FalseAlarm {
            unchanged_copies: trajectories,
            flagged: flagged_clean,
            false_alarm_rate: flagged_clean as f64 / trajectories.max(1) as f64,
        },
        skipped_inapplicable: skipped,
        trajectories,
        turns,
        seed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_type_detected_and_no_false_alarm() {
        let r = run(7, 80, 40);
        for s in r.by_drift_type.values() {
            assert_eq!(s.detected, s.trajectories);
        }
        assert_eq!(r.by_drift_type.len(), 4);
        assert_eq!(r.false_alarm.flagged, 0);
        let bf = &r.by_drift_type["byte_flip"];
        assert_eq!(bf.localised_exact, bf.trajectories);
    }

    #[test]
    fn deterministic() {
        let a = run(7, 40, 30);
        let b = run(7, 40, 30);
        assert_eq!(a.by_drift_type["ordering"].detected, b.by_drift_type["ordering"].detected);
    }
}
