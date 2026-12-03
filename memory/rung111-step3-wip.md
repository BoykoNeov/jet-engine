---
name: rung111-step3-wip
description: "Rung 111 step 3 (Fly it on two shafts) is PARKED on local branch rung111-fly-two-shafts-wip (not pushed), 2026-12-03 — tree red on 2 page tests; the open problem is speed: a two-shaft point takes 0.25-3 s on the thermally perfect gas"
metadata:
  node_type: memory
  type: project
  originSessionId: 6ec4edbd-c9ac-4939-a35b-1e5f78126166
  modified: 2026-12-03T15:31:19.197Z
---

State at session end 2026-12-03. The model half of rung 111 is on `main` (`7b983e8`, `5c07373`, pushed).
Step 3, *Fly it* on the one engine, is committed on the **local** branch `rung111-fly-two-shafts-wip`. It is not
pushed, because pushing a new branch needs the user's OK. `main` is clean.

**Done on the branch:**
- `rust/src/sandbox_two_shaft.rs` routes `fly`, `running_point` and `map_lines` to two shafts when the fan pressure
  ratio is above 1 or the bypass ratio above 0.
- `FlySettings` gains `fan_map` and `phi_surge_fan`, plus `FlySettings::one_shaft()` (the opening design with the fan
  pressure ratio at 1).
- Tests that pin the one-shaft engine now use the fan pressure ratio 1.
- New tests in `rust/tests/sandbox_two_shaft.rs`:
  - gate 11: the opening point equals the Design run to 1e-6, measured on 9 cases;
  - gate 10: refusals come back in words;
  - a fan past its stall line comes back as a word, never `-inf`.
- The 402 equilibrium panics are fixed: station 4 is frozen on a fresh gas, because a clone is empty.

**Still red:**
- `sandbox_experiments` fails with `no key "nu"`.
- `sandbox_page`'s experiment fails: the afterburner on two shafts is still refused, because step 4 is not built.
- Both come from the default design now flying two shafts.
- The page itself (`docs/sandbox/template.html`) is not updated yet.

**Census** (2 400 requests: 5 designs × 2 build flights × 3 gases × 5 flights × throttle sweep):
- 0 panics, 0 non-finite numbers;
- 1 871 ok, 1 of them with the fan past its stall line;
- the rest refused in words: 335 "turbine cannot pay for this fan", 103 nozzle, 88 below idle, 2 speed floor.

**The open problem — speed:**
- A two-shaft point on the thermally perfect gas takes 0.25-3 s; the one-shaft engine takes 4 ms. Worst case is
  25 s (a below-idle refusal).
- The cause is rung 110's joint `(f, pt4)` loop, a plain repeat-until-agree loop (fixed-point iteration). It takes
  26 passes at 1300 K, 121 at standing 900 K with a fan, and 207 for the default bypass-0 design standing at 700 K.
  Each pass costs about 10-24 ms.
- The default (0, 1.6) design also runs the fan loop.
- The choice is the user's, not yet asked:
  - (a) speed up the loop, for example with a secant or Anderson step on `pt4` in the fan-only branch. This moves
    rung 110/111's numbers at about 1e-10, so their measured counts must be re-checked.
  - (b) accept the speed: on two shafts the page treats the table gases as "slow" (run when the slider is let go),
    streams the running line with progress, and gives every wait a ceiling.
- Was about to consult the advisor on this.

**Why:** the next session must not re-derive the speed cause, and must know the branch exists.

**How to apply:**
1. `git checkout rung111-fly-two-shafts-wip`.
2. Ask the user (a)/(b).
3. Then do the page work, step 4, then step 5, as listed in the session summary's pending tasks.

Related: [[rung111-decisions]].
