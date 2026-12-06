//! Stale-entry rate of position-based versus argument-signature replay
//! matching when a forked run edits tool arguments and drops or inserts
//! calls. A served call is wrong when the rule returns a recorded entry whose
//! signature differs from the forked call's. A signature miss returns nothing
//! and is counted separately. Model-free; synthetic.

use crate::chance::{generate, Rng};
use crate::Step;
use serde::Serialize;
use std::collections::BTreeMap;

const RESAMPLES: usize = 1000;
const DROP_PROB: f64 = 0.05;
const INSERT_PROB: f64 = 0.05;

#[derive(Serialize, Debug, Clone, Copy, PartialEq)]
pub struct Interval {
    pub lo: f64,
    pub hi: f64,
}

#[derive(Serialize, Debug)]
pub struct StalematchResult {
    pub wrong_entry_rate: BTreeMap<String, BTreeMap<String, f64>>,
    pub bootstrap_ci95: BTreeMap<String, BTreeMap<String, Interval>>,
    pub signature_miss_rate: BTreeMap<String, f64>,
    pub served_calls: BTreeMap<String, usize>,
    pub trajectories: usize,
    pub turns: usize,
    pub call_share: f64,
    pub drop_prob: f64,
    pub insert_prob: f64,
    pub bootstrap_resamples: usize,
    pub seed: u64,
}

/// Per-trajectory counts: (served, wrong_position, wrong_signature, wrong_first, sig_miss).
type Counts = [usize; 5];

fn recorded_sigs(steps: &[Step]) -> Vec<String> {
    let mut k = 0usize;
    steps
        .iter()
        .filter_map(|s| match s {
            Step::ToolCall { .. } => {
                k += 1;
                Some(format!("{{\"id\":{}}}", k - 1))
            }
            _ => None,
        })
        .collect()
}

fn one(rng: &mut Rng, rec: &[String], edit: f64, tid: usize) -> Counts {
    // Forked call sequence: signatures the forked run emits.
    let mut forked: Vec<String> = Vec::new();
    for (i, sig) in rec.iter().enumerate() {
        if rng.unit() < INSERT_PROB {
            forked.push(format!("ins-{tid}-{i}"));
        }
        if rng.unit() < DROP_PROB {
            continue;
        }
        if rng.unit() < edit {
            forked.push(format!("edit-{tid}-{i}"));
        } else {
            forked.push(sig.clone());
        }
    }
    let mut c: Counts = [0; 5];
    for (k, f) in forked.iter().enumerate() {
        c[0] += 1;
        // Position rule: entry at the same index, or nothing recorded there.
        if rec.get(k).map(|r| r != f).unwrap_or(true) {
            c[1] += 1;
        }
        // Signature rule: exact lookup; never returns a different entry.
        match rec.iter().find(|r| *r == f) {
            Some(r) if r != f => c[2] += 1,
            Some(_) => {}
            None => c[4] += 1,
        }
        // Always-first-entry baseline.
        if rec.first().map(|r| r != f).unwrap_or(true) {
            c[3] += 1;
        }
    }
    c
}

fn rate(cs: &[Counts], idx: usize) -> f64 {
    let served: usize = cs.iter().map(|c| c[0]).sum();
    let wrong: usize = cs.iter().map(|c| c[idx]).sum();
    if served == 0 { 0.0 } else { wrong as f64 / served as f64 }
}

fn bootstrap(cs: &[Counts], idx: usize, rng: &mut Rng) -> Interval {
    let n = cs.len();
    let mut rates: Vec<f64> = (0..RESAMPLES)
        .map(|_| {
            let s: Vec<Counts> = (0..n).map(|_| cs[(rng.next_u64() % n as u64) as usize]).collect();
            rate(&s, idx)
        })
        .collect();
    rates.sort_by(|a, b| a.partial_cmp(b).unwrap());
    Interval { lo: rates[RESAMPLES * 25 / 1000], hi: rates[RESAMPLES * 975 / 1000 - 1] }
}

pub fn run(seed: u64, trajectories: usize, turns: usize, call_share: f64, edit_rates: &[f64]) -> StalematchResult {
    let mut wrong: BTreeMap<String, BTreeMap<String, f64>> = BTreeMap::new();
    let mut ci: BTreeMap<String, BTreeMap<String, Interval>> = BTreeMap::new();
    let mut miss = BTreeMap::new();
    let mut served = BTreeMap::new();
    for (ei, &edit) in edit_rates.iter().enumerate() {
        let key = format!("edit_rate_{edit}");
        let mut gen = Rng::new(seed);
        let mut rng = Rng::new(seed.wrapping_add(1 + ei as u64 * 1_000_003));
        let mut boot = Rng::new(seed.wrapping_add(7_919 + ei as u64));
        let cs: Vec<Counts> = (0..trajectories)
            .map(|i| {
                let t = generate(&mut gen, i, turns, call_share);
                one(&mut rng, &recorded_sigs(&t.steps), edit, i)
            })
            .collect();
        for (name, idx) in [("position", 1usize), ("signature", 2), ("always_first", 3)] {
            wrong.entry(name.into()).or_default().insert(key.clone(), rate(&cs, idx));
            ci.entry(name.into()).or_default().insert(key.clone(), bootstrap(&cs, idx, &mut boot));
        }
        miss.insert(key.clone(), rate(&cs, 4));
        served.insert(key, cs.iter().map(|c| c[0]).sum());
    }
    StalematchResult {
        wrong_entry_rate: wrong,
        bootstrap_ci95: ci,
        signature_miss_rate: miss,
        served_calls: served,
        trajectories,
        turns,
        call_share,
        drop_prob: DROP_PROB,
        insert_prob: INSERT_PROB,
        bootstrap_resamples: RESAMPLES,
        seed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature_never_wrong_and_position_wrong_with_edits() {
        let r = run(7, 30, 40, 0.6, &[0.0, 0.2]);
        assert_eq!(r.wrong_entry_rate["signature"]["edit_rate_0.2"], 0.0);
        assert!(r.wrong_entry_rate["position"]["edit_rate_0.2"] > 0.15);
        assert!(r.signature_miss_rate["edit_rate_0.2"] > r.signature_miss_rate["edit_rate_0"]);
    }

    #[test]
    fn always_first_is_nearly_always_wrong() {
        let r = run(7, 30, 40, 0.6, &[0.0]);
        assert!(r.wrong_entry_rate["always_first"]["edit_rate_0"] > 0.9);
    }

    #[test]
    fn deterministic() {
        let a = run(7, 20, 30, 0.6, &[0.1]);
        let b = run(7, 20, 30, 0.6, &[0.1]);
        assert_eq!(a.wrong_entry_rate, b.wrong_entry_rate);
    }
}
