## 2026-11-27T06:27:50Z chance-floor proposal:8ebba47da5cf449385ba82f07e77f65dd361593eaaff3534dc065c9d2954e12a

Hypothesis: on seeded synthetic trajectories (120 turns, call share 0.6, 200 trajectories, seed 7), a seeded random caller (p=0.5) passes a share of tool-call-presence assertions within 0.45-0.55; never-calls and always-calls pass the complement and the share of calls respectively.

Metric: `/chance_pass_rate/random_caller`. Expected: increases to the 0.45-0.55 range.

Falsifier: random_caller pass rate outside 0.45-0.55, or never/always rates differing from the generated suite's complement/share of calls by more than 0.03.

## 2026-11-27T15:26:39Z cutpoint-floor proposal:5df9b6c84cade9cdbc37c87a072eb5ad0fb966046d16eae904eb1685464a7a31

Hypothesis: on 200 seeded synthetic trajectories of 120 turns (call share 0.6, seed 7), a seeded random p=0.5 stub serving the last 4 turns after a cut at turn 116 changes the tool-call sequence in 0.88 to 0.98 of trajectories, and the divergence share is non-decreasing as the cut moves earlier.

Metric: `/cutpoint/random_divergence_share/116`. Expected: at least 0.88 (analytic expectation 1-0.5^4).

Falsifier: random-caller divergence share at cut 116 outside 0.88-0.98, or a later cut showing a higher share than an earlier cut for the random caller.

## 2026-11-27T18:44:55Z consistency-floor proposal:0a83c0712d01d8462e9aecd28be714a7216ce46f6e0bd2fa88fd9995e0f1267d

Hypothesis: for a uniform random caller with 5 tools, 4 argument values, 3 calls per run, 10 repeated runs per task and 4000 tasks (seed 7), the mean pairwise structural consistency (same tool sequence) is within 0.003 of the closed form 5^-3 = 0.008, and the mean pairwise argument consistency (same tools and arguments) is within 0.0005 of 20^-3 = 0.000125.

Metric: `/consistency_floor/structural_consistency_random_caller`. Expected: within 0.003 of 0.008 (range 0.005-0.011).

Falsifier: simulated structural consistency outside 0.005-0.011, or an absolute gap to the closed form above 0.003.

## 2026-11-27T22:37:21Z emptyfloor proposal:f85f9b89afa9e94b1e6bc588d542c12ffee6989277db7081455e8a6ae6cd7efc

Hypothesis: on 4000 seeded synthetic tasks (seed 7) with an empty-answer-accepting share of 0.2 and an unsolvable share of 0.38, an input-oblivious empty-answer policy succeeds on a share within 0.02 of 0.2, and a constant policy that never matches a specific answer succeeds on no more than that share plus 0.02, so the floor is set by the benchmark's accept share and not by the policy.

Metric: `/floor/constant_policy_success_rate`. Expected: within 0.02 of 0.2 (range 0.18-0.22).

Falsifier: constant-policy success rate outside 0.18-0.22, or the random policy exceeding the empty-answer policy by more than 0.02.

## 2026-11-28T01:31:52Z ordersweep proposal:3e59d744379dcca0a873ad90b02a3be50d64aa38bf85c1e1a6710bdd90b8137f

Hypothesis: with 200 synthetic trajectories of 120 turns, per-uncached-step flip probability 0.005 and seed 7, the share of trajectories whose replay drifts falls monotonically as the cached-step share rises from 0 to 1, and the range (divergence at cache share 0 minus at cache share 1) is between 0.35 and 0.55, with 0 divergence at share 1.

Metric: `/order_sweep/divergence_rate_range`. Expected: about 0.45, decreasing divergence with cache share (range 0.35-0.55).

Falsifier: a non-monotone divergence curve across cache shares, a range outside 0.35 to 0.55, or nonzero divergence at cache share 1.

## 2026-11-28T04:11:36Z perturb proposal:915e27be209dc8cd58e66060aefeb421c256f7b504c48c35f9dade85a1ef9cd0

Hypothesis: with a stub that changes its next response with probability 0.3 when its request bytes differ from the record, over 200 seeded 120-turn trajectories with one perturbed tool result each (seed 7), the share of trajectories whose replay flags drift at the first affected LlmResponse is between 0.2 and 0.4, while the position-keyed RecordedEndpoint flags 0.0 of them.

