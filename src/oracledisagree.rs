//! Output-only versus state-aware replay oracles. One hidden-state difference
//! is planted per synthetic trajectory: an RNG-seed change that alters no
//! response and no state write, a corrupted state write with byte-identical
//! responses, or a changed response byte. The output-only oracle compares
//! response bytes; the state-aware oracle compares response bytes and the
//! final state digest. A no-difference control runs alongside. Model-free;
//! synthetic.

use crate::chance::{generate, Rng};
use crate::Step;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

#[derive(Serialize, Debug, Default, Clone)]
pub struct KindScore {
    pub trajectories: usize,
    pub output_only_flags: usize,
    pub state_aware_flags: usize,
    pub disagreements: usize,
}

#[derive(Serialize, Debug)]
pub struct Verdicts {
    pub trajectories: usize,
    pub output_only_divergences: usize,
    pub state_aware_divergences: usize,
    pub output_vs_state_oracle_disagreements: usize,
    pub output_vs_state_oracle_disagreement_rate: f64,
    pub control_disagreements: usize,
    pub control_disagreement_rate: f64,
    pub output_diverges_state_does_not: usize,
    pub closed_form: f64,
}

#[derive(Serialize, Debug)]
pub struct OracledisagreeResult {
    pub verdicts: Verdicts,
    pub per_kind: BTreeMap<String, KindScore>,
    pub turns: usize,
    pub seed: u64,
}

/// Final state digest: folds a hidden state value (stands in for RNG-derived
/// or tool-side state) over the response bytes.
fn state_digest(steps: &[Step], hidden: u64) -> Vec<u8> {
    let mut h = Sha256::new();
    h.update(hidden.to_le_bytes());
    for s in steps {
        if let Step::LlmResponse { response_bytes } = s {
            h.update(response_bytes);
        }
    }
    h.finalize().to_vec()
}

fn outputs(steps: &[Step]) -> Vec<&Vec<u8>> {
    steps
        .iter()
        .filter_map(|s| if let Step::LlmResponse { response_bytes } = s { Some(response_bytes) } else { None })
        .collect()
}

/// Returns (output_only_flag, state_aware_flag).
fn oracles(rec: &[Step], rec_state: u64, rep: &[Step], rep_state: u64) -> (bool, bool) {
    let out = outputs(rec) != outputs(rep);
    let st = out || state_digest(rec, rec_state) != state_digest(rep, rep_state);
    (out, st)
}

pub fn run(seed: u64, trajectories: usize, turns: usize) -> OracledisagreeResult {
    let mut gen = Rng::new(seed);
    let mut prng = Rng::new(seed ^ 0x0AC1E);
    let mut per: BTreeMap<String, KindScore> = Default::default();
    let (mut out_n, mut st_n, mut dis, mut ctrl_dis, mut inverted) = (0usize, 0usize, 0usize, 0usize, 0usize);
    for i in 0..trajectories {
        let rec = generate(&mut gen, i, turns, 0.6);
        let rec_state = prng.next_u64();
        // Control: identical replay.
        let (co, cs) = oracles(&rec.steps, rec_state, &rec.steps, rec_state);
        if co != cs {
            ctrl_dis += 1;
        }
        let kind = ["seed_change", "state_corrupt", "response_change"][(prng.next_u64() % 3) as usize];
        let mut rep = rec.steps.clone();
        let mut rep_state = rec_state;
        match kind {
            // The seed changes but, by construction, nothing observable does.
            "seed_change" => {}
            "state_corrupt" => rep_state ^= 1 | (prng.next_u64() << 1),
            _ => {
                let resp: Vec<usize> = rep
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| matches!(s, Step::LlmResponse { .. }))
                    .map(|(k, _)| k)
                    .collect();
                let at = resp[(prng.next_u64() % resp.len() as u64) as usize];
                if let Step::LlmResponse { response_bytes } = &mut rep[at] {
                    response_bytes.push(b'!');
                }
            }
        }
        let (o, s) = oracles(&rec.steps, rec_state, &rep, rep_state);
        if o {
            out_n += 1;
        }
        if s {
            st_n += 1;
        }
        if o && !s {
            inverted += 1;
        }
        let e = per.entry(kind.to_string()).or_default();
        e.trajectories += 1;
        e.output_only_flags += o as usize;
        e.state_aware_flags += s as usize;
        if o != s {
            dis += 1;
            e.disagreements += 1;
        }
    }
    let n = trajectories.max(1) as f64;
    OracledisagreeResult {
        verdicts: Verdicts {
            trajectories,
            output_only_divergences: out_n,
            state_aware_divergences: st_n,
            output_vs_state_oracle_disagreements: dis,
            output_vs_state_oracle_disagreement_rate: dis as f64 / n,
            control_disagreements: ctrl_dis,
            control_disagreement_rate: ctrl_dis as f64 / n,
            output_diverges_state_does_not: inverted,
            closed_form: 1.0 / 3.0,
        },
        per_kind: per,
        turns,
        seed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_aware_never_flags_fewer_and_control_agrees() {
        let r = run(7, 90, 30);
        assert_eq!(r.verdicts.output_diverges_state_does_not, 0);
        assert_eq!(r.verdicts.control_disagreements, 0);
        assert!(r.verdicts.state_aware_divergences >= r.verdicts.output_only_divergences);
    }

    #[test]
    fn only_state_corruption_disagrees() {
        let r = run(7, 150, 30);
        let k = &r.per_kind;
        assert_eq!(k["seed_change"].disagreements, 0);
        assert_eq!(k["response_change"].disagreements, 0);
        assert_eq!(k["state_corrupt"].disagreements, k["state_corrupt"].trajectories);
    }

    #[test]
    fn deterministic() {
        let a = run(7, 40, 20);
        let b = run(7, 40, 20);
        assert_eq!(
            a.verdicts.output_vs_state_oracle_disagreements,
            b.verdicts.output_vs_state_oracle_disagreements
        );
    }
}
