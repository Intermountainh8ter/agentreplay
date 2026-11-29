use agentreplay::boundary::run;

#[test]
fn zero_share_is_exact_and_constant_row_is_zero() {
    let r = run(7, 50, 40, 8, 0.5, &[0.0, 0.5]).replay;
    assert_eq!(r.rows[0].cutpoint_exact_match_rate, 1.0);
    assert_eq!(r.rows[0].constant_exact_match_rate, 0.0);
}

#[test]
fn high_share_reaches_constant_row() {
    let r = run(7, 50, 120, 8, 0.5, &[0.0, 0.5]).replay;
    assert_eq!(r.indistinguishable_boundary_share, Some(0.5));
}

#[test]
fn null_when_never_reached() {
    let r = run(7, 20, 5, 8, 0.0, &[0.0, 0.5]).replay;
    assert_eq!(r.indistinguishable_boundary_share, None);
}

#[test]
fn deterministic_for_a_seed() {
    assert_eq!(run(3, 20, 30, 8, 0.5, &[0.1]).replay, run(3, 20, 30, 8, 0.5, &[0.1]).replay);
}