Metric: `/divergence/first_step_detection_rate`. Expected: about 0.3 (range 0.2-0.4); recorded-endpoint detection 0.0.

Falsifier: first_step_detection_rate outside 0.2 to 0.4 for the request-sensitive stub, or any detection by the position-keyed recorded endpoint.

## 2026-11-29T16:07:17Z driftscore proposal:0d32f65f95399dbd2ad05cbfb206cfb92618b2724c8bccb189b59f43d359661e

Hypothesis: over 200 seeded 120-turn synthetic trajectories (seed 7) with one mutation each, split equally across byte flip, adjacent response reorder, dropped step and tail truncation, replay against an endpoint built from the unmutated record names the exactly injected step in a share between 0.5 and 0.8 of all trajectories: byte flips and reorders are named exactly, while tail truncation is never flagged because the walk ends cleanly, so overall detection stays below 1.0.

Metric: `/detection/named_step_exact_rate`. Expected: about 0.65 (range 0.5-0.8), below 1.0 because tail truncation is missed.

Falsifier: named_step_exact_rate outside 0.5 to 0.8, or any truncated trajectory flagged as drift, or byte-flip exact naming below 1.0.

## 2026-11-29T16:31:27Z hashdetect proposal:4b2f0cef945132865088c3b66c4c61d24713ec97623084635810beb020cd7b4e

Hypothesis: over 200 seeded 120-turn synthetic trajectories (seed 7), 50 per drift type, comparing trajectory_hash against the unmutated record detects every drift type at rate 1.0 including tail truncation and dropped responses, which the replay walk misses in results/960-driftscore.json, and flags 0.0 of 200 unchanged copies; the first differing step_hash index equals the injected step in byte flips and reorders.

Metric: `/by_drift_type/ordering/detection_rate`. Expected: 1.0 (range 1.0-1.0); unchanged-copy false-alarm rate 0.0.

Falsifier: any drift type with detection_rate below 1.0, any unchanged copy flagged, or first-differing-step localisation below 1.0 for byte flips.

## 2026-11-29T22:13:54Z boundary proposal:019ce933c0c61ee60c4fc39ed77f8f0054b7b696be2fff0838ff8752180ccb7d

Hypothesis: over 200 seeded 120-turn synthetic trajectories (seed 7) with response vocabulary 8, where each boundary turn re-draws its response with probability 0.5 on replay and non-boundary turns are served from the record, the smallest boundary share on the grid {0.0,0.01,0.02,0.05,0.1,0.2,0.5} at which the cut-point replay's trajectory-level exact-match rate falls to or below that of the constant-output replay row (0.0 of 200 on non-constant records) is between 0.05 and 0.1, with exact match 1.0 at share 0.0.

Metric: `/replay/indistinguishable_boundary_share`. Expected: about 0.1 (range 0.05-0.1); exact match decreases monotonically with share; constant-output row stays at 0.0.

Falsifier: a non-monotone exact-match curve, exact match below 1.0 at boundary share 0.0, a constant-output row above 0.0, or an indistinguishable share outside 0.05 to 0.1.

## 2026-11-29T22:33:03Z recordedshare proposal:6b015bf7e241d36c2369e590a08bb2c51d50cce2a28b4cc060228a2e1778cf7c

Hypothesis: over 200 seeded 120-turn synthetic trajectories (seed 7), vocabulary 8, boundary share 0.05 and re-draw probability 0.5, where boundary turns captured in the record are served from it and uncaptured boundary turns re-draw live, trajectory-level exact match is 1.0 at recorded share 1.0, between 0.20 and 0.34 at recorded share 0.5 (closed form about 0.27), and between 0.03 and 0.12 at recorded share 0.0 (closed form about 0.07), decreasing monotonically as recorded share falls.

Metric: `/replay/exact_match_at_half_recorded`. Expected: about 0.27 (range 0.20-0.34), monotone non-increasing as recorded share falls, 1.0 at recorded share 1.0.

Falsifier: a non-monotone curve, exact match below 1.0 at recorded share 1.0, exact match at recorded share 0.5 outside 0.20 to 0.34, or exact match at recorded share 0.0 outside 0.03 to 0.12.

