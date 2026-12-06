//! Strict-stop versus report-all verdicts. One divergence is planted per
//! synthetic trajectory (reordered responses, changed tool arguments, or a
//! text-only change to a response). For reorder and argument plants a second
//! downstream divergence is induced with probability `cascade_prob`. A
//! strict-stop replay reports the first differing step only; a report-all
//! replay reports every differing step. Model-free; synthetic.

use crate::chance::{generate, Rng};
use crate::{Step, Trajectory};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize, Debug, Default, Clone)]
pub struct KindScore {
    pub trajectories: usize,
    pub set_disagreements: usize,
    pub set_disagreement_rate: f64,
}

#[derive(Serialize, Debug)]
pub struct Verdicts {
    pub trajectories: usize,
    pub verdict_disagreements: usize,
    pub verdict_disagreement_rate: f64,
    pub strict_vs_report_disagreements: usize,
    pub strict_vs_report_disagreement_rate: f64,
    pub closed_form: f64,
}

#[derive(Serialize, Debug)]
pub struct StopmodeResult {
    pub verdicts: Verdicts,
    pub per_kind: BTreeMap<String, KindScore>,
    pub cascade_prob: f64,
    pub turns: usize,
    pub seed: u64,
}

fn resp_idx(t: &Trajectory) -> Vec<usize> {
    t.steps
        .iter()
        .enumerate()
        .filter(|(_, s)| matches!(s, Step::LlmResponse { .. }))
        .map(|(k, _)| k)
        .collect()
}

fn touch_response(s: &mut Step) {
    if let Step::LlmResponse { response_bytes } = s {
        response_bytes.push(b'!');
    }
}

/// Plant the primary divergence; returns the index of the changed step.
fn plant(kind: &str, t: &mut Trajectory, rng: &mut Rng) -> usize {
    let resp = resp_idx(t);
    let pick = resp[(rng.next_u64() % (resp.len() as u64 - 1)) as usize];
    match kind {
        "reorder" => {
            let a = pick;
            let other = resp.iter().copied().find(|&j| j > a && t.steps[j] != t.steps[a]);
            match other {
                Some(b) => t.steps.swap(a, b),
                None => touch_response(&mut t.steps[a]),
            }
            a
        }
        "argument" => {
            let calls: Vec<usize> = t
                .steps
                .iter()
                .enumerate()
                .filter(|(_, s)| matches!(s, Step::ToolCall { .. }))
                .map(|(k, _)| k)
                .collect();
            if calls.is_empty() {
                touch_response(&mut t.steps[pick]);
                return pick;
            }
            let at = calls[(rng.next_u64() % calls.len() as u64) as usize];
            if let Step::ToolCall { args_bytes, .. } = &mut t.steps[at] {
                args_bytes.push(b' ');
            }
            at
        }
        _ => {
            touch_response(&mut t.steps[pick]);
            pick
        }
    }
}

fn diff_set(rec: &Trajectory, rep: &Trajectory) -> Vec<usize> {
    (0..rec.steps.len()).filter(|&i| rec.steps.get(i) != rep.steps.get(i)).collect()
}

pub fn run(seed: u64, trajectories: usize, turns: usize, cascade_prob: f64) -> StopmodeResult {
    let mut gen = Rng::new(seed);
    let mut prng = Rng::new(seed ^ 0x57_0F);
    let mut per: BTreeMap<String, KindScore> = Default::default();
    let (mut verdict_dis, mut set_dis) = (0usize, 0usize);
    for i in 0..trajectories {
        let rec = generate(&mut gen, i, turns, 0.6);
        let kind = ["reorder", "argument", "text_only"][(prng.next_u64() % 3) as usize];
        let mut rep = rec.clone();
        let at = plant(kind, &mut rep, &mut prng);
        let cascades = kind != "text_only" && prng.unit() < cascade_prob;
        if cascades {
            let later: Vec<usize> = resp_idx(&rep).into_iter().filter(|&j| j > at).collect();
            if let Some(&j) = later.get((prng.next_u64() % later.len().max(1) as u64) as usize) {
                touch_response(&mut rep.steps[j]);
            }
        }
        let d = diff_set(&rec, &rep);
        let strict: Vec<usize> = d.iter().copied().take(1).collect();
        let all = d;
        if strict.is_empty() != all.is_empty() {
            verdict_dis += 1;
        }
        let sd = strict != all;
        if sd {
            set_dis += 1;
        }
        let e = per.entry(kind.to_string()).or_default();
        e.trajectories += 1;
        if sd {
            e.set_disagreements += 1;
        }
    }
    for s in per.values_mut() {
        s.set_disagreement_rate = s.set_disagreements as f64 / s.trajectories.max(1) as f64;
    }
    let n = trajectories.max(1) as f64;
    StopmodeResult {
        verdicts: Verdicts {
            trajectories,
            verdict_disagreements: verdict_dis,
            verdict_disagreement_rate: verdict_dis as f64 / n,
            strict_vs_report_disagreements: set_dis,
            strict_vs_report_disagreement_rate: set_dis as f64 / n,
            closed_form: cascade_prob * 2.0 / 3.0,
        },
        per_kind: per,
        cascade_prob,
        turns,
        seed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verdicts_always_agree_and_zero_cascade_only_reorder_disagrees_on_set() {
        // A swap changes two positions by itself, so reorder plants disagree without a cascade.
        let r = run(7, 60, 30, 0.0);
        assert_eq!(r.verdicts.verdict_disagreements, 0);
        assert_eq!(r.per_kind["argument"].set_disagreements, 0);
        assert_eq!(r.per_kind["text_only"].set_disagreements, 0);
    }

    #[test]
    fn full_cascade_disagrees_except_text_only() {
        let r = run(7, 90, 40, 1.0);
        assert_eq!(r.verdicts.verdict_disagreements, 0);
        assert_eq!(r.per_kind["text_only"].set_disagreements, 0);
        assert_eq!(r.per_kind["reorder"].set_disagreements, r.per_kind["reorder"].trajectories);
        assert_eq!(r.per_kind["argument"].set_disagreements, r.per_kind["argument"].trajectories);
    }

    #[test]
    fn deterministic() {
        let a = run(7, 40, 20, 0.5);
        let b = run(7, 40, 20, 0.5);
        assert_eq!(a.verdicts.strict_vs_report_disagreements, b.verdicts.strict_vs_report_disagreements);
    }
}
