//! State-diff replay fidelity. Every tool call of a synthetic trajectory writes
//! one of `keys` keys. A replay stub reproduces every response byte but
//! corrupts each state write with probability `corrupt_prob`. Fidelity is
//! scored by output bytes, by final state, and by any-write divergence.
//! Model-free; synthetic.

use crate::chance::{derive_assertions, generate, Rng};
use serde::Serialize;

#[derive(Serialize, Debug)]
pub struct StatediffResult {
    pub statediff: Statediff,
    pub closed_form_state_mismatch_rate: f64,
    pub closed_form_any_write_rate: f64,
    pub trajectories: usize,
    pub turns: usize,
    pub call_share: f64,
    pub keys: usize,
    pub corrupt_prob: f64,
    pub seed: u64,
}

#[derive(Serialize, Debug)]
pub struct Statediff {
    pub output_mismatch_rate: f64,
    pub output_match_state_mismatch_rate: f64,
    pub any_write_divergence_rate: f64,
}

/// Per trajectory: (output differs, final state differs, any write corrupted).
/// The stub's response bytes are the record's, so output never differs.
pub fn score(rng: &mut Rng, calls: usize, keys: usize, p: f64) -> (bool, bool, bool) {
    // true = last write to key was corrupted; None = key never written.
    let mut last: Vec<Option<bool>> = vec![None; keys];
    let mut any = false;
    for _ in 0..calls {
        let k = (rng.next_u64() % keys as u64) as usize;
        let bad = rng.unit() < p;
        any |= bad;
        last[k] = Some(bad);
    }
    let state = last.iter().any(|x| *x == Some(true));
    (false, state, any)
}

pub fn run(
    seed: u64,
    trajectories: usize,
    turns: usize,
    call_share: f64,
    keys: usize,
    corrupt_prob: f64,
) -> StatediffResult {
    let mut gen = Rng::new(seed);
    let mut stub = Rng::new(seed ^ 0xA5A5_5A5A);
    let (mut out_bad, mut state_bad, mut any_bad) = (0usize, 0usize, 0usize);
    let mut calls_total = 0usize;
    for i in 0..trajectories {
        let t = generate(&mut gen, i, turns, call_share);
        let calls = derive_assertions(&t).iter().filter(|a| a.1).count();
        calls_total += calls;
        let (o, s, a) = score(&mut stub, calls, keys, corrupt_prob);
        out_bad += o as usize;
        state_bad += (s && !o) as usize;
        any_bad += a as usize;
    }
    let n = trajectories as f64;
    let mean_calls = calls_total as f64 / n;
    StatediffResult {
        statediff: Statediff {
            output_mismatch_rate: out_bad as f64 / n,
            output_match_state_mismatch_rate: state_bad as f64 / n,
            any_write_divergence_rate: any_bad as f64 / n,
        },
        closed_form_state_mismatch_rate: 1.0 - (1.0 - corrupt_prob).powi(keys as i32),
        closed_form_any_write_rate: 1.0 - (1.0 - corrupt_prob).powf(mean_calls),
        trajectories,
        turns,
        call_share,
        keys,
        corrupt_prob,
        seed,
    }
}
