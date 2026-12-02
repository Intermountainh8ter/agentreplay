use agentreplay::shuffledtrace::run;

#[test]
fn full_cut_never_diverges_and_is_deterministic() {
    let a = run(7, 50, 20, 0.6, &[0, 20]);
    let b = run(7, 50, 20, 0.6, &[0, 20]);
    assert_eq!(a.shuffled_divergence_share, b.shuffled_divergence_share);
    assert_eq!(a.shuffled_divergence_share["20"], 0.0);
    assert!(a.shuffled_divergence_share["0"] > 0.9);
}

#[test]
fn closed_form_matches_tail_length() {
    let r = run(7, 10, 120, 0.6, &[118]);
    assert!((r.closed_form["118"] - 0.7296).abs() < 1e-9);
}
