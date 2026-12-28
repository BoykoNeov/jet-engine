---
name: rung113-real-seconds
description: "Rung 113 (rotor weights, seconds on the page) DONE 2026-12-28 except O28 (Controls), which waits for the user; lessons of the page slice"
metadata:
  node_type: memory
  type: project
---

Rung 113 DONE 2026-12-28. Record: `docs/rung113-spec.md`; build record: `docs/plans/rung113-anchor-real-seconds.md` §§ 8–13. **Open: O28**, how *Controls* weighs an
engine whose LP turbine has no stage count (proposal: rung 112's rule, one HP stage and `n − 1` LP stages, a knob). **Then rung 114**, the turbofan's slam.

**Lessons:**
- **A new struct field breaks test literals.** `cargo build --tests` stops at the first broken target and a push went out with one test not compiling. Rebuild until it prints `Finished`, then push.
- **A new model knob must reach the page in the same push**, or `sandbox_page`'s every-setting-has-a-knob gate is red on `main`.
- **Run the knob before the page advises it:** "raise the stage loading for longer blade life" was wrong (anchor § 13).
- **A prediction about a coupled shaft needs its power balance, not the picture "it waits for the slower one"** (W4's miss).
- **On Linux the full browser check runs** with three substitutions in a scratch copy of `browser.mjs`: the profile folder, the path separator of `DevToolsActivePort`, `--no-sandbox`; `SANDBOX_CHROME=/opt/pw-browsers/chromium`.
