---
name: a11-engine-view-fan-afterburner
description: "Roadmap A11 DONE 2026-12-03 — the Engine view draws the turbofan (computed fan, own shaft, true size) and the lit afterburner; lessons: a rebuilt engine fed the throat, the equilibrium gas clones EMPTY, a side agent's direction claim was half wrong"
metadata:
  type: project
---

Roadmap A11 shipped 2026-12-03 (`docs/plans/a11-cutaway-fan-afterburner-plan.md`). The user's two choices: the fan is
COMPUTED on its own slower shaft (rung 85 sizing on the fan's work + continuity for all the air), and drawn at its TRUE
size over the core (the engine shrinks radially to fit). Fan with afterburner stays the Design run's own refusal.

**Process lessons:**
- **A helper that REBUILDS the engine to read one more number is fed by a different run.** A9's `throat()` rebuilt a
  plain turbojet, guarded only by a `debug_assert` (the gate is `--release`). Lit or with a fan it would have drawn the
  wrong gas's throat, and the browser check (drawing vs reply) agreed with itself. The advisor caught it before code;
  the fix reads the run's own station 9 on the run's own gas, and a test asserts lit ≠ unlit so it cannot pass on the
  old code. Same family as [[instrument-fed-by-what-it-certifies]].
- **`Gas::clone()` on the equilibrium gas is a FRESH gas** (`EquilibriumSection`'s `Clone` drops the frozen mixtures).
  Carrying a run's gas out means MOVING it (`sandbox::run_with_gas`); a clone panicked "not frozen" on 207 designs.
- **A side agent's note had its headline backwards** ("smaller and faster") while its body was right ("wider"); the
  speed half was not even one-signed (−2 % to +20 %). Measure the claim before writing it on the page.
- Screenshots again found what 577 green checks missed: the station names 0/2/13 and 3/19 collided with a fan. With a
  fan, 0, 13, 19 are named BELOW the engine. Same as [[a9-engine-view]] and [[sandbox-slice1]].
- **A second `const th` in `showEngine` (already holding the throat) was a SyntaxError that blanked the WHOLE page**;
  the Rust template test passed (it greps text), only the browser check's first step failed ("state/mode:
  false/null"). Before adding a short name to a long page function, grep the function for it; `new Function(script)`
  in Node finds such a fault in a second.
- The final review caught two page sentences quoting a range measured on ~20 designs as if true of the design on
  screen ("this fan would be 2–8 % narrower", "a slower shaft"); "slower" was false on 215 of 3 040 designs. A page
  sentence about THIS design must read THIS design's numbers.
- **The gate's browser program fails before testing anything if Windows PowerShell inherits pwsh 7's `PSModulePath`**
  ("Get-FileHash is not recognized"). test-all starts it with `Start-Process powershell`; under pwsh (and from Git
  Bash, whose env came from pwsh) the child gets pwsh's module folders. Verified 2026-12-03: pwsh → Start-Process
  powershell = MISSING; `$env:PSModulePath = $null` first, then `cmd … start /belownormal … powershell -NoProfile -File
  rust\test-all.ps1` = found (5.1 rebuilds its own path). Use that route from the PowerShell tool.

Related: [[engine-changes-reach-cutaway]], [[roadmap-and-standing-engine]].
