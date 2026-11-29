//! Recorded-share sweep for cut-point replay at a fixed boundary share.
//!
//! Each synthetic record has `turns` responses drawn uniformly from a
//! vocabulary of `vocab`. A turn is a boundary turn with probability
//! `boundary_share`; a boundary turn is captured in the record with
//! probability `recorded` and then served from it. An uncaptured boundary turn
//! re-draws its response with probability `redraw_prob` (uniform over the
//! vocabulary). Other turns are served from the record. A replay passes only
//! if every turn matches. Model-free; synthetic.

use crate::chance::Rng;
use serde::Serialize;

#[derive(Serialize, Debug, PartialEq)]
pub struct Row {
    pub recorded_share: f64,
    pub exact_match_rate: f64,
    pub closed_form: f64,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Replay {
    pub rows: Vec<Row>,
    pub exact_match_at_half_recorded: Option<f64>,
    pub monotone_non_increasing_as_recorded_falls: bool,
}

#[derive(Serialize, Debug)]
pub struct RecordedShareResult {
    pub replay: Replay,
    pub trajectories: usize,
    pub turns: usize,
    pub vocab: usize,
    pub redraw_prob: f64,
    pub boundary_share: f64,
    pub seed: u64,
}

/// Closed form (1 - s(1-r)p(1-1/V))^T for trajectory-level exact match.
pub fn closed_form(boundary: f64, recorded: f64, redraw: f64, vocab: usize, turns: usize) -> f64 {
    let miss = boundary * (1.0 - recorded) * redraw * (1.0 - 1.0 / vocab as f64);
    (1.0 - miss).powi(turns as i32)
}

pub fn run(
    seed: u64,
    trajectories: usize,
    turns: usize,
    vocab: usize,
    redraw_prob: f64,
    boundary_share: f64,
    recorded_shares: &[f64],
) -> RecordedShareResult {
    let mut rows = Vec::new();
    for (si, &rec_share) in recorded_shares.iter().enumerate() {
        let mut rng = Rng::new(seed.wrapping_add(si as u64 * 1_000_003));
        let mut ok_n = 0usize;
        for _ in 0..trajectories {
            let mut ok = true;
            for _ in 0..turns {
                let r = rng.next_u64() % vocab as u64;
                let boundary = rng.unit() < boundary_share;
                let captured = boundary && rng.unit() < rec_share;
                let redraw = boundary && !captured && rng.unit() < redraw_prob;
                let out = if redraw { rng.next_u64() % vocab as u64 } else { r };
                if out != r {
                    ok = false;
                }
            }
            if ok {
                ok_n += 1;
            }
        }
        rows.push(Row {
            recorded_share: rec_share,
            exact_match_rate: ok_n as f64 / trajectories as f64,
            closed_form: closed_form(boundary_share, rec_share, redraw_prob, vocab, turns),
        });
    }
    let half = rows
        .iter()
        .find(|r| (r.recorded_share - 0.5).abs() < 1e-12)
        .map(|r| r.exact_match_rate);
    // Rows are in the order given; monotone as recorded share falls.
    let mut sorted: Vec<&Row> = rows.iter().collect();
    sorted.sort_by(|a, b| b.recorded_share.partial_cmp(&a.recorded_share).unwrap());
    let monotone = sorted
        .windows(2)
        .all(|w| w[1].exact_match_rate <= w[0].exact_match_rate);
    RecordedShareResult {
        replay: Replay {
            rows,
            exact_match_at_half_recorded: half,
            monotone_non_increasing_as_recorded_falls: monotone,
        },
        trajectories,
        turns,
        vocab,
        redraw_prob,
        boundary_share,
        seed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fully_recorded_is_exact() {
        let r = run(7, 50, 60, 8, 0.5, 0.2, &[1.0]);
        assert_eq!(r.replay.rows[0].exact_match_rate, 1.0);
    }

    #[test]
    fn nothing_recorded_is_below_fully_recorded() {
        let r = run(7, 100, 60, 8, 0.5, 0.2, &[0.0, 1.0]);
        assert!(r.replay.rows[0].exact_match_rate < r.replay.rows[1].exact_match_rate);
    }

    #[test]
    fn closed_form_matches_endpoints() {
        assert_eq!(closed_form(0.05, 1.0, 0.5, 8, 120), 1.0);
        let c = closed_form(0.05, 0.5, 0.5, 8, 120);
        assert!((c - 0.27).abs() < 0.01);
    }

    #[test]
    fn deterministic_for_seed() {
        let a = run(3, 20, 30, 8, 0.5, 0.1, &[0.0, 0.5]);
        let b = run(3, 20, 30, 8, 0.5, 0.1, &[0.0, 0.5]);
        assert_eq!(a.replay, b.replay);
    }
}
