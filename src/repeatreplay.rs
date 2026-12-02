//! Repeat-replay stability. Each synthetic trajectory is replayed `repeats`
//! times against the recorded endpoint and against a stub that re-draws a
//! response with probability `redraw_prob` (uniform over `vocab` values, one
//! of which is the recorded bytes). Reports the share of trajectories whose
//! replays are all byte-identical to the record. Model-free; synthetic.

use crate::chance::{generate, Rng};
use crate::{replay, RecordedEndpoint, ReplayEndpoint};
use serde::Serialize;

/// Wraps the recorded endpoint; with probability `p` re-draws the response.
pub struct RedrawEndpoint<'a> {
    inner: RecordedEndpoint,
    rng: &'a mut Rng,
    p: f64,
    vocab: u64,
}

impl ReplayEndpoint for RedrawEndpoint<'_> {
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
pub struct ReplayStats {
    /// Share of trajectories whose replays against the recorded endpoint are
    /// all byte-identical to the record.
    pub byte_identical_share: f64,
    pub redraw_stub_byte_identical_share: f64,
    pub redraw_stub_closed_form: f64,
    pub model_calls: usize,
}

#[derive(Serialize, Debug)]
pub struct RepeatResult {
    pub replay: ReplayStats,
    pub trajectories: usize,
    pub turns: usize,
    pub repeats: usize,
    pub redraw_prob: f64,
    pub vocab: u64,
    pub seed: u64,
}

pub fn run(
    seed: u64,
    trajectories: usize,
    turns: usize,
    repeats: usize,
    redraw_prob: f64,
    vocab: u64,
) -> RepeatResult {
    let mut gen = Rng::new(seed);
    let mut stub_rng = Rng::new(seed ^ 0xA5A5_5A5A);
    let (mut rec_ok, mut stub_ok) = (0usize, 0usize);
    for i in 0..trajectories {
        let t = generate(&mut gen, i, turns, 0.6);
        if (0..repeats).all(|_| replay(&t, &mut RecordedEndpoint::from_trajectory(&t)).reproducible) {
            rec_ok += 1;
        }
        let ok = (0..repeats).all(|_| {
            let mut ep = RedrawEndpoint {
                inner: RecordedEndpoint::from_trajectory(&t),
                rng: &mut stub_rng,
                p: redraw_prob,
                vocab,
            };
            replay(&t, &mut ep).reproducible
        });
        if ok {
            stub_ok += 1;
        }
    }
    let n = trajectories.max(1) as f64;
    let per = 1.0 - redraw_prob * (vocab as f64 - 1.0) / vocab as f64;
    RepeatResult {
        replay: ReplayStats {
            byte_identical_share: rec_ok as f64 / n,
            redraw_stub_byte_identical_share: stub_ok as f64 / n,
            redraw_stub_closed_form: per.powi((turns * repeats) as i32),
            model_calls: 0,
        },
        trajectories,
        turns,
        repeats,
        redraw_prob,
        vocab,
        seed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recorded_endpoint_is_always_identical() {
        let r = run(7, 20, 30, 5, 0.0, 8);
        assert_eq!(r.replay.byte_identical_share, 1.0);
        assert_eq!(r.replay.redraw_stub_byte_identical_share, 1.0);
    }

    #[test]
    fn certain_redraw_breaks_replays() {
        let r = run(7, 20, 30, 5, 1.0, 8);
        assert_eq!(r.replay.byte_identical_share, 1.0);
        assert!(r.replay.redraw_stub_byte_identical_share < 0.1);
    }

    #[test]
    fn deterministic_for_a_seed() {
        let a = run(3, 10, 20, 4, 0.01, 8);
        let b = run(3, 10, 20, 4, 0.01, 8);
        assert_eq!(a.replay.redraw_stub_byte_identical_share, b.replay.redraw_stub_byte_identical_share);
    }
}
