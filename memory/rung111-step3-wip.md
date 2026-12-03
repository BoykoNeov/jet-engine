---
name: rung111-step3-wip
description: "Rung 111 steps 3-5 (Fly it on two shafts) — ON MAIN since 2026-12-03 (bbe99e4, pushed); speed solved by fast_joint; tree red until steps 4-5"
metadata:
  node_type: memory
  type: project
  originSessionId: 6ec4edbd-c9ac-4939-a35b-1e5f78126166
  modified: 2026-12-03T19:48:25.757Z
---

State 2026-12-03 (second session). Everything is on `main` and pushed (`bbe99e4`); the old local branch
`rung111-fly-two-shafts-wip` is fully merged (left in place: deleting a branch needs the user's OK). See
[[push-on-main-always]].

**Speed — SOLVED (user chose "speed up the solver"):** `TwoSpoolCore::fast_joint` (off by default — oracle and rungs
38–111 bit for bit), turned on only in `sandbox_two_shaft::build`. The default (0, 1.6) engine has `fan: None` (rung
38/39 path, 1e-13 bar): its free-LP re-solve crawled at rounding noise to the 200-pass cap. Census on vs off: 0 class
changes, thrust ≤ 9e-8 relative (micronewtons near idle). Points now 20–170 ms (bypass 0), 0.1–0.7 s (turbofan). A
refusal at the edge of running still walks ~50 passes (~1.7 s): a genuine no-root walk; kept (faster = other words).

**Step 3 page done in `template.html`:** two-shaft tiles (`fly2-tiles`), PERF_TWO rows, map card toggle LP/fan vs HP
(`mapWhich`, `mapAt`), fan map + stall knobs, pi_f knob shown at bypass 0, turbofan on table gases = slow (run on
release). Slam on two shafts refused in words (`slam_precheck`) until step 4.

**Still red:** 12 browser checks (`browser.mjs` opening fly checks expect `nu` — rewrite for two shafts on the default
design, or set pi_f 1 for the one-shaft slam/AB checks), `sandbox_experiments` (exp 9–11, step 5), `sandbox_page`
Try-this slam entry (step 4). Next: browser checks for step 3, then step 4 (two-shaft slam + AB at bypass 0, anchor
D8), then step 5 (experiments, spec, CLAUDE.md row, notes, splice, republish both pages).

**Why:** the next session must not re-derive the speed cause or look for a branch.
