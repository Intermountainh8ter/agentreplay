//! Drift-detector score. One seeded mutation per synthetic trajectory (byte
//! flip, adjacent response reorder, dropped response, tail truncation) is
//! replayed against an endpoint built from the unmutated record. Reports how
//! often `replay` flags drift and how often it names the injected step.
//! Model-free; synthetic data.

use crate::chance::{generate, Rng};
use crate::{replay, RecordedEndpoint, Step, Trajectory};
use serde::Serialize;

pub const KINDS: [&str; 4] = ["byte_flip", "reorder", "drop_step", "truncate"];

fn response_indices(t: &Trajectory) -> Vec<usize> {
    (0..t.steps.len())
        .filter(|&i| matches!(t.steps[i], Step::LlmResponse { .. }))
        .collect()
}

/// Apply one mutation. Returns the mutated trajectory and the step index the
/// mutation names (`None` for truncation, which has no step to name), or
/// `None` if the mutation does not apply to this trajectory.
pub fn mutate(t: &Trajectory, kind: &str, rng: &mut Rng) -> Option<(Trajectory, Option<usize>)> {
    let resp = response_indices(t);
    let mut m = t.clone();
    match kind {
        "byte_flip" => {
            let at = *resp.get((rng.next_u64() % resp.len().max(1) as u64) as usize)?;
            if let Step::LlmResponse { response_bytes } = &mut m.steps[at] {
                let b = (rng.next_u64() % response_bytes.len().max(1) as u64) as usize;
                *response_bytes.get_mut(b)? ^= 0x01;
            }
            Some((m, Some(at)))
        }
        "reorder" => {
            let pairs: Vec<usize> = resp
                .windows(2)
                .filter(|w| t.steps[w[0]] != t.steps[w[1]])
                .map(|w| w[0])
                .collect();
            let k = (rng.next_u64() % pairs.len().max(1) as u64) as usize;
            let a = *pairs.get(k)?;
            let b = resp[resp.iter().position(|&x| x == a)? + 1];
            m.steps.swap(a, b);
            Some((m, Some(a)))
        }
        "drop_step" => {
            let at = *resp.get((rng.next_u64() % resp.len().max(1) as u64) as usize)?;
            m.steps.remove(at);
            Some((m, Some(at)))
        }
        "truncate" => {
            let cut = 1 + (rng.next_u64() % (t.steps.len() as u64 - 1)) as usize;
            m.steps.truncate(cut);
            Some((m, None))
        }
        _ => None,
    }
}

#[derive(Serialize, Debug, Default, Clone)]
pub struct KindScore {
    pub trajectories: usize,
    pub flagged: usize,
    pub named_exact: usize,
    pub flagged_rate: f64,
    pub named_exact_rate: f64,
}

#[derive(Serialize, Debug)]
pub struct Detection {
    pub named_step_exact_rate: f64,
    pub flagged_rate: f64,
    pub named_exact: usize,
    pub flagged: usize,
    pub mutated_trajectories: usize,
}

#[derive(Serialize, Debug)]
pub struct DriftResult {
    pub detection: Detection,
    pub by_kind: std::collections::BTreeMap<String, KindScore>,
    pub skipped_inapplicable: usize,
    pub trajectories: usize,
    pub turns: usize,
    pub seed: u64,
}

pub fn run(seed: u64, trajectories: usize, turns: usize) -> DriftResult {
    let mut gen = Rng::new(seed);
    let mut mrng = Rng::new(seed ^ 0xD81F);
    let mut by: std::collections::BTreeMap<String, KindScore> = Default::default();
    let mut skipped = 0usize;
    for i in 0..trajectories {
        let t = generate(&mut gen, i, turns, 0.6);
        let kind = KINDS[i % KINDS.len()];
        let Some((m, named)) = mutate(&t, kind, &mut mrng) else {
            skipped += 1;
            continue;
        };
        let mut ep = RecordedEndpoint::from_trajectory(&t);
        let r = replay(&m, &mut ep);
        let e = by.entry(kind.to_string()).or_default();
        e.trajectories += 1;
        if let Some(d) = &r.first_divergence {
            e.flagged += 1;
            if Some(d.step_index) == named {
                e.named_exact += 1;
            }
        }
    }
    let (mut n, mut f, mut x) = (0, 0, 0);
    for s in by.values_mut() {
        let d = s.trajectories.max(1) as f64;
        s.flagged_rate = s.flagged as f64 / d;
        s.named_exact_rate = s.named_exact as f64 / d;
        n += s.trajectories;
        f += s.flagged;
        x += s.named_exact;
    }
    let d = n.max(1) as f64;
    DriftResult {
        detection: Detection {
            named_step_exact_rate: x as f64 / d,
            flagged_rate: f as f64 / d,
            named_exact: x,
            flagged: f,
            mutated_trajectories: n,
        },
        by_kind: by,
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
    fn byte_flip_named_exactly_and_truncation_missed() {
        let r = run(7, 80, 40);
        assert_eq!(r.by_kind["byte_flip"].named_exact, r.by_kind["byte_flip"].trajectories);
        assert_eq!(r.by_kind["truncate"].flagged, 0);
        assert!(r.detection.named_step_exact_rate < 1.0);
    }

    #[test]
    fn deterministic() {
        let a = run(7, 40, 30);
        let b = run(7, 40, 30);
        assert_eq!(a.detection.named_exact, b.detection.named_exact);
    }
}
