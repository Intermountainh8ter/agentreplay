use agentreplay::statediff::run;

#[test]
fn output_never_differs_and_state_rate_is_near_closed_form() {
    let r = run(7, 200, 120, 0.6, 8, 0.01);
    assert_eq!(r.statediff.output_mismatch_rate, 0.0);
    assert!((0.04..=0.12).contains(&r.statediff.output_match_state_mismatch_rate));
    assert!(r.statediff.any_write_divergence_rate > r.statediff.output_match_state_mismatch_rate);
}

#[test]
fn zero_corruption_means_no_divergence() {
    let r = run(3, 20, 30, 0.6, 8, 0.0);
    assert_eq!(r.statediff.output_match_state_mismatch_rate, 0.0);
    assert_eq!(r.statediff.any_write_divergence_rate, 0.0);
}

#[test]
fn deterministic_for_seed() {
    let a = run(7, 20, 30, 0.6, 8, 0.05);
    let b = run(7, 20, 30, 0.6, 8, 0.05);
    assert_eq!(a.statediff.any_write_divergence_rate, b.statediff.any_write_divergence_rate);
}
