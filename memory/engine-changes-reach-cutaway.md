---
name: engine-changes-reach-cutaway
description: "User 2026-11-25: every engine hardware modification (turbofan, afterburner, …) must also be drawn on the sandbox's Engine view (the cutaway); the fan + afterburner debt was paid by A11 on 2026-12-03"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 26aa515e-951b-4a9e-a403-e6c090ec8628
  modified: 2026-11-25T09:49:44.642Z
---

Any change that adds or changes a part of the engine (fan/bypass, afterburner, second shaft, mixed exhaust,
variable nozzle, new stage …) is not done until the sandbox **Engine** view draws it from the model's numbers,
with A9's drawn-not-computed list and gates extended. Until then the view refuses that engine in words, never draws a
wrong one.

**Why:** the user's 2026-11-25 instruction; A9 had left a turbofan and a lit afterburner "out of scope", which the
user treats as debt, not a boundary.

**How to apply:** put a cutaway step in every hardware rung's own plan from the start. The rule lives at the top
of `docs/plans/roadmap.md`; the debt it found (fan + afterburner) was paid by task A11, 2026-12-03
([[a11-engine-view-fan-afterburner]]). Related: [[a9-engine-view]],
[[roadmap-and-standing-engine]].
