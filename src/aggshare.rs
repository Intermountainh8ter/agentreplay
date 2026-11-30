//! Aggregate-agreement versus exact-match. One response byte is flipped in a
//! seeded share of synthetic trajectories. Per-step comparison without early
//! stop gives corpus-level step agreement; per-trajectory exact match and the
//! chained trajectory hash give the stricter views. Model-free; synthetic data.

use crate::chance::{generate, Rng};
use crate::{trajectory_hash, Step, Trajectory};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Row {
    pub perturbed_trajectories: usize,
    pub step_agreement: f64,
    pub exact_match: f64,
    pub step_agreement_minus_exact_match: f64,
    pub hash_flagged: usize,
    pub hash_detection: f64,
    pub hash_false_alarm: f64,
}

#[derive(Serialize, Debug)]
pub struct AggShareResult {
    pub gap: BTreeMap<String, Row>,
    pub responses_per_trajectory: usize,
    pub trajectories: usize,
    pub turns: usize,
    pub call_share: f64,
    pub seed: u64,
}

fn responses(t: &Trajectory) -> Vec<&Vec<u8>> {
    t.steps
        .iter()
        .filter_map(|s| if let Step::LlmResponse { response_bytes } = s { Some(response_bytes) } else { None })
        .collect()
}

/// Flip one byte of a random LlmResponse; `None` if the trajectory has none.
fn perturb(t: &Trajectory, rng: &mut Rng) -> Option<Trajectory> {
    let idx: Vec<usize> = t
        .steps
        .iter()
        .enumerate()
        .filter(|(_, s)| matches!(s, Step::LlmResponse { .. }))
        .map(|(i, _)| i)
        .collect();
    if idx.is_empty() {
        return None;
    }
    let at = idx[(rng.next_u64() % idx.len() as u64) as usize];
    let mut m = t.clone();
    if let Step::LlmResponse { response_bytes } = &mut m.steps[at] {
        if response_bytes.is_empty() {
            response_bytes.push(1);
        } else {
            response_bytes[0] ^= 1;
        }
    }
    Some(m)
}

pub fn run(seed: u64, trajectories: usize, turns: usize, call_share: f64, shares: &[f64]) -> AggShareResult {
    let mut gen = Rng::new(seed);
    let records: Vec<Trajectory> = (0..trajectories).map(|i| generate(&mut gen, i, turns, call_share)).collect();
    let per = records.first().map(|t| responses(t).len()).unwrap_or(0);
    let mut gap = BTreeMap::new();
    for &share in shares {
        let mut rng = Rng::new(seed ^ 0xA667);
        // Seeded Fisher-Yates; the first k indices are the perturbed set.
        let mut order: Vec<usize> = (0..trajectories).collect();
        for i in (1..order.len()).rev() {
            let j = (rng.next_u64() % (i as u64 + 1)) as usize;
            order.swap(i, j);
        }
        let k = (share * trajectories as f64).round() as usize;
        let mut chosen = vec![false; trajectories];
        for &i in order.iter().take(k) {
            chosen[i] = true;
        }
        let (mut agree, mut total, mut exact) = (0usize, 0usize, 0usize);
        let (mut flagged_true, mut flagged_false) = (0usize, 0usize);
        for (i, t) in records.iter().enumerate() {
            let served = if chosen[i] { perturb(t, &mut rng).unwrap_or_else(|| t.clone()) } else { t.clone() };
            let (a, b) = (responses(t), responses(&served));
            total += a.len();
            agree += a.iter().zip(b.iter()).filter(|(x, y)| x == y).count();
            exact += (a == b) as usize;
            if trajectory_hash(t) != trajectory_hash(&served) {
                if chosen[i] { flagged_true += 1 } else { flagged_false += 1 }
            }
        }
        let n = trajectories.max(1) as f64;
        let sa = agree as f64 / total.max(1) as f64;
        let em = exact as f64 / n;
        gap.insert(
            format!("share_{share}"),
            Row {
                perturbed_trajectories: k,
                step_agreement: sa,
                exact_match: em,
                step_agreement_minus_exact_match: sa - em,
                hash_flagged: flagged_true + flagged_false,
                hash_detection: if k == 0 { 1.0 } else { flagged_true as f64 / k as f64 },
                hash_false_alarm: flagged_false as f64 / (trajectories - k).max(1) as f64,
            },
        );
    }
    AggShareResult { gap, responses_per_trajectory: per, trajectories, turns, call_share, seed }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_share_is_perfect() {
        let r = run(7, 20, 30, 0.6, &[0.0]);
        let row = &r.gap["share_0"];
        assert_eq!(row.step_agreement, 1.0);
        assert_eq!(row.exact_match, 1.0);
        assert_eq!(row.hash_flagged, 0);
    }

    #[test]
    fn hash_flags_exactly_perturbed_and_gap_positive() {
        let r = run(7, 50, 40, 0.6, &[0.1, 0.5]);
        for row in r.gap.values() {
            assert_eq!(row.hash_detection, 1.0);
            assert_eq!(row.hash_false_alarm, 0.0);
            assert_eq!(row.hash_flagged, row.perturbed_trajectories);
            assert!(row.step_agreement_minus_exact_match > 0.0);
        }
        assert_eq!(r.gap["share_0.1"].exact_match, 0.9);
    }

    #[test]
    fn deterministic() {
        let a = run(7, 20, 30, 0.6, &[0.25]);
        let b = run(7, 20, 30, 0.6, &[0.25]);
        assert_eq!(a.gap, b.gap);
    }
}
