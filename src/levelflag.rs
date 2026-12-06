//! Divergence flag rate by comparison level. Each synthetic trajectory gets one
//! seeded perturbation (whitespace-only change to a model response, a flip of
//! a model response's tool-call decision, or a changed tool result) and is
//! compared with its record at three levels: chained hash, tool-name sequence
//! and final decision. A no-perturbation control and an always-diverge
//! detector bracket the rates. Model-free; synthetic.

use crate::chance::{generate, Rng};
use crate::{trajectory_hash, Step, Trajectory};
use serde::Serialize;
use std::collections::BTreeMap;

pub const KINDS: [&str; 3] = ["whitespace", "decision_flip", "tool_result"];
pub const LEVELS: [&str; 3] = ["hash", "tool_sequence", "final_decision"];

#[derive(Serialize, Debug)]
pub struct LevelflagResult {
    pub divergence_flag_rate_by_level_and_perturbation: BTreeMap<String, BTreeMap<String, f64>>,
    pub bootstrap_ci95_mixed: BTreeMap<String, [f64; 2]>,
    pub control_flag_rate: BTreeMap<String, f64>,
    pub always_diverge_flag_rate: BTreeMap<String, f64>,
    pub perturbation_counts: BTreeMap<String, usize>,
    pub trajectories: usize,
    pub turns: usize,
    pub call_share: f64,
    pub seed: u64,
}

fn tool_sequence(t: &Trajectory) -> Vec<&str> {
    t.steps
        .iter()
        .filter_map(|s| match s {
            Step::ToolCall { tool, .. } => Some(tool.as_str()),
            _ => None,
        })
        .collect()
}

/// Whether the last model response of the run requests a tool call, plus the
/// terminal outcome.
fn final_decision(t: &Trajectory) -> (bool, Option<&str>) {
    let mut last_called = false;
    let mut outcome = None;
    for (i, s) in t.steps.iter().enumerate() {
        match s {
            Step::LlmResponse { .. } => {
                last_called = matches!(t.steps.get(i + 1), Some(Step::ToolCall { .. }))
            }
            Step::Terminal { outcome: o } => outcome = Some(o.as_str()),
            _ => {}
        }
    }
    (last_called, outcome)
}

/// Flags per level: [hash, tool_sequence, final_decision].
pub fn flags(rec: &Trajectory, new: &Trajectory) -> [bool; 3] {
    [
        trajectory_hash(rec) != trajectory_hash(new),
        tool_sequence(rec) != tool_sequence(new),
        final_decision(rec) != final_decision(new),
    ]
}

/// Apply perturbation `kind` at a uniformly drawn eligible position.
pub fn perturb(rng: &mut Rng, t: &Trajectory, kind: usize) -> Trajectory {
    let mut out = t.clone();
    // eligible LlmResponse (kind 0: text response, kind 1: call response) or ToolResult (kind 2)
    let elig: Vec<usize> = t
        .steps
        .iter()
        .enumerate()
        .filter(|(i, s)| match (kind, s) {
            (0, Step::LlmResponse { .. }) => !matches!(t.steps.get(i + 1), Some(Step::ToolCall { .. })),
            (1, Step::LlmResponse { .. }) => matches!(t.steps.get(i + 1), Some(Step::ToolCall { .. })),
            (2, Step::ToolResult { .. }) => true,
            _ => false,
        })
        .map(|(i, _)| i)
        .collect();
    if elig.is_empty() {
        return out;
    }
    let at = elig[(rng.next_u64() % elig.len() as u64) as usize];
    match kind {
        0 => {
            if let Step::LlmResponse { response_bytes } = &mut out.steps[at] {
                response_bytes.push(b' ');
            }
        }
        1 => {
            // The model now answers in text: the call and its result vanish.
            out.steps[at] = Step::LlmResponse { response_bytes: b"plain text answer".to_vec() };
            out.steps.drain(at + 1..at + 3);
        }
        _ => {
            if let Step::ToolResult { result_bytes, .. } = &mut out.steps[at] {
                *result_bytes = b"changed".to_vec();
            }
        }
    }
    out
}

