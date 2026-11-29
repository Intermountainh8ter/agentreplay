//! Boundary-share sweep for cut-point replay against a constant-output row.
//!
//! Each synthetic record has `turns` responses drawn uniformly from a
//! vocabulary of `vocab`. A turn is a boundary turn with probability `share`;
//! on replay a boundary turn re-draws its response with probability
//! `redraw_prob` (uniform over the vocabulary), other turns are served from
//! the record. The constant-output row always answers response 0. A replay
//! passes only if every turn matches. Model-free; synthetic.

use crate::chance::Rng;
use serde::Serialize;

#[derive(Serialize, Debug, PartialEq)]
pub struct Row {
    pub boundary_share: f64,
    pub cutpoint_exact_match_rate: f64,
    pub constant_exact_match_rate: f64,
    pub cutpoint_at_or_below_constant: bool,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Replay {
    pub rows: Vec<Row>,
    /// Smallest share where cut-point exact match <= constant-output row;
    /// null when no share on the grid reaches it.
    pub indistinguishable_boundary_share: Option<f64>,
    pub monotone_non_increasing: bool,
}

#[derive(Serialize, Debug)]
pub struct BoundaryResult {
    pub replay: Replay,
    pub trajectories: usize,
    pub turns: usize,
    pub vocab: usize,
    pub redraw_prob: f64,
    pub seed: u64,
}

pub fn run(
    seed: u64,
    trajectories: usize,
    turns: usize,
    vocab: usize,
    redraw_prob: f64,
    shares: &[f64],
) -> BoundaryResult {
    let mut rows = Vec::new();
    for (si, &share) in shares.iter().enumerate() {
        let mut rng = Rng::new(seed.wrapping_add(si as u64 * 1_000_003));
        let (mut cut_ok, mut const_ok) = (0usize, 0usize);
        for _ in 0..trajectories {
            let mut rec: Vec<u64> = (0..turns).map(|_| rng.next_u64() % vocab as u64).collect();
            if vocab > 1 && rec.iter().all(|&x| x == rec[0]) {
                rec[0] = (rec[0] + 1) % vocab as u64; // keep records non-constant
            }
            let mut ok = true;
            for &r in &rec {
                let boundary = rng.unit() < share;
                let redraw = boundary && rng.unit() < redraw_prob;
                let out = if redraw { rng.next_u64() % vocab as u64 } else { r };
                if out != r {
                    ok = false;
                }
            }
            if ok {
                cut_ok += 1;
            }
            if rec.iter().all(|&x| x == 0) {
                const_ok += 1;
            }
        }
        let c = cut_ok as f64 / trajectories as f64;
        let k = const_ok as f64 / trajectories as f64;
        rows.push(Row {
            boundary_share: share,
            cutpoint_exact_match_rate: c,
            constant_exact_match_rate: k,
            cutpoint_at_or_below_constant: c <= k,
        });
    }
    let indistinguishable = rows
        .iter()
        .find(|r| r.cutpoint_at_or_below_constant)
        .map(|r| r.boundary_share);
    let monotone = rows
        .windows(2)
        .all(|w| w[1].cutpoint_exact_match_rate <= w[0].cutpoint_exact_match_rate);
    BoundaryResult {
        replay: Replay { rows, indistinguishable_boundary_share: indistinguishable, monotone_non_increasing: monotone },
        trajectories,
        turns,
        vocab,
        redraw_prob,
        seed,
    }
}
