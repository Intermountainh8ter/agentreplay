//! Hidden divergence under a terminal pass flag. Each synthetic trajectory is
//! replayed against a stub that re-draws each response with probability
//! `redraw_prob` (uniform over `vocab` values, one of which is the recorded
//! bytes), a stand-in for cache-state noise. In the synthetic model the
//! terminal pass flag is decided by the final response alone: the replay
//! passes iff the final response matches the record. Reports the share of
//! diverged trajectories (any response differs) whose pass flag still
//! matches the record. Model-free; synthetic.

use crate::chance::{generate, Rng};
use crate::{RecordedEndpoint, ReplayEndpoint, Step};
use serde::Serialize;

struct Redraw<'a> {
    inner: RecordedEndpoint,
    rng: &'a mut Rng,
    p: f64,
    vocab: u64,
}

impl ReplayEndpoint for Redraw<'_> {
    fn invoke(&mut self, req: &[u8]) -> Vec<u8> {
        let rec = self.inner.invoke(req);
        if self.rng.unit() < self.p {
            let k = self.rng.next_u64() % self.vocab;
            if k != 0 {
                return format!("alt{k}").into_bytes();
            }
        }
        rec
    }
}

#[derive(Serialize, Debug)]
pub struct Summary {
    /// Diverged trajectories whose terminal pass flag equals the record's,
    /// divided by diverged trajectories (0.0 when none diverged).
    pub hidden_divergence_fraction: f64,
    pub diverged_trajectories: usize,
    pub diverged_pass_flag_matches: usize,
    pub diverged_share: f64,
}

#[derive(Serialize, Debug)]
pub struct HiddenResult {
    pub summary: Summary,
    pub trajectories: usize,
    pub turns: usize,
    pub call_share: f64,
    pub redraw_prob: f64,
    pub vocab: u64,
    pub seed: u64,
    pub model_calls: usize,
}

pub fn run(
    seed: u64,
    trajectories: usize,
    turns: usize,
    call_share: f64,
    redraw_prob: f64,
    vocab: u64,
) -> HiddenResult {
    let mut gen = Rng::new(seed);
    let mut stub_rng = Rng::new(seed ^ 0xA5A5_5A5A);
    let (mut diverged, mut hidden) = (0usize, 0usize);
    for i in 0..trajectories {
        let t = generate(&mut gen, i, turns, call_share);
        let recorded: Vec<&Vec<u8>> = t
            .steps
            .iter()
            .filter_map(|s| match s {
                Step::LlmResponse { response_bytes } => Some(response_bytes),
                _ => None,
            })
            .collect();
        let mut ep = Redraw {
            inner: RecordedEndpoint::from_trajectory(&t),
            rng: &mut stub_rng,
            p: redraw_prob,
            vocab: vocab.max(1),
        };
        let got: Vec<Vec<u8>> = t
            .steps
            .iter()
            .filter_map(|s| match s {
                Step::LlmRequest { request_bytes } => Some(ep.invoke(request_bytes)),
                _ => None,
            })
            .collect();
        let any_diff = got.iter().zip(&recorded).any(|(a, b)| a != *b);
        if any_diff {
            diverged += 1;
            let pass_same = match (got.last(), recorded.last()) {
                (Some(a), Some(b)) => a == *b,
                _ => true,
            };
            if pass_same {
                hidden += 1;
            }
        }
    }
    HiddenResult {
        summary: Summary {
            hidden_divergence_fraction: if diverged == 0 { 0.0 } else { hidden as f64 / diverged as f64 },
            diverged_trajectories: diverged,
            diverged_pass_flag_matches: hidden,
            diverged_share: diverged as f64 / trajectories.max(1) as f64,
        },
        trajectories,
        turns,
        call_share,
        redraw_prob,
        vocab,
        seed,
        model_calls: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_redraw_means_no_divergence() {
        let r = run(3, 20, 30, 0.6, 0.0, 8);
        assert_eq!(r.summary.diverged_trajectories, 0);
        assert_eq!(r.summary.hidden_divergence_fraction, 0.0);
    }

    #[test]
    fn certain_redraw_diverges_and_fails_pass_flag_mostly() {
        let r = run(3, 50, 30, 0.6, 1.0, 8);
        assert_eq!(r.summary.diverged_trajectories, 50);
        assert!(r.summary.hidden_divergence_fraction < 0.5);
    }

    #[test]
    fn deterministic_for_a_seed() {
        let a = run(7, 30, 40, 0.6, 0.01, 8);
        let b = run(7, 30, 40, 0.6, 0.01, 8);
        assert_eq!(a.summary.diverged_trajectories, b.summary.diverged_trajectories);
        assert_eq!(a.summary.diverged_pass_flag_matches, b.summary.diverged_pass_flag_matches);
    }
}
