use agentreplay::hiddendiv::run;

#[test]
fn small_redraw_hides_most_divergence() {
    let r = run(7, 200, 120, 0.6, 0.001, 8);
    assert!(r.summary.diverged_trajectories > 0);
    assert!(r.summary.hidden_divergence_fraction >= 0.5);
    assert!(r.summary.diverged_share < 0.5);
}

#[test]
fn counts_are_consistent() {
    let r = run(5, 100, 60, 0.6, 0.01, 8);
    assert!(r.summary.diverged_pass_flag_matches <= r.summary.diverged_trajectories);
}