## 2026-11-30T01:39:41Z toolmiss proposal:1d72c4b5d5725d5a1f2150fd56728abf5d660d1270da863174753066567a6d3a

Hypothesis: over 200 seeded 120-turn synthetic trajectories per mutation kind (seed 7, call share 0.6), for three mutations that leave every LlmResponse byte-identical (flip one byte of a ToolCall argument, flip one byte of a ToolResult, delete one ToolCall with its ToolResult), the replay walk misses 1.0 of all three kinds, the tool-call-presence assertion check misses 1.0 of argument and result changes but 0.0 of deleted calls, and the trajectory hash misses 0.0 of all three; all three detectors flag 0.0 of 200 unmutated copies.

Metric: `/miss_rate/replay_walk/arg_change`. Expected: 1.0 (range 1.0-1.0); presence assertion misses 1.0 on argument and result changes and 0.0 on deleted calls; hash misses 0.0 everywhere.

Falsifier: replay-walk miss rate below 1.0 on any of the three mutation kinds, presence-assertion miss rate on deleted calls above 0.0, trajectory-hash miss rate above 0.0 on any kind, or any detector flagging an unmutated copy.

## 2026-11-30T02:52:30Z streamrestore proposal:2f71452e596a657af5ed8ea3b38cb7bbfccf6c6ae8baaa1ea3244c334725eb18

Hypothesis: over 200 seeded 120-turn synthetic trajectories (seed 7, vocabulary 8), where after an injected replacement at turn d the live continuation re-draws each remaining response with probability 0.05, a replay that does not restore the random-stream position has a trajectory hash differing from the live continuation in a share between 0.48 and 0.70 at d=100 (closed form about 0.59), rising monotonically as d falls (above 0.90 at d=60), while replay with the stream position restored differs in 0.0 of 200 at every d, and two unrestored replays agree with each other far more often than with live.

Metric: `/divergence/rate_without_restore_depth_100`. Expected: about 0.59 (range 0.48-0.70); monotone increase as injection depth falls; 0.0 with restore at every depth.

Falsifier: a non-monotone curve over depth, a nonzero divergence with stream restore at any depth, or rate_without_restore_depth_100 outside 0.48 to 0.70.

## 2026-11-30T03:52:36Z aggshare proposal:6ca9d107824d1749dafad7439400948856186ad4dd7075da6426679f20486102

Hypothesis: with one response byte flipped in a seeded 10% share of 200 synthetic 120-turn trajectories (seed 7, call share fixed at 0.6), per-step comparison without early stop gives corpus-level step agreement of at least 0.995 while per-trajectory exact match falls to about 0.90, so step agreement minus exact match lies in 0.08 to 0.12, and the chained trajectory hash flags exactly the perturbed trajectories (detection 1.0, false alarms 0.0 on unperturbed ones).

Metric: `/gap/share_0.1/step_agreement_minus_exact_match`. Expected: about 0.10 (range 0.08-0.12); step agreement at least 0.995.

Falsifier: a gap outside 0.08 to 0.12 at share 0.1, step agreement below 0.995, or hash detection differing from the exact perturbed set.

## 2026-11-30T04:17:56Z noisealarm proposal:526119973cd90ebe44bb7de3f4bf4030c3ea617f2bce4a746d27069d97b3c14f

Hypothesis: with a noise edit (timestamp, id or header-order byte in a response) drawn independently in 0.4 of 200 synthetic 120-turn trajectories (seed 7) and a signal edit (tool argument or result byte) in 0.1, the byte-exact rule alarms on every edited trajectory, so the share of its alarms that are noise-only is the closed form 0.36/0.46 (about 0.78); a tiered rule that masks the noise fields raises no alarm on noise-only trajectories and misses only the signal edits that land inside a masked field (drawn at probability 0.1).

Metric: `/alarm/byte_exact_noise_only_share`. Expected: about 0.78 (range 0.70-0.86).

Falsifier: a byte_exact_noise_only_share outside 0.70 to 0.86, or a byte-exact rule that fails to alarm on any trajectory with a noise or signal edit.

