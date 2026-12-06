# agentreplay

**Deterministic trajectory format and replay/injection engine for LLM
agents.** Capture a run, rewind to any step, inject a different tool
result or model response, continue — all with byte-identical replay
semantics. Trajectory steps are content-addressed by a chained SHA-256
so any divergence is immediately detectable.

![status: initial scaffold](https://img.shields.io/badge/status-initial%20scaffold-lightgrey)
![language: Rust](https://img.shields.io/badge/language-Rust-blue)
![license: MIT](https://img.shields.io/badge/license-MIT-blue)

## Why

Agent debuggers today are tracing (LangSmith, Phoenix) or screen
recording. There is no replay + inject + continue tool that treats a
trajectory as a replayable program. Every working practitioner has
rebuilt a bad version of this in-house.

## What is in this scaffold

- `Step` enum (`LlmRequest`, `LlmResponse`, `ToolCall`, `ToolResult`,
  `Terminal`) with byte-identical serialization.
- `Trajectory` with `step_hashes` and `trajectory_hash` content-chain
  hashing.
- `inject(t, at, replacement)` — pre-serve step `at`, drop the tail.
- `ReplayEndpoint` trait: implementors return response bytes for a
  given request-bytes. HTTP-free; this crate never pulls a client.
- `RecordedEndpoint::from_trajectory(&t)` — a stub endpoint that
  replays the trajectory's own captured LlmResponse bytes in order.
  Primary use: a reproducibility smoke test for the plumbing.
- `replay(&t, &mut endpoint) -> ReplayReport`: pre-reg §2 byte-identical
  replay. Walks the trajectory, invokes the endpoint on every
  LlmRequest, compares its output to the next LlmResponse, stops at
  the first byte mismatch and names the drifted step (pre-reg §4:
  no "replayed close enough").
- `agentreplay hash`, `agentreplay inject`, `agentreplay replay` CLIs.
  `replay` exits 1 on drift so pipelines can gate.

Not in this commit (openly tracked):

- `agentreplay record --wrap <command>` — a shim that captures a run.
- Reference adapters for OpenAI-compatible / Anthropic / local
  llama.cpp endpoints (built on `ReplayEndpoint`).
- Deterministic seed capture so same trajectory + same seed = same
  continuation on a live endpoint.

## Usage (scaffold)

```sh
cargo install --path .
agentreplay hash trajectory.json
agentreplay inject trajectory.json --at 3 --replacement step.json modified.json
agentreplay replay trajectory.json  # reproducibility smoke test
```

## License

MIT. See `LICENSE`.

## Chance floor

`agentreplay chance` scores never-calls, always-calls and seeded random callers
against tool-call-presence assertions derived from synthetic trajectories.
In `results/636-chance-floor.json` the random caller passes 0.4975 of 24000
assertions, never-calls 0.3956 and always-calls 0.6044 (call share 0.6).
Reproduce: `cargo run --locked -q --release -- chance --seed 7 --trajectories 200 --turns 120 --call-share 0.6 --out results/636-chance-floor.json`

## Cut-point floor

`agentreplay cutpoint` serves the first k turns of synthetic trajectories from
the record and the rest from a never-calls, always-calls or seeded random stub,
and reports the share of trajectories whose tool-call sequence diverges.
In `results/653-cutpoint-floor.json` the random stub diverges in 0.925 of 200
trajectories at cut 116 (last 4 of 120 turns), 0.73 at cut 118 and 1.0 at cut 100.
Reproduce: `cargo run --locked -q --release -- cutpoint --seed 7 --trajectories 200 --turns 120 --call-share 0.6 --cuts 0,60,100,110,114,116,118,120 --out results/653-cutpoint-floor.json`

## Consistency floor

`agentreplay consistency` runs a uniform random caller R times per task and
reports pairwise structural consistency (same tool sequence) and argument
consistency (same tools and arguments) against the closed forms T^-L and (T*A)^-L.
In `results/690-consistency-floor.json` (5 tools, 4 argument values, 3 calls, 10 runs,
4000 tasks) the random caller scores 0.007794444444444444 structural against
0.008 closed form, and 0.0001388888888888889 argument against 0.000125.
Reproduce: `cargo run --locked -q --release -- consistency --seed 7 --tasks 4000 --runs 10 --calls 3 --tools 5 --arg-values 4 --out results/690-consistency-floor.json`

## Empty-answer floor

`agentreplay emptyfloor` scores empty, constant and seeded random policies on synthetic tasks where a share of graders accept any output and a share of tasks is unsolvable.
In `results/729-emptyfloor.json` the empty and constant policies each succeed on 0.2005 of 4000 tasks, equal to the observed accepting share (0.2005), and the random policy on 0.201.
Reproduce: `cargo run --locked -q --release -- emptyfloor --seed 7 --tasks 4000 --accept-share 0.2 --unsolvable-share 0.38 --out results/729-emptyfloor.json`

## Order sweep

`agentreplay ordersweep` serves synthetic trajectories through a stub whose uncached steps flip a tool-call decision with a set probability, and sweeps the cached-step share (a stand-in for replay order and prompt-cache state).
In `results/769-ordersweep.json` the share of 200 trajectories whose replay drifts is 0.47 at cache share 0, 0.41 at 0.25, 0.26 at 0.5, 0.095 at 0.75 and 0.0 at 1 (range 0.47, flip probability 0.005, 120 turns).
Reproduce: `cargo run --locked -q --release -- ordersweep --seed 7 --trajectories 200 --turns 120 --flip-prob 0.005 --cache-shares 0,0.25,0.5,0.75,1 --out results/769-ordersweep.json`

## Perturbation divergence

`agentreplay perturb` changes one recorded tool result per synthetic trajectory, carries the change into the next request, and replays against a request-sensitive stub (changes its response with probability 0.3 on a differing request) and against the position-keyed recorded endpoint.
In `results/808-perturb.json` the request-sensitive stub flags drift at the first affected response in 0.305 of 200 trajectories (61 of 200), and the recorded endpoint flags 0.0.
Reproduce: `cargo run --locked -q --release -- perturb --seed 7 --trajectories 200 --turns 120 --sensitivity 0.3 --out results/808-perturb.json`

## Drift score

`agentreplay driftscore` applies one seeded mutation to each synthetic trajectory (byte flip, adjacent response reorder, dropped response, tail truncation, 50 of 200 each) and replays it against an endpoint built from the unmutated record.
In `results/960-driftscore.json` replay names the injected step in 0.5 of 200 trajectories: byte flips and reorders in 1.0 each, dropped responses and tail truncations in 0.0 (flagged_rate 0.5, 120 turns).
Reproduce: `cargo run --locked -q --release -- driftscore --seed 7 --trajectories 200 --turns 120 --out results/960-driftscore.json`

## Hash detector floor

`agentreplay hashdetect` applies the driftscore mutations (50 of 200 each: byte flip, adjacent response reorder, dropped response, tail truncation) and compares the chained `trajectory_hash` against the unmutated record.
In `results/966-hashdetect.json` the hash comparison detects every drift type at a detection_rate of 1.0, including dropped responses and tail truncations that the replay walk in `results/960-driftscore.json` flags in 0.0, and flags 0.0 of 200 unchanged copies (120 turns).
Reproduce: `cargo run --locked -q --release -- hashdetect --seed 7 --trajectories 200 --turns 120 --out results/966-hashdetect.json`

## Boundary floor

`agentreplay boundary` sweeps the share of non-deterministic boundary turns in synthetic records (vocabulary 8, re-draw probability 0.5) and compares cut-point replay with a constant-output row on trajectory-level exact match.
In `results/1031-boundaryfloor.json` the cut-point exact-match rate is 1.0 at share 0.0, 0.58 at 0.01, 0.395 at 0.02, 0.1 at 0.05 and 0.0 at 0.1, while the constant-output row stays at 0.0 of 200 trajectories; the first share where the two are indistinguishable is 0.1.
Reproduce: `cargo run --locked -q --release -- boundary --seed 7 --trajectories 200 --turns 120 --vocab 8 --redraw-prob 0.5 --shares 0.0,0.01,0.02,0.05,0.1,0.2,0.5 --out results/1031-boundaryfloor.json`

## Recorded-share floor

`agentreplay recordedshare` fixes the boundary share at 0.05 (vocabulary 8, re-draw probability 0.5) and sweeps the share of boundary turns captured in the record, comparing trajectory-level exact match with the closed form (1 - s(1-r)p(1-1/V))^T.
In `results/1035-recordedshare.json` exact match is 0.07 at recorded share 0.0, 0.135 at 0.25, 0.245 at 0.5, 0.565 at 0.75 and 1.0 at 1.0 over 200 trajectories; the closed form gives 0.07035955875120306 at 0.0 and 0.2672073032568797 at 0.5, and the curve is monotone.
Reproduce: `cargo run --locked -q --release -- recordedshare --seed 7 --trajectories 200 --turns 120 --vocab 8 --redraw-prob 0.5 --boundary-share 0.05 --recorded-shares 0.0,0.25,0.5,0.75,1.0 --out results/1035-recordedshare.json`

## Tool-mutation miss rate

`agentreplay toolmiss` flips one byte of a tool-call argument or a tool result, or deletes one tool call with its result, in synthetic trajectories, leaving every model response byte-identical, and reports each detector's miss rate.
In `results/1068-toolmiss.json` the replay walk misses 1.0 of 200 trajectories for each of the three mutations, the presence assertions miss 1.0 of argument and result changes and 0.0 of deleted calls, and the trajectory hash misses 0.0 of all three; no detector flags any of 200 unchanged copies (0.0).
Reproduce: `cargo run --locked -q --release -- toolmiss --seed 7 --trajectories 200 --turns 120 --call-share 0.6 --out results/1068-toolmiss.json`

## Stream-restore floor

`agentreplay streamrestore` sweeps the injection depth and compares the chained
trajectory hash of a replay with the live continuation, with and without
restoring the random-stream position. In `results/1084-streamrestore.json` the
unrestored replay diverges in 0.795 of 200 trajectories at depth 100 (pre-registered
range 0.48 to 0.70, so the hypothesis is refuted), 0.99 at depth 60 and 0.25 at
depth 116. The restored replay diverges in 0.0 at every depth, and two unrestored replays
agree with each other in 1.0. The pre-registered closed form (0.5912771074244687 at depth 100) compared
the replay with the record, not with an independent live stream; the post-hoc two-stream form gives 0.831943667270618.
Reproduce: `cargo run --locked -q --release -- streamrestore --seed 7 --trajectories 200 --turns 120 --redraw-prob 0.05 --vocab 8 --depths 0,20,60,100,116,120 --out results/1084-streamrestore.json`

## Aggregate agreement floor

`agentreplay aggshare` flips one response byte in a seeded share of synthetic trajectories and compares corpus-level step agreement, per-trajectory exact match and chained-hash detection.
In `results/1095-aggshare.json` at perturbed share 0.1 of 200 trajectories, step agreement is 0.9991666666666666 and exact match 0.9, a gap of 0.09916666666666663; the chained hash flags 20 of 20 perturbed trajectories with a false-alarm rate of 0.0.
Reproduce: `cargo run --locked -q --release -- aggshare --seed 7 --trajectories 200 --turns 120 --shares 0.0,0.01,0.05,0.1,0.25 --out results/1095-aggshare.json`

## Noise-alarm floor

`agentreplay noisealarm` applies seeded noise edits (a byte in a response's noise field) and signal edits (a tool argument or result byte) to synthetic trajectories, and compares a byte-exact rule with a tiered rule that masks the noise field.
In `results/1100-noisealarm.json` the byte-exact rule raises 88 alarms in 200 trajectories, of which 75 (0.8522727272727273) are noise-only, with 0 alarms on unedited trajectories and 0 missed edits. The tiered rule raises 13 alarms on 13 signal-edited trajectories (signal miss rate 0.0). The share is inside the pre-registered range 0.70 to 0.86 but above the closed form about 0.78, because the drawn shares were 75 noise-only and 13 signal trajectories.
Reproduce: `cargo run --locked -q --release -- noisealarm --seed 7 --trajectories 200 --turns 120 --noise-share 0.4 --signal-share 0.1 --mask-overlap 0.1 --out results/1100-noisealarm.json`

## Shuffled-trace floor

`agentreplay shuffledtrace` serves the first k turns from the record and the tail from the next trajectory's recorded responses, which matches the call share unlike the 0.5 random stub.
In `results/1530-shuffledtrace.json` the shuffled-trace tail diverges in 0.735 of 200 trajectories at cut 118, 0.92 at cut 116 and 0.985 at cut 114; the closed form at cut 118 is 0.7296.
Reproduce: `cargo run --locked -q --release -- shuffledtrace --seed 7 --trajectories 200 --turns 120 --call-share 0.6 --cuts 0,100,114,116,118,120 --out results/1530-shuffledtrace.json`

## Matcher sweep

`agentreplay matchersweep` applies exactly one seeded mutation (adjacent reorder, argument drift or extra call, drawn uniformly) to each synthetic trajectory's tool-call sequence and reports the flagged fraction under three matchers.
In `results/1540-matchersweep.json` strict matching flags 1.0 of 200 trajectories, unordered matching with arguments flags 0.66 and name-multiset matching flags 0.325 (closed forms 1.0, 0.6667 and 0.3333).
Reproduce: `cargo run --locked -q --release -- matchersweep --seed 7 --trajectories 200 --turns 120 --call-share 0.6 --out results/1540-matchersweep.json`

## Repeat-replay stability

`agentreplay repeatreplay` replays each synthetic trajectory 20 times against the recorded endpoint and against a stub that re-draws a response with probability 0.001.
In `results/1603-repeatreplay.json` the recorded endpoint gives a byte-identical share of 1.0 with 0 model calls, and the re-drawing stub 0.095 of 200 trajectories (closed form 0.1223439074647696).
Reproduce: `cargo run --locked -q --release -- repeatreplay --seed 7 --trajectories 200 --turns 120 --repeats 20 --redraw-prob 0.001 --vocab 8 --out results/1603-repeatreplay.json`

## State-diff floor

`agentreplay statediff` replays synthetic trajectories whose tool calls each write one of 8 keys, with a stub that reproduces every response byte but corrupts each state write with probability 0.01.
In `results/1965-statediff.json` the output mismatch rate is 0.0, while the final state differs in 0.055 of 200 trajectories (closed form 0.07725530557208005) and any-write divergence is 0.505.
Reproduce: `cargo run --locked -q --release -- statediff --seed 7 --trajectories 200 --turns 120 --call-share 0.6 --keys 8 --corrupt-prob 0.01 --out results/1965-statediff.json`

## Comparison-level floor

`agentreplay levelflag` gives each synthetic trajectory one seeded perturbation (whitespace-only change to a model response, a flipped tool-call decision, or a changed tool result) and reports the flagged share at three comparison levels.
In `results/2003-levelflag.json` over 200 trajectories the chained-hash level flags 1.0, the tool-name-sequence level 0.295 (bootstrap 95% interval 0.23 to 0.36) and the final-decision level 0.005; the no-perturbation control flags 0.0 at every level.
Reproduce: `cargo run --locked -q --release -- levelflag --seed 7 --trajectories 200 --turns 120 --call-share 0.6 --out results/2003-levelflag.json`

## Hidden divergence

`agentreplay hiddendiv` replays synthetic trajectories against a stub that re-draws each response with a small probability, and reports the share of diverged trajectories whose terminal pass flag still matches the record. In the synthetic model the pass flag is decided by the final response alone.
In `results/2009-hiddendiv.json` 26 of 200 trajectories diverge (share 0.13) and 26 of those 26 keep the recorded pass flag (hidden_divergence_fraction 1.0).
Reproduce: `cargo run --locked -q --release -- hiddendiv --seed 7 --trajectories 200 --turns 120 --call-share 0.6 --redraw-prob 0.001 --vocab 8 --out results/2009-hiddendiv.json`

## Omission detection

`agentreplay omission` applies one seeded fault per trajectory copy (post-hash modification, post-hash deletion, pre-hash omission of a response step) and scores a chain-only check against a check that also compares an independent witness record capturing each step with probability 0.9.
In `results/2046-omission.json` the chain-only check detects 0.0 of 200 pre-hash omissions and 1.0 of 200 post-hash modifications and deletions; the witness-assisted check detects 0.925 of the omissions.
Reproduce: `cargo run --locked -q --release -- omission --seed 7 --trajectories 200 --turns 120 --witness-capture 0.9 --out results/2046-omission.json`

## Strict-stop versus report-all

`agentreplay stopmode` plants one divergence per synthetic trajectory (reordered responses, changed tool arguments, or a text-only change) and compares a strict-stop verdict (first differing step) with a report-all verdict (every differing step). A second downstream divergence is induced with probability 0.5 for reorder and argument plants.
In `results/2063-stopmode.json` over 200 trajectories the two modes disagree on whether the run diverged in 0.0 and on the reported divergence set in 0.45 (closed form 0.3333333333333333). A swap of two responses changes two positions by itself, so the reorder plants disagree in 1.0 of 64, argument plants in 0.38235294117647056 of 68 and text-only plants in 0.0 of 68.
Reproduce: `cargo run --locked -q --release -- stopmode --seed 7 --trajectories 200 --turns 120 --cascade-prob 0.5 --out results/2063-stopmode.json`

## Oracle disagreement

`agentreplay oracledisagree` plants one hidden-state difference per synthetic trajectory (an RNG-seed change that alters no response and no state write, a corrupted state write with byte-identical responses, or a changed response byte) and compares an output-only oracle with a state-aware oracle (responses plus final state digest).
In `results/2064-oracledisagree.json` over 200 trajectories the output-only oracle flags 73 and the state-aware oracle 138; the two verdicts disagree in 0.325 (closed form 0.3333333333333333), the no-difference control disagrees in 0.0, and the output-only oracle never flags a trajectory the state-aware oracle misses (0 of 200).
Reproduce: `cargo run --locked -q --release -- oracledisagree --seed 7 --trajectories 200 --turns 120 --out results/2064-oracledisagree.json`

## Stale-entry floor (SIMULATED)

`agentreplay stalematch` serves a forked run's tool calls from the recording by position or by argument signature, with drop probability 0.05 and insert probability 0.05, and reports the wrong-entry rate per rule and edit rate. A signature miss returns nothing and is counted separately; call arguments carry a unique id, so the signature rule cannot return a wrong entry by construction.
In `results/2080-stalematch.json` at edit rate 0.2 position matching returns a wrong entry for 0.7872 of served calls (bootstrap 95% interval 0.7662 to 0.8073), signature matching for 0.0, and the always-first-entry row for 0.989; the signature rule misses 0.2455 of calls at that edit rate. Position matching is already wrong for 0.7029 of calls at edit rate 0, because the drops and inserts shift every later index.
Reproduce: `cargo run --locked -q --release -- stalematch --seed 7 --trajectories 200 --turns 120 --call-share 0.6 --edit-rates 0,0.05,0.1,0.2,0.4 --out results/2080-stalematch.json`

## Unrecorded-route share (SIMULATED)

`agentreplay unrecorded` forks synthetic recorded runs at a depth and lets the
simulated agent take a never-recorded tool call with a per-call probability, or
swap adjacent calls (which reuses recorded calls). It reports the share of forks
that reach a call with no recording. No real agent is run.
In `results/2085-unrecorded.json` (novel-route probability 0.02, reorder
probability 0.05) the share is 0.21 at depth 100, 0.51 at depth 60, 0.725 at
depth 0 and 0.0 at depth 120. The reorder-only share at depth 100 is 0.335.
Reproduce: `cargo run --locked -q --release -- unrecorded --seed 7 --trajectories 200 --turns 120 --call-share 0.6 --novel-prob 0.02 --reorder-prob 0.05 --depths 0,60,100,120 --out results/2085-unrecorded.json`

## Drop-before-logging detection (SIMULATED)

`agentreplay dropfrac` drops each response step of synthetic runs before
hashing with a given probability and reports the detection rate, among runs
with at least one drop, of a chain-only check and of an independent witness
that captured each step with probability 0.9. No real agent is run.
In `results/2134-dropfrac.json` the chain-only rate is 0.0 at every drop
fraction; the witness rate is 0.9230769230769231 at drop fraction 0.01 (156
runs with a drop), 0.9666666666666667 at 0.02 and 0.995 at 0.05. Dropping only
the final response step gives a witness rate of 0.88 and a chain-only rate of 0.0.
Reproduce: `cargo run --locked -q --release -- dropfrac --seed 7 --trajectories 200 --turns 120 --witness-capture 0.9 --fractions 0.01,0.02,0.05 --out results/2134-dropfrac.json`

## Checkpoint gap under tail truncation (SIMULATED)

`agentreplay ckptgap` removes the last m turns (and the terminal step) of
synthetic 120-turn runs and reports the detection rate of a chain-only check
and of a check against a checkpoint taken every c turns. No real agent is run.
In `results/2139-ckptgap.json` the chain-only rate is 0.0 in every row. At c=50
(latest checkpoint at turn 100) the checkpoint rate is 0.0 at m=5 and 1.0 at
m=21; at c=10 it is 1.0 at m=5. At c=30 the latest checkpoint falls at turn 120,
so the rate is 1.0 at m=5.
Reproduce: `cargo run --locked -q --release -- ckptgap --seed 7 --trajectories 200 --turns 120 --periods 50,30,10 --truncations 5,21,60 --out results/2139-ckptgap.json`
