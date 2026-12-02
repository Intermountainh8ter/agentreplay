//! Matcher sweep. Each synthetic trajectory's tool-call sequence gets exactly
//! one seeded mutation (adjacent reorder, argument drift or extra call, drawn
//! uniformly) and is compared with the original under three matchers: strict
//! (ordered, with arguments), unordered with arguments, and name multiset.
//! Model-free; synthetic data.

use crate::chance::{generate, Rng};
use crate::Step;
use serde::Serialize;
use std::collections::BTreeMap;

pub type Call = (String, u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mutation {
    Reorder,
    ArgDrift,
    ExtraCall,
}

const TOOLS: [&str; 3] = ["search", "read", "write"];

pub fn strict(a: &[Call], b: &[Call]) -> bool {
    a == b
}

pub fn unordered_args(a: &[Call], b: &[Call]) -> bool {
    let (mut x, mut y) = (a.to_vec(), b.to_vec());
    x.sort();
    y.sort();
    x == y
}

pub fn name_multiset(a: &[Call], b: &[Call]) -> bool {
    let mut x: Vec<&str> = a.iter().map(|c| c.0.as_str()).collect();
    let mut y: Vec<&str> = b.iter().map(|c| c.0.as_str()).collect();
    x.sort();
    y.sort();
    x == y
}

/// Apply one mutation. A reorder with no adjacent pair of different tools
/// falls back to argument drift (returned mutation says which was applied).
pub fn mutate(calls: &[Call], kind: Mutation, rng: &mut Rng) -> (Vec<Call>, Mutation) {
    let mut out = calls.to_vec();
    let pos = rng.next_u64();
    let tool = rng.next_u64() as usize % TOOLS.len();
    let mut kind = kind;
    if kind == Mutation::Reorder {
        let pairs: Vec<usize> = (0..out.len().saturating_sub(1))
            .filter(|&i| out[i].0 != out[i + 1].0)
            .collect();
        if pairs.is_empty() {
            kind = Mutation::ArgDrift;
        } else {
            let i = pairs[pos as usize % pairs.len()];
            out.swap(i, i + 1);
            return (out, kind);
        }
    }
    match kind {
        Mutation::ArgDrift if !out.is_empty() => {
            let i = pos as usize % out.len();
            out[i].1 += 1000;
        }
        _ => {
            let i = pos as usize % (out.len() + 1);
            out.insert(i, (TOOLS[tool].to_string(), 2000));
            kind = Mutation::ExtraCall;
        }
    }
    (out, kind)
}

/// Seeded tool-call sequence: one call per ToolCall step of a generated trajectory.
fn calls_of(rng: &mut Rng, id: usize, turns: usize, call_share: f64) -> Vec<Call> {
    let t = generate(rng, id, turns, call_share);
    let n = t
        .steps
        .iter()
        .filter(|s| matches!(s, Step::ToolCall { .. }))
        .count();
    (0..n)
        .map(|_| {
            let tool = rng.next_u64() as usize % TOOLS.len();
            (TOOLS[tool].to_string(), (rng.next_u64() % 1000) as u32)
        })
        .collect()
}

#[derive(Serialize, Debug)]
pub struct MatcherSweepResult {
    pub flagged_fraction_by_matcher: BTreeMap<String, f64>,
    pub closed_form: BTreeMap<String, f64>,
    pub mutation_counts: BTreeMap<String, usize>,
    pub strict_minus_unordered: f64,
    pub trajectories: usize,
    pub turns: usize,
    pub call_share: f64,
    pub seed: u64,
}

pub fn run(seed: u64, trajectories: usize, turns: usize, call_share: f64) -> MatcherSweepResult {
    let mut rng = Rng::new(seed);
    let mut flagged = [0usize; 3];
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for i in 0..trajectories {
        let calls = calls_of(&mut rng, i, turns, call_share);
        let kind = match rng.next_u64() % 3 {
            0 => Mutation::Reorder,
            1 => Mutation::ArgDrift,
            _ => Mutation::ExtraCall,
        };
        let (m, applied) = mutate(&calls, kind, &mut rng);
        let name = match applied {
            Mutation::Reorder => "reorder",
            Mutation::ArgDrift => "arg_drift",
            Mutation::ExtraCall => "extra_call",
        };
        *counts.entry(name.to_string()).or_insert(0) += 1;
        flagged[0] += !strict(&calls, &m) as usize;
        flagged[1] += !unordered_args(&calls, &m) as usize;
        flagged[2] += !name_multiset(&calls, &m) as usize;
    }
    let f = |n: usize| n as f64 / trajectories as f64;
    let mut share = BTreeMap::new();
    share.insert("strict".to_string(), f(flagged[0]));
    share.insert("unordered_args".to_string(), f(flagged[1]));
    share.insert("name_multiset".to_string(), f(flagged[2]));
    let mut closed = BTreeMap::new();
    closed.insert("strict".to_string(), 1.0);
    closed.insert("unordered_args".to_string(), 2.0 / 3.0);
    closed.insert("name_multiset".to_string(), 1.0 / 3.0);
    MatcherSweepResult {
        strict_minus_unordered: f(flagged[0]) - f(flagged[1]),
        flagged_fraction_by_matcher: share,
        closed_form: closed,
        mutation_counts: counts,
        trajectories,
        turns,
        call_share,
        seed,
    }
}
