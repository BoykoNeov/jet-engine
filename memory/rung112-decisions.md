---
name: rung112-decisions
description: "Rung 112 = roadmap B2 'real seconds' (user 2026-12-07): the user's four scope choices, the pinned time-scale definition, and the anchor sources found so far"
metadata:
  node_type: memory
  type: project
  originSessionId: 161ee93f-e2d3-4dd3-8d54-1b1564c8de99
  modified: 2026-12-07T10:21:39.427Z
---

**User, 2026-12-07:** "work on 3 - real seconds" (roadmap B2). Scope answers (AskUserQuestion):
- **Turbine: SIZE IT PROPERLY** (new physics — hot-strength blade speed, stage count from loading), not "tied to the compressor".
- **Discs: from blade pull** (material strength + safety-factor knob) — NOT a tuned thickness factor, so the published
  engine stays an independent check ([[instrument-fed-by-what-it-certifies]]).
- **Two shafts: a switch "shaft weights: equal / from the rotor sizes", OFF by default** — no current result moves.
- **Numbering: this is RUNG 112; the turbofan slam moves to 113** — edit roadmap, rung111 spec, memory, and the page's
  "comes with the next rung" refusal (gated in `rust/tests/sandbox_two_slam.rs`).
- Also done: the merged local branch `rung111-fly-two-shafts-wip` was deleted (user's OK).

**Pinned in code (advisor's check):** `dν/ds = P_net/(P_ref·ν)`, no ½; `P_ref` = design COMPRESSOR power at the design
flight, fixed at build (`spool.rs:518`; two shafts `two_spool_transient.rs:1355`, per spool). So `τ = I·ω_d²/P_ref =
Σ m·U²/P_ref` (one number per engine; seconds = τ·s at any flight). Geometric similarity ⇒ `τ ∝ √ṁ`.

**Sources found:** NACA RM E51K21 (Gold & Rosenzweig 1952) p. 9 table — three unnamed turbojets: I (lb-ft-s²), max
rpm, torque; τ = I·ω/Q = 1.49 / 1.43 / 1.48 s (project's τ_spool), measured small-step time constants 1.9 / 1.5 / 1.2 s;
"nearly equal at max speed" despite 7× inertia spread. No airflow/geometry given. NACA Report 1011 and NASA TN D-6610
(J85-13) are scans; no inertia value found in either (pages checked: TN D-6610 pp. 2, 24–25, 54–60).

**2026-12-07, session 2:** O5 DONE (the slam → 113 everywhere; the charts page was untouched — its rung map takes
only each note's summary, so `-- splice` came out byte-equal). **O4 SETTLED (D5), delegated to me:** disc + rim pull at
1.2 × DESIGN speed, minimum yield, SF 1 (14 CFR 33.27(b)(1)); I first picked 1.2 × rung 85's redline, and a side note
the user forwarded showed why that was wrong — the redline is 1.395 × design at the default LP cell (the blade's spare
strength, not an operating limit), a 2.8× disc load vs 1.44×. **Lesson: before tying a new rule to an existing
quantity, read that quantity's VALUE at the default, not only its definition.** O1 still OPEN: Gauntner states no
stress; the Nickel Institute refuses fetches (403); next a NASA rupture table (anchor § 7 lists the NTRS ids).