## 2026-12-02T07:02:30Z shuffledtrace proposal:4c1d05d69f9bb107a9193dd2401addfcbe7cde9efedf851fd4cb7628a226a945

Hypothesis: with call share 0.6 and independent turns, a caller that serves the tail of each synthetic trajectory (200 trajectories, 120 turns, seed 7) from the next trajectory's recorded responses mismatches each tail turn with probability 2*0.6*0.4 = 0.48, so the share of trajectories that diverge is about 1 - 0.52^L for tail length L; at cut 118 (L=2) it falls in 0.62 to 0.82 (closed form 0.7296). The shuffled row differs measurably from the 0.5 random stub row at cut 116 or 118.

Metric: `/shuffled_divergence_share/118`. Expected: about 0.73 (range 0.62-0.82).

Falsifier: the shuffled-trace divergence share at cut 118 falls outside 0.62 to 0.82, so tail turns are not independent Bernoulli draws at call share 0.6.

## 2026-12-02T08:21:11Z matchersweep proposal:504aa85d95921f14ed6c29f291ec35dee75faef6ab68caa08f17dac285f7458c

Hypothesis: over 200 synthetic 120-turn trajectories (seed 7, call share 0.6), each given exactly one mutation drawn uniformly from {reorder of two adjacent calls with different tools, argument drift on one call, one extra call}, strict matching flags 1.0 of trajectories, unordered matching with arguments flags about 2/3 (it misses reorders), and name-multiset matching flags about 1/3 (it catches only the extra call).

Metric: `/flagged_fraction_by_matcher/unordered_args`. Expected: about 0.667 (range 0.57-0.77); strict 1.0; name_multiset about 0.333.

Falsifier: unordered_args outside 0.57 to 0.77, strict below 1.0, or name_multiset outside 0.23 to 0.43.

## 2026-12-02T14:02:32Z repeatreplay proposal:a92ffbd6a6c6ceb4fde31eda4a071942c49c7f7eabc52d73f8021dea05defc82

Hypothesis: over 200 seeded synthetic trajectories of 120 turns (seed 7), 20 replays each against the recorded endpoint are byte-identical to the record in every trajectory (share 1.0), while a stub that re-draws each response with probability 0.001 (vocabulary 8, one value equal to the record) keeps all 20 replays identical in a share of at most 0.2 (closed form (1-0.001*7/8)^(120*20)).

Metric: `/replay/byte_identical_share`. Expected: 1.0 for the recorded endpoint; the re-drawing stub share (`/replay/redraw_stub_byte_identical_share`) at most 0.2.

Falsifier: any trajectory whose 20 recorded-endpoint replays are not all byte-identical (share below 1.0), or a re-drawing stub share above 0.2.

## 2026-12-06T00:52:23Z statediff proposal:d9f3da03c5ad0ef053cb422c652c8612c721fefd65b378ccc2c3a524eba43338

Hypothesis: over 200 synthetic 120-turn trajectories (seed 7, call share 0.6) in which each tool call writes one of 8 keys uniformly, a replay stub that reproduces every response byte but silently corrupts each state write with probability 0.01 is byte-identical on output in every trajectory (output mismatch 0.0), while its final state differs in about 1-0.99^8 = 0.077 of trajectories (only the last write per key survives), against about 0.51 if any corrupted write counted.

Metric: `/statediff/output_match_state_mismatch_rate`. Expected: about 0.077 (range 0.04-0.12); output mismatch rate exactly 0.0.

Falsifier: output_match_state_mismatch_rate outside 0.04 to 0.12, or any trajectory whose output bytes differ from the record under the state-corrupting stub.

## 2026-12-06T02:54:59Z levelflag proposal:32123d798addea83f782ad9d37390cfdd440f66da75c53e70a314ab552a83efd

Hypothesis: over 200 synthetic 120-turn trajectories (seed 7, call share 0.6), each given one perturbation drawn uniformly from {whitespace-only change to a model response, change of one model response that flips its tool-call decision, change of one tool result carrying no call}, the chained-hash level flags 1.0 of trajectories, the tool-name-sequence level flags about 1/3 (only the decision flip), and the final-decision level flags at most 1/3; the no-perturbation control flags 0.0 at every level.

