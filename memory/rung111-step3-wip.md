---
name: rung111-step3-wip
description: "Rung 111 steps 3-5 (Fly it on two shafts) — ON MAIN; step 4a slam (0dce076) pushed; afterburner + page 4b in progress 2026-12-03; step 5 left"
metadata:
  node_type: memory
  type: project
  originSessionId: 6ec4edbd-c9ac-4939-a35b-1e5f78126166
  modified: 2026-12-03T20:40:08.168Z
---

State 2026-12-03 (third session). Everything on `main` (see [[push-on-main-always]]); the merged local branch
`rung111-fly-two-shafts-wip` is left (deleting needs the user's OK).

**Speed — SOLVED:** `TwoSpoolCore::fast_joint`, on only in `sandbox_two_shaft::build` (off ⇒ oracle bit for bit).

**Step 4a (0dce076, pushed):** `src/sandbox_two_slam.rs` — the slam on two shafts at bypass 0 is the Controls view's
rung 40/43 march on a plant built from Fly it's own engine (`plant`), ρ = 1. Stops classified by the Controls rules.
Endpoints = Fly it's points ≤1.4e-10. One-shaft slam tests pinned to `FlySettings::one_shaft()`.

**Step 4 afterburner (then uncommitted):** `ab_point` = the plant's equilibrium with `ab_w` 1/0, re-read once
(reset `ab_last` first), stations via `TwoSpoolCore::try_core_stations` + `afterburner::lp_exit`. Opening rule at the
design point = Design view's lit run (≤5e-11). Refused: equilibrium gas (a 2nd burn panics on a reused Gas), unlit with
an opened throat. Fixed a real crash: rung 40's closure used the PANICKING `t_from_h_c` (Mach 1.4 lit request) —
now `try_`. Page 4b: slam chart/table/map read `two` columns via `mapWhich` (+ `slam-which` toggle); browser.mjs
two-shaft slam + lit AB checks replace the "refused for now" one.

**Left:** run build.ps1 + check.ps1 (screenshots), Try-this "Slam the throttle faster" re-measured on two shafts, step 5
(experiments 9–11, spec incl. fast_joint + ~1.7 s edge refusals, CLAUDE.md row, notes, splice, republish both pages).

**Why:** the next session must not re-derive the plant route or the refusals' reasons.
