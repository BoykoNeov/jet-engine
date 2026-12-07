---
name: rung111-fan-charts
description: "Rung 111 (turbofan on charts + Fly it on two shafts) DONE 2026-12-07: process lessons from steps 3-5"
metadata:
  type: project
---

Rung 111 DONE 2026-12-07 (steps 1-5 on `main`; see [[rung111-decisions]] for the user's scope). Rung 114 (the
turbofan's slam; was 112, renumbered twice 2026-12-07) is the open next step of roadmap B1. The merged branch `rung111-fly-two-shafts-wip` was
deleted 2026-12-07 with the user's OK.

**Process lessons:**
- **A spec's "refused in words" is a claim, so give it a gate.** The turbofan-slam refusal ("comes with the next rung")
  was in the spec and the page, but no test drove it. Step 5 added one, with the bypass-0 twin that runs, so the gate
  shows the refusal comes from the bypass air and not from the two shafts. Grep each refusal string for a test.
- **When the DEFAULT engine changes, the guide's numbers are not the only page claims.** The advisor's blind-spot check
  found four singular "the shaft / the compressor" sentences in Fly it's help texts and Try-this entries that no number
  test can see. Read the view's prose against a run of the new default (same lesson as rung 102's re-score).
- **Check a checker's misses against HEAD before blaming your own edit.** `docs/notes/check-numbers.ps1` has 8 misses
  that predate rung 111 (rungs 46-48, 90, 92 notes). Run it on a `git archive HEAD` copy (`-Repo`) to separate them.
- **Speed:** `TwoSpoolCore::fast_joint` is on only in `sandbox_two_shaft::build`; off, the oracle stays bit for bit.
- The CLAUDE.md budget is raised per new rung row ([[claude-md-is-a-reference]], the user's 2026-12-07 ruling).