Metric: `/divergence_flag_rate_by_level_and_perturbation/tool_sequence/mixed`. Expected: about 0.333 (range 0.25-0.42); hash level 1.0; control 0.0.

Falsifier: the hash level flags below 1.0, the control flags above 0.0 at any level, or the tool-name-sequence flagged share falls outside 0.25 to 0.42.

## 2026-12-06T03:25:07Z hiddendiv proposal:d064ee9bcf5cbee5a0791af035a9fc5df39f5489e6490b5b4bfe0481225ecd5e

Hypothesis: over 200 synthetic 120-turn trajectories (seed 7, call share 0.6), a stub that re-draws each response with probability 0.001 (vocabulary 8, one value equal to the record) leaves at least half of the diverged trajectories (any response differs from the record) with a terminal pass flag identical to the record. In the synthetic model the pass flag is decided by the final response alone, so a re-draw changes it only when it lands on that response.

Metric: `/summary/hidden_divergence_fraction`. Expected: at least 0.5 (range 0.5-1.0).

Falsifier: hidden_divergence_fraction below 0.5 over 200 trajectories at seed 7, or no diverged trajectories at all.

## 2026-12-06T06:14:49Z omission proposal:7b311d0f8bc170492be3e54f88163677372c677856c661d6a7f7f649bdb748ff

Hypothesis: over 200 synthetic 120-turn trajectories (seed 7, call share 0.6), one pre-hash omission of a random LlmResponse step is detected by the chain-only check in 0.0 of trajectories (the chain is computed over the already-shortened record), while post-hash modification and post-hash deletion are detected in 1.0; a witness record that captured each step independently with probability 0.9 detects the pre-hash omission in about 0.9 of trajectories.

Metric: `/per_fault/omission/chain_only_detected_rate`. Expected: equals 0.0; witness-assisted rate (`/per_fault/omission/witness_detected_rate`) about 0.9, range 0.85 to 0.95.

Falsifier: any pre-hash omission flagged by the chain-only check, any post-hash modification or deletion missed by it, or a witness-assisted omission detection rate outside 0.85 to 0.95.

## 2026-12-06T07:31:55Z stopmode proposal:fc1e65af28a420d0c48207dffbb71266d13461db34cc7436743f344325707b8f

Hypothesis: over 200 synthetic 120-turn trajectories (seed 7) with one planted divergence each, drawn uniformly from reorder, argument change and text-only change, a strict-stop replay (reports the first differing step only) and a report-all replay (reports every differing step) agree on whether the run diverged in every trajectory. They disagree on the reported divergence set whenever a second downstream divergence was induced; the induced second divergence applies with probability 0.5 to reorder and argument-change plants only, so the closed-form disagreement rate is 0.5 x 2/3 = 0.3333.

Metric: `/verdicts/strict_vs_report_disagreement_rate`. Expected: at least 0.30 (range 0.30-0.37).

Falsifier: a disagreement rate below 0.25 or above 0.45 over 200 trajectories at seed 7, or any trajectory where the two modes disagree on whether the run diverged.

Result note (stopmode): observed 0.45, at the upper edge of the falsifier bound and above the closed form 0.3333 because a reorder swap changes two steps without any cascade; the closed form did not account for that.

## 2026-12-06T07:39:43Z oracledisagree proposal:7ea1908704d01fcd32779fc6ae819babef36dd261a8ff7f03a52c53178eff4d3

Hypothesis: over 200 synthetic 120-turn trajectories (seed 7), each given one planted hidden-state difference drawn uniformly from {RNG-seed change that alters no response and no state write, corrupted state write with byte-identical responses, changed response byte}, an output-only oracle reports a divergence in about 1/3 of trajectories (only the changed response) and a state-aware oracle (output plus final state) in about 2/3, so the two verdicts disagree in about 1/3. The no-difference control disagrees in 0.0 and the state-aware oracle never reports fewer divergences than the output-only oracle.

Metric: `/verdicts/output_vs_state_oracle_disagreement_rate`. Expected: about 0.333 (range 0.27-0.40); control 0.0.

Falsifier: a disagreement rate outside 0.27 to 0.40 over 200 trajectories at seed 7, a nonzero control disagreement, or any trajectory where the output-only oracle diverges and the state-aware oracle does not.

