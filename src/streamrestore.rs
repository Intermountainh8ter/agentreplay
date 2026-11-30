//! Injection-depth sweep of replay divergence with and without restoring the
//! random-stream position.
//!
//! Each synthetic record has `turns` responses drawn uniformly from a
//! vocabulary of `vocab`. Turns before depth `d` are served from the record.
//! Every turn from `d` on is a continuation turn: the live run re-draws it
//! with probability `redraw_prob` from its own stream. A replay that restores
//! the stream position reuses the live stream; one that does not starts a
//! fresh stream at the replay's first continuation turn (same seed for every
//! unrestored replay, different from the live stream position). Divergence is
//! a difference in the chained trajectory hash. Model-free; synthetic.

use crate::chance::Rng;
use crate::{trajectory_hash, Step, Trajectory};
use serde::Serialize;

#[derive(Serialize, Debug, PartialEq)]
pub struct Interval {
    pub lo: f64,
    pub hi: f64,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Row {
    pub depth: usize,
    pub rate_without_restore: f64,
    pub ci95_without_restore: Interval,
    pub rate_with_restore: f64,
    pub unrestored_pair_agreement: f64,
    pub closed_form_without_restore: f64,
    pub closed_form_two_stream_posthoc: f64,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Divergence {
    pub rows: Vec<Row>,
    pub rate_without_restore_depth_100: Option<f64>,
    pub monotone_increasing_as_depth_falls: bool,
    pub max_rate_with_restore: f64,
}

#[derive(Serialize, Debug)]
pub struct StreamRestoreResult {
    pub divergence: Divergence,
    pub trajectories: usize,
    pub turns: usize,
    pub vocab: usize,
    pub redraw_prob: f64,
    pub bootstrap_resamples: usize,
    pub seed: u64,
}

pub const RESAMPLES: usize = 1000;

/// Closed form 1 - (1 - p(1-1/V))^(T-d).
pub fn closed_form(redraw: f64, vocab: usize, turns: usize, depth: usize) -> f64 {
    let miss = redraw * (1.0 - 1.0 / vocab as f64);
    1.0 - (1.0 - miss).powi(turns.saturating_sub(depth) as i32)
}

/// Post-hoc (not pre-registered): live and unrestored streams are independent,
/// so a turn agrees only if both outputs coincide:
/// 1 - (a^2 + (1-a)^2/(V-1))^(T-d) with a = 1 - p(1-1/V).
pub fn closed_form_two_stream(redraw: f64, vocab: usize, turns: usize, depth: usize) -> f64 {
    let a = 1.0 - redraw * (1.0 - 1.0 / vocab as f64);
    let agree = a * a + (1.0 - a) * (1.0 - a) / (vocab as f64 - 1.0);
    1.0 - agree.powi(turns.saturating_sub(depth) as i32)
}

fn build(id: usize, base: &[u64], depth: usize, stream: &mut Rng, redraw: f64, vocab: usize) -> Trajectory {
    let mut steps = Vec::with_capacity(base.len() * 2);
    for (j, &b) in base.iter().enumerate() {
        let out = if j >= depth && stream.unit() < redraw {
            stream.next_u64() % vocab as u64
        } else {
            b
        };
        steps.push(Step::LlmRequest { request_bytes: format!("turn {j}").into_bytes() });
        steps.push(Step::LlmResponse { response_bytes: out.to_string().into_bytes() });
    }
    Trajectory { run_id: format!("sr-{id}"), steps }
}

fn bootstrap(flags: &[bool], rng: &mut Rng) -> Interval {
    let n = flags.len();
    let mut rates: Vec<f64> = (0..RESAMPLES)
        .map(|_| {
            let hits = (0..n).filter(|_| flags[(rng.next_u64() % n as u64) as usize]).count();
            hits as f64 / n as f64
        })
        .collect();
    rates.sort_by(|a, b| a.partial_cmp(b).unwrap());
    Interval { lo: rates[RESAMPLES * 25 / 1000], hi: rates[RESAMPLES * 975 / 1000 - 1] }
}

pub fn run(
    seed: u64,
    trajectories: usize,
    turns: usize,
    redraw_prob: f64,
    vocab: usize,
    depths: &[usize],
) -> StreamRestoreResult {
    let mut rows = Vec::new();
    for (di, &depth) in depths.iter().enumerate() {
        let mut rng = Rng::new(seed.wrapping_add(di as u64 * 1_000_003));
        let mut boot = Rng::new(seed.wrapping_add(7_919 + di as u64));
        let (mut unres, mut res, mut pair) = (Vec::new(), 0usize, 0usize);
        for i in 0..trajectories {
            let base: Vec<u64> = (0..turns).map(|_| rng.next_u64() % vocab as u64).collect();
            let live_seed = rng.next_u64();
            let unres_seed = rng.next_u64();
            let live = build(i, &base, depth, &mut Rng::new(live_seed), redraw_prob, vocab);
            let restored = build(i, &base, depth, &mut Rng::new(live_seed), redraw_prob, vocab);
            let a = build(i, &base, depth, &mut Rng::new(unres_seed), redraw_prob, vocab);
            let b = build(i, &base, depth, &mut Rng::new(unres_seed), redraw_prob, vocab);
            let lh = trajectory_hash(&live);
            unres.push(trajectory_hash(&a) != lh);
            if trajectory_hash(&restored) != lh {
                res += 1;
            }
            if trajectory_hash(&a) == trajectory_hash(&b) {
                pair += 1;
            }
        }
        let n = trajectories as f64;
        rows.push(Row {
            depth,
            rate_without_restore: unres.iter().filter(|&&x| x).count() as f64 / n,
            ci95_without_restore: bootstrap(&unres, &mut boot),
            rate_with_restore: res as f64 / n,
            unrestored_pair_agreement: pair as f64 / n,
            closed_form_without_restore: closed_form(redraw_prob, vocab, turns, depth),
            closed_form_two_stream_posthoc: closed_form_two_stream(redraw_prob, vocab, turns, depth),
        });
    }
    let at100 = rows.iter().find(|r| r.depth == 100).map(|r| r.rate_without_restore);
    let mut sorted: Vec<&Row> = rows.iter().collect();
    sorted.sort_by(|a, b| b.depth.cmp(&a.depth));
    let monotone = sorted.windows(2).all(|w| w[1].rate_without_restore >= w[0].rate_without_restore);
    let max_res = rows.iter().map(|r| r.rate_with_restore).fold(0.0, f64::max);
    StreamRestoreResult {
        divergence: Divergence {
            rows,
            rate_without_restore_depth_100: at100,
            monotone_increasing_as_depth_falls: monotone,
            max_rate_with_restore: max_res,
        },
        trajectories,
        turns,
        vocab,
        redraw_prob,
        bootstrap_resamples: RESAMPLES,
        seed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restored_never_diverges() {
        let r = run(7, 40, 60, 0.05, 8, &[0, 30, 60]);
        assert_eq!(r.divergence.max_rate_with_restore, 0.0);
    }

    #[test]
    fn depth_at_end_has_no_divergence() {
        let r = run(7, 40, 60, 0.05, 8, &[60]);
        assert_eq!(r.divergence.rows[0].rate_without_restore, 0.0);
    }

    #[test]
    fn earlier_injection_diverges_more() {
        let r = run(7, 100, 60, 0.05, 8, &[0, 55]);
        assert!(r.divergence.rows[0].rate_without_restore > r.divergence.rows[1].rate_without_restore);
        assert_eq!(r.divergence.rows[0].unrestored_pair_agreement, 1.0);
    }

    #[test]
    fn closed_form_value() {
        assert!((closed_form(0.05, 8, 120, 100) - 0.591).abs() < 0.002);
        assert_eq!(closed_form(0.05, 8, 120, 120), 0.0);
        assert!((closed_form_two_stream(0.05, 8, 120, 100) - 0.832).abs() < 0.002);
    }

    #[test]
    fn deterministic_for_seed() {
        let a = run(3, 20, 30, 0.05, 8, &[0, 20]);
        let b = run(3, 20, 30, 0.05, 8, &[0, 20]);
        assert_eq!(a.divergence, b.divergence);
    }
}
