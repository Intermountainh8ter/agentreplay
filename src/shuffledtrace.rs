//! Shuffled-trace cut-point replay. The first `cut` turns are served from the
//! record; the tail is served from the next trajectory's recorded responses
//! (matching the call share, unlike a 0.5 random stub). Model-free; synthetic.

use crate::chance::{derive_assertions, generate, Rng, CALL};
use serde::Serialize;
use std::collections::BTreeMap;

/// True when serving `donor`'s presence sequence from `cut` differs from `suite`.
pub fn diverges(suite: &[(Vec<u8>, bool)], donor: &[(Vec<u8>, bool)], cut: usize) -> bool {
    suite
        .iter()
        .zip(donor.iter())
        .skip(cut)
        .any(|(a, b)| a.1 != b.1)
}

#[derive(Serialize, Debug)]
pub struct ShuffledResult {
    pub shuffled_divergence_share: BTreeMap<String, f64>,
    pub closed_form: BTreeMap<String, f64>,
    pub cuts: Vec<usize>,
    pub trajectories: usize,
    pub turns: usize,
    pub call_share: f64,
    pub seed: u64,
}

pub fn run(
    seed: u64,
    trajectories: usize,
    turns: usize,
    call_share: f64,
    cuts: &[usize],
) -> ShuffledResult {
    let mut gen = Rng::new(seed);
    let suites: Vec<_> = (0..trajectories)
        .map(|i| derive_assertions(&generate(&mut gen, i, turns, call_share)))
        .collect();
    let mismatch = 2.0 * call_share * (1.0 - call_share);
    let mut share = BTreeMap::new();
    let mut closed = BTreeMap::new();
    for &cut in cuts {
        let n = (0..trajectories)
            .filter(|&i| diverges(&suites[i], &suites[(i + 1) % trajectories], cut))
            .count();
        share.insert(cut.to_string(), n as f64 / trajectories as f64);
        closed.insert(
            cut.to_string(),
            1.0 - (1.0 - mismatch).powi(turns.saturating_sub(cut) as i32),
        );
    }
    let _ = CALL;
    ShuffledResult {
        shuffled_divergence_share: share,
        closed_form: closed,
        cuts: cuts.to_vec(),
        trajectories,
        turns,
        call_share,
        seed,
    }
}
