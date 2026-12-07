---
name: rung111-decisions
description: "User scope decisions 2026-12-03 for rung 111 (turbofan charts + Fly it switch): SPLIT (slam on a turbofan = rung 112, RENUMBERED 113 then 114 on 2026-12-07); bypass-0 turbojet flies TWO shafts on Fly it per rung 110's rule; edge-of-running gives the REAL reason; one chart shape AND stall line per compressor"
metadata:
  node_type: memory
  type: project
  originSessionId: 6ec4edbd-c9ac-4939-a35b-1e5f78126166
  modified: 2026-12-03T13:07:50.827Z
---

User said "what is next" → I listed roadmap options → user picked "1" (finish the turbofan, rung 111), 2026-12-03.
Answers (AskUserQuestion, 2026-12-03):

- **Split:** rung 111 = fan + HP-compressor charts on the flown turbofan, stall margins, steady Fly it switched to
  rung 110's solver, the edge-of-running message. **Rung 112 (now 114, renumbered twice 2026-12-07) = the throttle slam / governor / limiters on a turbofan.**
- **Bypass-0 turbojet on Fly it flies TWO shafts (rung 110's rule)** — NOT my recommendation (I recommended "one
  shaft as today"). Told the cost in the option text: every turbojet number on Fly it moves, experiments guide
  rewritten, the turbojet slam needs the two-shaft version too. Found before asking: the Design view's default carries
  `pi_f` 1.6 at bypass 0 (`Fan::default()`), so the opening turbojet becomes two-shaft.
- **Edge of running → the real reason** (answers the 2026-11-23 open question of rung 110's spec): when the turbofan
  "did not settle", look a little lower and report the physical refusal found there.
- **One chart shape EACH** (fan and HP compressor), each with its own stall line — not my recommendation (shared shape).

- **Slam + afterburner on the bypass-0 two-shaft engine are WIRED IN RUNG 111** (to the existing two-shaft versions
  the Controls view uses), so nothing on Fly it goes dark; rung 114 (was 112, then 113) then only adds the fan to the slam.
- **My call, stated not asked:** the fan pressure ratio knob is shown on the Design view at bypass 0 (today hidden in
  `#fan-box`), since it now decides one shaft (1) or two.

**Why:** the user wants the page to fly the same one-solver engine for every design.
**How to apply:** write the rung-111 anchor (published case + predictions) before any code; the reduce chain is flat
charts ⇒ rung 110 bit for bit, bypass 0 ⇒ rung 39's map matcher. Related: [[rung110-decisions]], [[rung109-decisions]].
