//! Noise-only alarms. Seeded noise edits (a byte in a response's noise field)
//! and signal edits (a tool argument or result byte) are applied to synthetic
//! trajectories. A byte-exact rule alarms on any difference; a tiered rule
//! masks the last byte of every LlmResponse (the noise field) and alarms on
//! the rest. A signal edit that lands inside the masked field is invisible to
//! the tiered rule. Model-free; synthetic data.

use crate::chance::{generate, Rng};
use crate::{Step, Trajectory};
use serde::Serialize;

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct ByteExact {
    pub alarms: usize,
    pub noise_only_alarms: usize,
    pub unedited_alarms: usize,
    pub missed_edits: usize,
    pub noise_only_share: f64,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Tiered {
    pub alarms: usize,
    pub noise_only_alarms: usize,
    pub signal_edits: usize,
    pub signal_misses: usize,
    pub signal_miss_rate: f64,
}

#[derive(Serialize, Debug)]
pub struct NoiseAlarmResult {
    pub alarm: ByteExactWrap,
    pub tiered: Tiered,
    pub noise_only_trajectories: usize,
    pub signal_trajectories: usize,
    pub trajectories: usize,
    pub turns: usize,
    pub noise_share: f64,
    pub signal_share: f64,
    pub mask_overlap: f64,
    pub seed: u64,
}

/// Wrapper so the pre-registered pointer is `/alarm/byte_exact_noise_only_share`.
#[derive(Serialize, Debug)]
pub struct ByteExactWrap {
    pub byte_exact_noise_only_share: f64,
    pub byte_exact: ByteExact,
}

fn flip_last(b: &mut Vec<u8>) {
    match b.last_mut() {
        Some(x) => *x ^= 1,
        None => b.push(1),
    }
}

fn flip_first(b: &mut Vec<u8>) {
    match b.first_mut() {
        Some(x) => *x ^= 1,
        None => b.push(1),
    }
}

fn pick(t: &Trajectory, rng: &mut Rng, f: impl Fn(&Step) -> bool) -> Option<usize> {
    let idx: Vec<usize> = t.steps.iter().enumerate().filter(|(_, s)| f(s)).map(|(i, _)| i).collect();
    if idx.is_empty() { None } else { Some(idx[(rng.next_u64() % idx.len() as u64) as usize]) }
}

fn noise_edit(t: &mut Trajectory, rng: &mut Rng) {
    if let Some(at) = pick(t, rng, |s| matches!(s, Step::LlmResponse { .. })) {
        if let Step::LlmResponse { response_bytes } = &mut t.steps[at] {
            flip_last(response_bytes);
        }
    }
}

/// Signal edit: a tool argument or result byte; with probability `overlap` it
/// instead lands inside the masked response field.
fn signal_edit(t: &mut Trajectory, rng: &mut Rng, overlap: f64) {
    if rng.unit() < overlap {
        noise_edit(t, rng);
        return;
    }
    if let Some(at) = pick(t, rng, |s| matches!(s, Step::ToolCall { .. } | Step::ToolResult { .. })) {
        match &mut t.steps[at] {
            Step::ToolCall { args_bytes, .. } => flip_first(args_bytes),
            Step::ToolResult { result_bytes, .. } => flip_first(result_bytes),
            _ => {}
        }
    }
}

fn masked(t: &Trajectory) -> Trajectory {
    let mut m = t.clone();
    for s in m.steps.iter_mut() {
        if let Step::LlmResponse { response_bytes } = s {
            if let Some(x) = response_bytes.last_mut() {
                *x = 0;
            }
        }
    }
    m
}

fn differs(a: &Trajectory, b: &Trajectory) -> bool {
    a.steps != b.steps
}

pub fn run(
    seed: u64,
    trajectories: usize,
    turns: usize,
    call_share: f64,
    noise_share: f64,
    signal_share: f64,
    mask_overlap: f64,
) -> NoiseAlarmResult {
    let mut gen = Rng::new(seed);
    let mut rng = Rng::new(seed ^ 0x401CE);
    let (mut be_alarm, mut be_noise_only, mut be_false, mut be_miss) = (0, 0, 0, 0);
    let (mut t_alarm, mut t_noise_only, mut sig_n, mut sig_miss) = (0, 0, 0, 0);
    let (mut noise_only_n, mut signal_traj) = (0, 0);
    for i in 0..trajectories {
        let rec = generate(&mut gen, i, turns, call_share);
        let noise = rng.unit() < noise_share;
        let signal = rng.unit() < signal_share;
        let mut served = rec.clone();
        if noise {
            noise_edit(&mut served, &mut rng);
        }
        if signal {
            signal_edit(&mut served, &mut rng, mask_overlap);
        }
        let noise_only = noise && !signal;
        noise_only_n += noise_only as usize;
        signal_traj += signal as usize;
        let be = differs(&rec, &served);
        let tr = differs(&masked(&rec), &masked(&served));
        if be {
            be_alarm += 1;
            be_noise_only += noise_only as usize;
        } else if noise || signal {
            be_miss += 1;
        }
        if be && !noise && !signal {
            be_false += 1;
        }
        if tr {
            t_alarm += 1;
            t_noise_only += noise_only as usize;
        }
        if signal {
            sig_n += 1;
            sig_miss += (!tr) as usize;
        }
    }
    let share = be_noise_only as f64 / be_alarm.max(1) as f64;
    NoiseAlarmResult {
        alarm: ByteExactWrap {
            byte_exact_noise_only_share: share,
            byte_exact: ByteExact {
                alarms: be_alarm,
                noise_only_alarms: be_noise_only,
                unedited_alarms: be_false,
                missed_edits: be_miss,
                noise_only_share: share,
            },
        },
        tiered: Tiered {
            alarms: t_alarm,
            noise_only_alarms: t_noise_only,
            signal_edits: sig_n,
            signal_misses: sig_miss,
            signal_miss_rate: sig_miss as f64 / sig_n.max(1) as f64,
        },
        noise_only_trajectories: noise_only_n,
        signal_trajectories: signal_traj,
        trajectories,
        turns,
        noise_share,
        signal_share,
        mask_overlap,
        seed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_edits_no_alarms() {
        let r = run(7, 30, 30, 0.6, 0.0, 0.0, 0.1);
        assert_eq!(r.alarm.byte_exact.alarms, 0);
        assert_eq!(r.tiered.alarms, 0);
    }

    #[test]
    fn byte_exact_alarms_on_every_edit_and_tiered_ignores_noise() {
        let r = run(7, 100, 40, 0.6, 1.0, 0.0, 0.1);
        assert_eq!(r.alarm.byte_exact.alarms, 100);
        assert_eq!(r.alarm.byte_exact_noise_only_share, 1.0);
        assert_eq!(r.tiered.alarms, 0);
        assert_eq!(r.alarm.byte_exact.missed_edits, 0);
    }

    #[test]
    fn full_overlap_hides_signal_from_tiered() {
        let r = run(7, 60, 40, 0.6, 0.0, 1.0, 1.0);
        assert_eq!(r.tiered.signal_miss_rate, 1.0);
        assert_eq!(r.alarm.byte_exact.alarms, 60);
    }

    #[test]
    fn deterministic() {
        let a = run(7, 50, 30, 0.6, 0.4, 0.1, 0.1);
        let b = run(7, 50, 30, 0.6, 0.4, 0.1, 0.1);
        assert_eq!(a.alarm.byte_exact, b.alarm.byte_exact);
        assert_eq!(a.tiered, b.tiered);
    }
}
