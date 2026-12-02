use agentreplay::chance::Rng;
use agentreplay::matchersweep::*;

fn base() -> Vec<Call> {
    vec![
        ("search".into(), 1),
        ("read".into(), 2),
        ("write".into(), 3),
    ]
}

#[test]
fn reorder_caught_only_by_strict() {
    let (m, k) = mutate(&base(), Mutation::Reorder, &mut Rng::new(1));
    assert_eq!(k, Mutation::Reorder);
    assert!(!strict(&base(), &m));
    assert!(unordered_args(&base(), &m));
    assert!(name_multiset(&base(), &m));
}

#[test]
fn drift_missed_by_name_multiset() {
    let (m, _) = mutate(&base(), Mutation::ArgDrift, &mut Rng::new(2));
    assert!(!strict(&base(), &m));
    assert!(!unordered_args(&base(), &m));
    assert!(name_multiset(&base(), &m));
}

#[test]
fn extra_call_caught_by_all() {
    let (m, _) = mutate(&base(), Mutation::ExtraCall, &mut Rng::new(3));
    assert!(!strict(&base(), &m) && !unordered_args(&base(), &m) && !name_multiset(&base(), &m));
}

#[test]
fn run_is_deterministic() {
    let a = run(7, 30, 40, 0.6);
    let b = run(7, 30, 40, 0.6);
    assert_eq!(a.flagged_fraction_by_matcher, b.flagged_fraction_by_matcher);
    assert_eq!(a.flagged_fraction_by_matcher["strict"], 1.0);
}