## 2026-12-06T08:59:48Z stalematch proposal:5b0ba930ed78f8b029450350d54fd7f517d5cb6d1273b873fe135eb91862c21d

Hypothesis: on synthetic trajectories where each tool call's arguments are edited with probability 0.2 and the forked run may also drop or insert calls, position matching returns a wrong recorded entry for at least 0.15 of served calls, while signature matching returns a wrong entry for under 0.02 of them. An always-first-entry row is reported as a degenerate baseline. Tool-call arguments carry a unique call id, so the signature rule cannot return a wrong entry by collision; a miss (no entry returned) is counted separately and is not a wrong entry.

Metric: `/wrong_entry_rate/position/edit_rate_0.2`. Expected: at least 0.15 (range 0.15-1.0); signature rate below 0.02.

Falsifier: position wrong-entry rate at edit rate 0.2 below 0.15, or signature rate at or above 0.02.

## 2026-12-06T09:16:46Z unrecorded proposal:587d97741d6bfe1947fcb87e8be22d97d607e242a0cac9e16d14c323ff29d0ac

Hypothesis: on 200 synthetic 120-turn trajectories (seed 7, call share 0.6) forked at depth 100, with a per-call novel-route probability of 0.02 and a per-call adjacent-reorder probability of 0.05, the share of forks that reach at least one unrecorded call is within 0.15 to 0.30 (closed form 1-(1-0.6*0.02)^20 = 0.214), rises as the fork depth shrinks (about 0.51 at depth 60), and is 0.0 at depth 120. Reorder-only forks count no unrecorded calls and are reported separately. SIMULATED: no real agent is run.

Metric: `/unrecorded_route_share_by_depth/d100`. Expected: about 0.21, range 0.15 to 0.30.

Falsifier: share at depth 100 outside 0.15 to 0.30 over 200 trajectories at seed 7, non-zero share at depth 120, or a non-monotone share across depths 120, 100, 60, 0.

## 2026-12-06T14:26:25Z dropfrac proposal:88a9af5d24c0d6a5234d52fc0b294d0819ced1896cd4d3d98f599a1308e8e712

Hypothesis: on 200 synthetic 120-turn trajectories (seed 7), where each response step is dropped before hashing with probability 0.01 (trajectories with at least one drop only), a chain-only check detects 0.0 of drops, while a witness capturing each step independently with probability 0.9 detects about 0.946 (closed form: expectation of 1-0.1^k over Binomial(120,0.01) conditioned on k>=1), rising towards 1.0 as drop fraction grows to 0.05. A single dropped final step is detected by the witness in about 0.9 of trajectories and by the chain in 0.0. SIMULATED: no real agent is run.

Metric: `/detection_rate_by_drop_fraction/f0.01/witness`. Expected: about 0.946 (range 0.90-0.98); chain-only 0.0.

Falsifier: witness rate at drop fraction 0.01 outside 0.90 to 0.98, any chain-only detection of a pre-hash drop, or a witness rate that falls as drop fraction rises from 0.01 to 0.05.

Result note (dropfrac): observed witness rate 0.9230769230769231 at drop fraction 0.01, inside the 0.90-0.98 range; chain-only 0.0 everywhere; witness rate rose with drop fraction.

## 2026-12-06T14:51:32Z ckptgap proposal:b53b80e691f5763bb4702cd5d64c165d138ff5cf64f2e5b76fbe005b2d3d630b

Hypothesis: on 200 synthetic 120-turn trajectories (seed 7), with the last m=5 turns removed, a checkpoint taken every c=50 turns (latest at turn 100) detects the truncation in 0.0 of trajectories because the cut does not cross the latest checkpoint, while c=10 detects 1.0; a chain-only self-check detects 0.0 at every c and m. Detection reaches 1.0 once m exceeds 20. SIMULATED: no real agent is run.

Metric: `/rows/0/detection_rate` (row 0 is c=50, m=5). Expected: 0.0.

Falsifier: any nonzero detection_rate at c=50, m=5, any nonzero chain-only detection, or detection below 1.0 at m=21.

Result note (ckptgap): row 0 detection_rate 0.0 as expected; chain-only 0.0 everywhere; 1.0 at m=21 for c=50. c=30 gives a checkpoint at turn 120, so it detects at m=5.