fn rate(v: &[bool]) -> f64 {
    if v.is_empty() {
        0.0
    } else {
        v.iter().filter(|b| **b).count() as f64 / v.len() as f64
    }
}

pub fn run(seed: u64, trajectories: usize, turns: usize, call_share: f64) -> LevelflagResult {
    let mut gen = Rng::new(seed);
    let mut pr = Rng::new(seed ^ 0x1E7E_1F1A);
    // per level: per kind flags
    let mut per: Vec<Vec<Vec<bool>>> = vec![vec![Vec::new(); 3]; 3];
    let mut mixed: Vec<Vec<bool>> = vec![Vec::new(); 3];
    let mut control: Vec<Vec<bool>> = vec![Vec::new(); 3];
    let mut counts = [0usize; 3];
    for i in 0..trajectories {
        let t = generate(&mut gen, i, turns, call_share);
        let kind = (pr.next_u64() % 3) as usize;
        counts[kind] += 1;
        let p = perturb(&mut pr, &t, kind);
        let f = flags(&t, &p);
        let c = flags(&t, &t.clone());
        for l in 0..3 {
            per[l][kind].push(f[l]);
            mixed[l].push(f[l]);
            control[l].push(c[l]);
        }
    }
    let mut table = BTreeMap::new();
    let mut ci = BTreeMap::new();
    let mut ctl = BTreeMap::new();
    let mut always = BTreeMap::new();
    let mut boot = Rng::new(seed ^ 0xB007);
    for l in 0..3 {
        let mut row = BTreeMap::new();
        row.insert("mixed".to_string(), rate(&mixed[l]));
        for k in 0..3 {
            row.insert(KINDS[k].to_string(), rate(&per[l][k]));
        }
        table.insert(LEVELS[l].to_string(), row);
        let n = mixed[l].len();
        let mut rs: Vec<f64> = (0..1000)
            .map(|_| {
                let s: Vec<bool> = (0..n).map(|_| mixed[l][(boot.next_u64() % n as u64) as usize]).collect();
                rate(&s)
            })
            .collect();
        rs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        ci.insert(LEVELS[l].to_string(), [rs[24], rs[974]]);
        ctl.insert(LEVELS[l].to_string(), rate(&control[l]));
        always.insert(LEVELS[l].to_string(), 1.0);
    }
    let mut pc = BTreeMap::new();
    for k in 0..3 {
        pc.insert(KINDS[k].to_string(), counts[k]);
    }
    LevelflagResult {
        divergence_flag_rate_by_level_and_perturbation: table,
        bootstrap_ci95_mixed: ci,
        control_flag_rate: ctl,
        always_diverge_flag_rate: always,
        perturbation_counts: pc,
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
    fn whitespace_flips_only_the_hash() {
        let mut g = Rng::new(1);
        let t = generate(&mut g, 0, 40, 0.6);
        let p = perturb(&mut Rng::new(2), &t, 0);
        assert_eq!(flags(&t, &p), [true, false, false]);
    }

    #[test]
    fn decision_flip_changes_tool_sequence() {
        let mut g = Rng::new(1);
        let t = generate(&mut g, 0, 40, 0.6);
        let p = perturb(&mut Rng::new(2), &t, 1);
        let f = flags(&t, &p);
        assert!(f[0] && f[1]);
    }

    #[test]
    fn tool_result_change_flips_only_the_hash() {
        let mut g = Rng::new(1);
        let t = generate(&mut g, 0, 40, 0.6);
        let p = perturb(&mut Rng::new(2), &t, 2);
        assert_eq!(flags(&t, &p), [true, false, false]);
    }

    #[test]
    fn control_never_flags_and_run_is_deterministic() {
        let a = run(7, 30, 40, 0.6);
        let b = run(7, 30, 40, 0.6);
        assert_eq!(serde_json::to_string(&a).unwrap(), serde_json::to_string(&b).unwrap());
        assert!(a.control_flag_rate.values().all(|v| *v == 0.0));
        assert_eq!(a.divergence_flag_rate_by_level_and_perturbation["hash"]["mixed"], 1.0);
    }
}
