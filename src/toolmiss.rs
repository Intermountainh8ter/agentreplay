//! Tool-mutation miss rate. Seeded mutations that leave every `LlmResponse`
//! byte-identical (flip one byte of a `ToolCall` argument, flip one byte of a
//! `ToolResult`, delete one `ToolCall` with its `ToolResult`) are scored
//! against three detectors: the replay walk against the recorded responses,
//! the tool-call-presence assertion suite, and the chained trajectory hash.
//! A no-mutation row gives each detector's false-alarm rate. Model-free;
//! synthetic data.

use crate::chance::{derive_assertions, generate, Rng};
use crate::{replay, trajectory_hash, RecordedEndpoint, Step, Trajectory};
use serde::Serialize;

pub const KINDS: [&str; 3] = ["arg_change", "result_change", "deleted_call"];

#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct Rates {
    pub arg_change: f64,
    pub result_change: f64,
    pub deleted_call: f64,
}

#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct Detectors<T> {
    pub replay_walk: T,
    pub presence_assertion: T,
    pub trajectory_hash: T,
}

#[derive(Serialize, Debug)]
pub struct ToolMissResult {
    pub miss_rate: Detectors<Rates>,
    pub missed: Detectors<[usize; 3]>,
    pub per_kind_trajectories: usize,
    pub false_alarm_rate: Detectors<f64>,
    pub unchanged_copies: usize,
    pub trajectories: usize,
    pub turns: usize,
    pub call_share: f64,
    pub seed: u64,
}

fn flip(b: &mut Vec<u8>) {
    if b.is_empty() {
        b.push(1);
    } else {
        b[0] ^= 1;
    }
}

/// Apply `kind` to a random applicable step; `None` when no ToolCall exists.
pub fn mutate(t: &Trajectory, kind: &str, rng: &mut Rng) -> Option<Trajectory> {
    let calls: Vec<usize> = t
        .steps
        .iter()
        .enumerate()
        .filter(|(_, s)| matches!(s, Step::ToolCall { .. }))
        .map(|(i, _)| i)
        .collect();
    if calls.is_empty() {
        return None;
    }
    let at = calls[(rng.next_u64() % calls.len() as u64) as usize];
    let mut m = t.clone();
    match kind {
        "arg_change" => {
            if let Step::ToolCall { args_bytes, .. } = &mut m.steps[at] {
                flip(args_bytes);
            }
        }
        "result_change" => {
            if let Some(Step::ToolResult { result_bytes, .. }) = m.steps.get_mut(at + 1) {
                flip(result_bytes);
            } else {
                return None;
            }
        }
        _ => {
            if matches!(m.steps.get(at + 1), Some(Step::ToolResult { .. })) {
                m.steps.drain(at..=at + 1);
            } else {
                m.steps.remove(at);
            }
        }
    }
    Some(m)
}

/// (replay walk flags, presence assertions flag, hash flags) for `m` against record `t`.
fn detect(t: &Trajectory, m: &Trajectory) -> [bool; 3] {
    let mut ep = RecordedEndpoint::from_trajectory(t);
    let walk = !replay(m, &mut ep).reproducible;
    let presence = derive_assertions(m) != derive_assertions(t);
    let hash = trajectory_hash(m) != trajectory_hash(t);
    [walk, presence, hash]
}

pub fn run(seed: u64, trajectories: usize, turns: usize, call_share: f64) -> ToolMissResult {
    let mut gen = Rng::new(seed);
    let mut mrng = Rng::new(seed ^ 0x7001);
    let mut missed = [[0usize; 3]; 3]; // [detector][kind]
    let mut applied = [0usize; 3];
    let mut clean = [0usize; 3];
    for i in 0..trajectories {
        let t = generate(&mut gen, i, turns, call_share);
        let c = detect(&t, &t.clone());
        for d in 0..3 {
            clean[d] += c[d] as usize;
        }
        for (k, kind) in KINDS.iter().enumerate() {
            if let Some(m) = mutate(&t, kind, &mut mrng) {
                applied[k] += 1;
                let f = detect(&t, &m);
                for d in 0..3 {
                    if !f[d] {
                        missed[d][k] += 1;
                    }
                }
            }
        }
    }
    let rates = |d: usize| Rates {
        arg_change: missed[d][0] as f64 / applied[0].max(1) as f64,
        result_change: missed[d][1] as f64 / applied[1].max(1) as f64,
        deleted_call: missed[d][2] as f64 / applied[2].max(1) as f64,
    };
    let fa = |d: usize| clean[d] as f64 / trajectories.max(1) as f64;
    ToolMissResult {
        miss_rate: Detectors { replay_walk: rates(0), presence_assertion: rates(1), trajectory_hash: rates(2) },
        missed: Detectors { replay_walk: missed[0], presence_assertion: missed[1], trajectory_hash: missed[2] },
        per_kind_trajectories: applied.iter().copied().min().unwrap_or(0),
        false_alarm_rate: Detectors { replay_walk: fa(0), presence_assertion: fa(1), trajectory_hash: fa(2) },
        unchanged_copies: trajectories,
        trajectories,
        turns,
        call_share,
        seed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn miss_pattern_and_no_false_alarm() {
        let r = run(7, 50, 40, 0.6);
        assert_eq!(r.miss_rate.replay_walk, Rates { arg_change: 1.0, result_change: 1.0, deleted_call: 1.0 });
        assert_eq!(r.miss_rate.presence_assertion, Rates { arg_change: 1.0, result_change: 1.0, deleted_call: 0.0 });
        assert_eq!(r.miss_rate.trajectory_hash, Rates::default());
        assert_eq!(r.false_alarm_rate, Detectors::<f64>::default());
    }

    #[test]
    fn deterministic() {
        let a = run(7, 20, 30, 0.6);
        let b = run(7, 20, 30, 0.6);
        assert_eq!(a.missed, b.missed);
    }

    #[test]
    fn no_calls_means_no_mutation() {
        let mut g = Rng::new(1);
        let t = generate(&mut g, 0, 5, 0.0);
        assert!(mutate(&t, "arg_change", &mut Rng::new(2)).is_none());
    }
}
