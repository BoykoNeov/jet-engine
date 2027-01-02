# Roadmap — where the project stands and what to build next

Written 2026-11-12, after a whole-project review the user asked for ("improve the project — design and
concepts, current and future; fix bugs; write plans for what does not fit one session").

This file is the **entry point for future work**. Part 1 is the review. Part 2 is a list of ready-to-build
tasks, each written so that a session with no memory of this one can pick it up. Part 3 is the larger
directions, which need the user's choice before anyone starts.

Rules that apply to every task here (they are the project's own, from `CLAUDE.md` and
`docs/plans/sandbox-plan.md`):

- Measure before writing a number down. A sentence on the page or in a doc quotes only what a run showed.
- A new effect ships as **knobs with every result shown**, never as a pass/fail verdict.
- Anything that changes `rust/src/` or `docs/sandbox/template.html` needs
  `powershell -File rust\sandbox-wasm\build.ps1`, then the gate `powershell -File rust\test-all.ps1`,
  then a commit that includes the rebuilt page.
- A change must not move any existing number unless the task says so. The gate proves it.
- **A change to the engine's hardware reaches the Engine view (the cutaway).** Any task that adds or changes
  a part of the engine — a fan and bypass duct, an afterburner, a second shaft, a mixed exhaust, a variable
  nozzle, a new stage — is not done until the sandbox's **Engine** view draws it, from the model's numbers,
  with the drawn-not-computed list and the gates of `docs/plans/a9-cutaway-view-plan.md` § 6 extended to the
  new part (user, 2026-11-25). Until then the view must say in words that it cannot draw that engine, never
  draw a wrong one. Plan the cutaway step in the task's own plan, not as an afterthought. (The debt this rule
  found, the fan and the afterburner, was paid by task A11 on 2026-12-03.)
- `CLAUDE.md` is within 20 bytes of its size budget. Do not add to it; a new rung's row is the only
  growth allowed, and that needs the budget raised in the same commit
  (`rust/tests/claude_md_reference.rs`).

---

## Part 1 — The review

### What is strong

- **The model is trustworthy.** 108 rungs, each reducing exactly to the one before, about 2 660 tests,
  results held bit-for-bit to recorded values. A linter pass over the whole crate (2026-11-12) found
  no defect: the two lines it rejects are deliberate and documented (a faithful copy of an old
  self-comparison in `applied_reference.rs`, and a not-a-number test written as `x != x` in
  `stator_transient.rs`).
- **The sandbox page works.** All 473 browser and bridge checks pass, and every view was driven by
  hand-written probes during this review without one uncaught page error.
- **The record is honest.** Misses are written down as misses; eight "this did not work" documents are
  kept beside the successes.

### What is weak

1. **The project was hard to enter.** There was no front page: the repository opened on `CLAUDE.md`,
   an index written for the build assistant. *Fixed this session:* `README.md`.
2. **The sandbox had no starting point.** Six views and about 150 knobs, with nothing saying what to
   try first. *Fixed this session, on paper:* `docs/sandbox/EXPERIMENTS.md` (19 experiments, every
   number read off the page). Moving them *into* the page is task A1. *Held to the model since 2026-11-19:* task A2.
3. **An engine could not be run standing still.** Mach 0 — the test-stand point every real engine is
   rated at — was refused. The cause was not physics: two sanity checks cannot pass at exactly zero
   speed. *Fixed this session for the Design view* (see "What changed" below). *Fly it*, *Controls*
   and the afterburner still refuse it: task A3 (*done the same day*).
4. **The plain-language notes stop at rung 22.** `NOTES.md` is the only place the physics is told in
   everyday words, and it covers a fifth of the model. Rungs 25–108 exist only as formal specs. For a
   project whose stated product is understanding, this is the largest gap: task A4.
5. **The charts page is frozen at rung 29.** `docs/visuals/turbojet-visuals.html` shows a "29-rung
   map" and plots rungs 1–23. Either retire it in favour of the sandbox or bring its map up to date:
   task A5.
6. **The efficiency split misleads with a convergent nozzle.** Switch the Design view to the fixed
   convergent nozzle and "thermal efficiency" reads 15 % and "propulsive" 115 %. The page explains why
   (the split counts jet speed only and misses the pressure push), but a learner should not have to be
   told to distrust two of the six headline numbers: task A6. *Fixed 2026-11-15:* task A6.
7. **Time has no seconds.** Every transient is in units of "the shaft's own response time", because
   the model has no rotor weight. That is honest, but "0.14 τ" means little to a newcomer: task B2, done as rung 113 (*Controls* excepted).
8. **Rungs 64–84 drifted away from engines.** They are a careful study of how control loops combine,
   and of the project's own solver, and they are correct — but they read as control theory, and none
   of them can be seen on the page. Nothing needs undoing. The lesson for future rungs: prefer effects
   a user can see by moving a knob (as rungs 85–108 do).
9. **Small page roughness** (none of it wrong, all of it cheap): the six view buttons wrap into three
   lines each on a normal-width window; the long "What is computed" text shows every view's paragraph
   at once, whichever view is open; a setup cannot be saved or shared. Task A7.

### What changed this session (2026-11-12)

- `README.md` — the front page.
- `docs/sandbox/EXPERIMENTS.md` — 19 experiments with measured numbers.
- **The standing engine on the Design view.** `rust/src/engine.rs` gained `freestream_or_static` and
  `score_or_static`. At Mach 0 the air's total state is its static state (no ram), and propulsive and
  overall efficiency are exactly 0. The two existing functions (`try_freestream`, `try_score`) are
  untouched **on purpose**: rung 41's schedule methods rely on them refusing Mach 0 to skip that
  column of their grid, so changing them would move recorded results. Only the design run
  (`Engine::run`) and the sandbox's design pre-check call the new ones, and both failed at Mach 0
  before, so no earlier number can move. Test:
  `rust/tests/sandbox.rs::a_standing_engine_runs_and_is_the_limit_of_slow_flight` — every gas model
  and nozzle; the standing engine agrees with flight at Mach 0.000001 (scored by the old, checked
  path). The page's Mach slider now reaches 0. Sea-level static at the opening design: 18.86 kN.
- This file.

---

## Part 2 — Ready-to-build tasks

Ordered by value for effort. Each is independent unless it says otherwise.

### A1. Put the experiments into the page ("Try this") — DONE 2026-11-12

Shipped as written, with one shared menu under the view buttons (refilled per view) instead of one `<select>` per
view; 29 entries over five views, none on Size the blades (the guide measured none there). How it works and what
holds it: `docs/sandbox/README.md`, section "Try this". It also fixed the `window.sandbox.fly` timing gap that A2
names (`settled()` in the template).

**Why.** `docs/sandbox/EXPERIMENTS.md` is a document beside the page; most users will never open it.

**What to build.** On each view, a small **Try this** menu. Choosing an entry sets that view's knobs
and shows two or three sentences under the menu: what was set, what to look at, why it happens. A
**Back to the opening settings** entry undoes it.

**How.**
- All in `docs/sandbox/template.html`. The page already has one function per view that takes a partial
  set of knobs and runs it — see `window.sandbox = { set, fly, slam, controls, cooling, burner, blades }`
  near the end of the script. An experiment is therefore data: `{ view, title, patch, text }`.
- Add one `const EXPERIMENTS = [...]` table and one `<select>` per view, filled from it. On choose:
  call the view's function with the patch, write `text` into a `<p class="note">` below.
- Take the experiments, their knob values and their words from `docs/sandbox/EXPERIMENTS.md`. The
  knob names inside a patch are the keys of the page's settings objects (`S` design, `F` fly, `SL`
  slam, `C` controls, `BK` burner, `CL` cooling); print them with `JSON.stringify(S)` etc. in the
  browser console.
- Do not put numbers that can go stale into the page text. Say "thrust falls", not "to 14.91 kN" —
  the page shows the number itself. Use **pin & compare** (each view has a pin function) so the page
  shows the change: pin the opening result, then apply the patch.

**Tests (all required).**
- `rust/tests/sandbox_page.rs`: every experiment's `view` is a real view and every key in its `patch`
  is a real setting of that view (the file already checks knob names this way — follow it).
- `rust/sandbox-wasm/browser.mjs`: for each view, choose one experiment through the menu, wait for the
  run, and check the *direction* the text promises (for example, experiment 10: the fuel-metered peak
  is above the commanded 1500 K). Then choose "Back to the opening settings" and check the opening
  result returns.

**Done when** the gate passes and each view's menu works on a phone-width window (the browser check
can save screenshots: set the environment variable `SANDBOX_SHOTS` to a folder under `W:\temp\claude`
and look at them).

### A2. Hold the experiments guide to the page — DONE 2026-11-19

*Done:* `rust/tests/sandbox_experiments.rs`, native, through `sandbox::call` (the browser's numbers differ from
native by ~1e-10, far under the guide's last digit). It reads the guide's tables and quoted sentences, so the
guide stays the only place the numbers are written; the bar is one unit in the last digit shown (half a unit was
measured brittle: 31 numbers used over 80 % of it, one all of it); a census fails
on any number in the guide neither checked nor exempt with a reason. Red-checked: a moved table cell, a moved prose
number, an added number and a dropped reader each fail. *What it found:* every Design, Fly it, burner and cooling
number held. Controls did not: the guide quoted "time to 90 % of the thrust change" (the page shows 95 %) and the
final steady thrust (the page's "thrust at the end" is the run's last point, still short of it), and one peak was
mis-rounded (1618 for 1617.46). The guide now quotes the page's own rows; every lesson reads the same. And
experiment 3's "under-counts the fuel by 11 %" is the fuel *per thrust* (the fuel itself is 18 % short); reworded.

**Why.** `EXPERIMENTS.md` quotes about 120 numbers read by hand on 2026-11-12. Nothing fails when the
model moves them.

**What to build.** A check in `rust/sandbox-wasm/browser.mjs` (or a Rust test calling
`turbojet::sandbox::call` with the same requests) that re-reads each table of `EXPERIMENTS.md` and
fails if a number differs from the page's by more than the rounding shown. Simplest form: keep the
experiments' inputs and expected outputs in one small data file both the document and the check read;
if that is too much, parse the Markdown tables directly.

**Careful.** After `window.sandbox.fly(...)` resolves, the result may not have landed yet: entering
the view queues a second run that supersedes the first (see `enterFly` → `change()` and the
`if (my !== gen) return` line in `runNow`). Wait until `window.sandbox.last.fly` matches the knobs you
set. This is a small flaw in the page's test interface, not in what a user sees. *Fixed 2026-11-12 with A1:*
`fly` and `design` now wait out the queued run (`settled()`) before their own, so they resolve on their result.

### A3. The standing engine on *Fly it*, *Controls* and with the afterburner — DONE 2026-11-12

Shipped as a `standing` switch on each solver, off by default, so rung 41's path is unchanged; the page's solvers turn
it on. It covers Fly it (dry and lit), the throttle slam, Controls with every lever and load, and the Design view's
lit afterburner. The census and the speed tables' readings at rest are in `docs/plans/sandbox-plan.md` § 49.

**Why.** Sea-level static is where engines are rated and where every flight starts. The Design view
now runs it; the other views say "not supported yet".

**What blocks it** (measured this session):
- `Engine::try_freestream` (`rust/src/engine.rs`) refuses Mach 0 on the two table-based gases: turning
  the air's enthalpy into a temperature and back lands a hair low, and the "stopping the flow must not
  cool it" check fails. On the perfect gas it passes.
- `engine::try_score` and its copy `afterburner::try_score_total` compare two efficiencies with a
  relative tolerance, which cannot pass when both are exactly zero.
- **Neither may simply be fixed in place**: rung 41 uses both refusals to skip the Mach 0 column of its
  grid, and its recorded results would move.

**How.** Follow this session's pattern: a twin that handles exactly-zero speed and otherwise calls the
original. `Engine::freestream_or_static` and `engine::score_or_static` exist. Needed next:
1. A `try_score_total` twin in `rust/src/afterburner.rs` for the lit afterburner at rest; then drop
   the "standing engine with the afterburner" refusal in `sandbox::precheck`.
2. *Fly it*: `rust/src/sandbox.rs` (`fly` and what it calls) reaches the freestream through the
   matchers (`rust/src/matcher.rs` lines near `fs_engine.freestream`). Give the matcher's freestream
   helper an `_or_static` route used **only** when the sandbox asks (a flag on the sandbox's call, or a
   sandbox-side wrapper), so rung 31–41 callers keep today's behaviour. Then replace the `score(...)`
   call near the end of `sandbox::fly` with `score_or_static(...)` and relax its `m0 <= 0` pre-check.
3. *Controls*: the same for the two-shaft engine (`rust/src/two_spool.rs`, the `try_freestream` calls)
   and `sandbox_controls.rs`'s `m0 <= 0` check. The thrust tables of rungs 96–101 are built over
   flight speed; check each reads sensibly at 0 before allowing it, and refuse in words where one
   does not.

**Tests.** For each view, the pattern of `a_standing_engine_runs_and_is_the_limit_of_slow_flight`
(`rust/tests/sandbox.rs`): the standing result agrees with Mach 0.000001 through the unchanged path.
Plus the gate, which proves rung 41 did not move.

**Stop and ask the user if** making *Fly it* work needs any change to a function rung 41 calls.

### A4. Plain-language notes for rungs 25–108 — DONE 2026-11-14

Every family is in `docs/notes/` (index: `docs/notes/README.md`), each held by `docs/notes/check-numbers.ps1`
(misses: 0). Left outside this task's scope and recorded in that index: `NOTES.md` has no section of its own for
rungs 17, 20, 21, 23 and 24.

**Why.** See weakness 4. This is writing, not code, and it is the project's stated product.

**What to build.** New files `docs/notes/` — one per family of rungs, using the families listed at the
top of `CLAUDE.md`'s rung section (25–30 nozzle and turbine marches; 31–33 off-design; 34–37 one-shaft
transient; 38–45 two shafts; 46–52 fuel limiters; 53–56 and 61 airflow levers; 57–63 schedules; 64–68
valve and cascades; 69–84 control-loop structure; 85 blade speeds; 86–89 levers together; 90–94 loads;
95–101 governors and inferred thrust; 102 afterburner; 103–105 below choke; 106–108 governor beside
limiters). `NOTES.md` stays as it is and gains one line pointing at the folder.

**For each rung**, in the voice of `NOTES.md` (read its rung 10–13 sections first as the model):
the headline in one sentence a pilot or a student could repeat; the mechanism in a short paragraph
with no symbols that are not explained; one number from the rung's own spec that makes it concrete;
and, where the sandbox shows it, which knob to move (link the experiment in `EXPERIMENTS.md` if one
exists).

**Source of truth.** Each rung's `docs/rungN-spec.md`. Copy numbers from the spec exactly; never
compute or estimate a new one. If a spec's headline was later corrected by another rung (the rung
table in `CLAUDE.md` says "CORRECTS n"), tell the corrected story and say that it was corrected.

**Order.** Start with the families a sandbox user meets: 31–37, 46–52, 90–108. Leave 69–84 for last
and keep it short — one page for the whole family is enough.

**Done when** each family file exists, a reader who has not seen the code can follow it, and no
sentence uses a name from the code as if it were a word.

**Progress.** Started 2026-11-12: `docs/notes/README.md` is the index (which families are written).
Written: 31–33, 34–37, 46–52, 90–94, 95–101, 102, 103–105, 106–108 (every family a sandbox user meets), 38–45,
25–30, 53–68, 85–89, 69–84 (2026-11-14). Practice that worked:
- Before writing a family, read the WHOLE rung table in `CLAUDE.md` for every row that CORRECTS, REFUTES, BOUNDS,
  INVERTS, EXTENDS, EXPLAINS or DISCHARGES a rung in it, and check each in the later spec's "What it does to its
  neighbours" section. (The first pass grepped only the rungs it expected and missed eleven links.) The families
  still to write (53–68 especially) are where most of the bounds on the written ones come from: when writing them,
  check the written notes already point forward to them.
- Grep `docs/sandbox/template.html` for where the page shows each rung, and quote its knob and menu names exactly.
- Label every spec number with the case it belongs to (a spec's case is rarely the page's).
- Before committing, scan for Greek letters and code-style names, and run `docs/notes/check-numbers.ps1`
  (expect "misses: 0"). It checks each rung section against its own spec as WHOLE numbers; a first version that
  searched every spec for any substring could not fail.

### A5. Decide the fate of the charts page — DONE 2026-11-15 (the larger option)

The user chose the larger option. The rung map is generated at splice time from `CLAUDE.md`'s rung table, its
families and read-only lines, and the plain-language notes' `In one sentence` lines (`rust/src/rung_map.rs`), and
shows all 108 rungs (109 rows with 2b) in foldable families. How it works: `docs/visuals/README.md`, "The rung map is
generated". Held by `rust/tests/rung_map.rs` and the splice gate in `rust/tests/visuals.rs`, which now fails on every
new rung until the page is re-spliced. Left open: rungs 1–24 show `CLAUDE.md`'s terse hooks, because no note has a
one-sentence line for them; writing those sentences would upgrade those rows with no code change.

**Why.** Weakness 5. `docs/visuals/turbojet-visuals.html` calls itself a map of 29 rungs.

**Two options — ask the user which:**
- *Small:* keep the page as "the first 29 rungs, in pictures", say so in its heading and in
  `docs/visuals/README.md`, and link it from the sandbox page's footer.
- *Larger:* replace its hand-kept rung map with one generated from `CLAUDE.md`'s rung table (the Rust
  command `cargo run --release -- visuals` already builds the page from data; add the table as data),
  so it can never fall behind again.

The cutaway (`turbojet-cutaway.html`) is fine as it is.

### A6. An efficiency split that survives a convergent nozzle — DONE 2026-11-15

Shipped as written, with three corrections to the plan below. (1) "Between 0 and 100 %" holds only where
`(1+f)·(V_eq − V0)² ≥ f·V0²`: the new split removes the pressure push's excess, not the fuel-mass one near zero thrust
(3 of 507 grid cases). (2) Propulsive is computed on its own, not as overall ÷ thermal, so the product test can fail.
(3) `f` is the jet's (all the fuel, with an afterburner). The new values go out as null, never as a refusal, where not
finite. Derivation: `docs/sandbox/README.md`, slice 1; tests `rust/tests/sandbox.rs` (`the_equivalent_jet_split_*`,
`fly_it_carries_the_equivalent_jet_split`). The opening design with the convergent nozzle: thermal 40.02 %, propulsive
43.21 % (speed only: 15.07 % and 114.73 %).

**Why.** Weakness 6.

**What to build.** On the page only — the engine's own scoring stays as it is (it is recorded bit for
bit). Add two rows to the performance table: thermal and propulsive efficiency computed from the
**equivalent jet speed** — the speed a fully expanded jet would need to give the same thrust:
`V_eq = (specific thrust + flight speed) / (1 + fuel-air ratio)`. Then
`thermal = ((1+f)·V_eq² − V0²) / (2·f·heating value)` and `propulsive = overall / thermal`. With a
fully expanded nozzle these equal the existing rows to rounding (check that in a test); with a convergent
nozzle they stay between 0 and 100 %.

**Derive before coding** (the project's first rule): write the three lines above with their reasons
into `docs/sandbox/README.md` first. Compute the rows in `rust/src/sandbox.rs` (`outcome_json`), not
in the page script, so the native tests can hold them. Tests in `rust/tests/sandbox.rs`: equal to the
existing split when fully expanded, on every gas; between 0 and 1 for the convergent nozzle over a
grid of pressure ratios and Mach numbers; their product equals the overall efficiency.

### A7. Page polish — DONE 2026-11-19

*Done, one commit each for 1 and 2, one for 3 + 4:* (1) the view buttons are a 3 x 2 grid with one-line labels
(Design, Fly it, Blades, Controls, Burner, Cooling; full names as tooltips); (2) "What is computed" shows the open
view's paragraphs, the rest under "More"; (3) the address carries the setup (`docs/sandbox/README.md`, "Save and
share a setup") with **Copy link** and a select-to-copy fallback, browser-checked round trip bit for bit; (4) an
emptied box shows the value in use on leaving it, no run, browser-checked. Item 4 found a real bug beside it: the HP
vane's reaction box sent an emptied entry as a reaction of 0 (`+""`); it now takes only a number. Screenshots light,
dark, phone after each.

Each is a small change to `docs/sandbox/template.html`; do them one commit at a time and look at
screenshots (`SANDBOX_SHOTS`) in light, dark and phone width after each.

1. **View buttons.** Six buttons in a row wrap to three lines each. Use shorter labels ("Design",
   "Fly", "Blades", "Controls", "Burner", "Cooling") or let the row wrap to two rows of three.
2. **Explanations per view.** The "What is computed" block shows every view's paragraph. Show the open
   view's paragraph first and fold the rest behind a "more" control. `rust/tests/sandbox_page.rs`
   checks element ids exist — keep the ids.
3. **Save and share a setup.** Put the open view and its changed knobs into the address after `#`
   (only the knobs that differ from the defaults, as JSON), read it back on load, and add a **Copy
   link** button. It must work from a double-clicked file. Browser test: set three knobs, copy the
   address, reload with it, check the same result appears.
4. **An emptied number box stays empty** after the cursor leaves it, while the model keeps the old
   value. On `blur`, write the setting's current value back into the box.

### A8. Tidy the two lines the linter rejects — DONE 2026-11-19

*Done:* both lines as described; `cargo clippy --release` (library and program) now stops nowhere. The full gate proves nothing moved.

`cargo clippy` stops on two deliberate lines. Replace `cell.s_eng != cell.s_eng` in
`rust/src/stator_transient.rs` with `cell.s_eng.is_nan()` (the same test, said plainly), and mark the
kept self-comparison in `rust/src/applied_reference.rs` with `#[allow(clippy::eq_op)]` and its existing
comment. Nothing may move; the gate proves it. The other 131 warnings are style and may be left.

### A9. Bind the cutaway to the model — DONE 2026-11-25

*Done:* the user chose the live sandbox view (2026-11-24). The sandbox's **Engine** view draws the cutaway of the
Design engine from the model (`rust/src/sandbox_cutaway.rs`; plan and what is computed vs drawn:
`docs/plans/a9-cutaway-view-plan.md`). Permanent by three gates: `tests/sandbox_cutaway.rs` (every number is the
model's own call), `tests/sandbox_page.rs` (no old drawn constant in the script; the "Drawn, not computed" list
complete), `browser.mjs` § 17f (what the drawing USED equals the reply on three designs that move every number).
The stand-alone cutaway page and its gates are deleted; the charts page's own engine animation (a drawn 2450 K
flame) went too, at the user's choice, for a pointer to the Engine view. The old cutaway link was republished as
a pointer page (user's choice, 2026-11-25). The record below is as written before the work.


**The user's words (2026-11-20):** "for future session (with priority) make stronger connections between
the computation and the what the cutaway shows and make that connection permanent". Ask the user first
whether this goes before or after finishing rung 110 (paused, uncommitted on `main`).

**Where it stands (read from `docs/visuals/cutaway-template.html`, 2026-11-20).** The cutaway
(`docs/visuals/turbojet-cutaway.html`, published at https://claude.ai/artifact/KbCcwpVMiJWJm1sN7kYdZm) draws
ONE run of the model, the default design point, with an ideal/real toggle. Its numbers are written into the
page at splice time (`rust/src/visuals.rs` → `data.json` → `/*__DATA__*/`) and `rust/tests/visuals.rs`
holds them to the model.
- *The model's:* the six station readouts (Tt, pt, f), the performance table, the T–s diagram, the
  exhaust velocity and exit Mach, the flight and design condition. Parcel colour is anchored to the
  station temperatures.
- *Drawn, not computed:* all geometry and proportions; the 8 compressor and 2 turbine stages; the shaft
  speed; the parcel speeds inside the engine (`speedAt`: fixed 150 / 60 / 95 / 260 px/s between the
  model's V0 and V9); the primary-zone flame (`T_PRIMARY = 2150` K, a constant); the jet-pipe-to-throat
  temperature (`Tt5 * 0.87`, a made-up factor); every colour between stations (interpolated).
- *Not connected at all:* the sandbox. Change a knob there and the cutaway does not change.
- *Stale text on the page:* its footer and comments still name the deleted Python
  (`docs/visuals/extract_data.py`, `tests/test_visuals_data.py`, `main.py`); the source is now
  `rust/src/visuals.rs` (`cargo run --release -- visuals`). Fix in this task.

**What "stronger" can mean — model pieces that already exist** (verify each before relying on it):
the zoned burner (rungs 8–10) computes a primary-zone temperature to replace the 2150 K constant;
rung 85 sizes blades, stage counts and shaft speed; the off-design matchers (31+) and the throttle slam
(34+) give a running engine whose cutaway could move; the sandbox already runs the model live in the
browser, so the cutaway could become a sandbox view driven by the user's own design.

**What "permanent" must mean:** every number the cutaway shows is either read from a model run or
labelled as drawn on the page, and a gate fails when a drawn constant creeps back in or a computed one
stops matching the model (extend `rust/tests/visuals.rs`, or the sandbox's browser check if it becomes a
view).

**Open choice for the user** (ask, with the cost of each): keep a separate page and swap its drawn
constants for computed ones; or rebuild the cutaway as a live sandbox view that follows the knobs (the
stronger connection, more work, and the published cutaway link would then point at an old page).

### A10. Keep the folder path out of the sandbox page — DONE 2026-11-24

**What it took (2026-11-24):** remapping the path (`--remap-path-prefix`) cleaned the 42 strings but the page
still differed from a second folder in ~49 000 bytes of CODE: cargo hashes a path dependency that lies OUTSIDE
the build's workspace by its absolute folder, and that hash moves the code layout (shown on two throwaway
crates: inside the workspace the hash was folder-free, outside it was not). The fix made `rust/sandbox-wasm` a
member (not a default one) of a workspace rooted at `rust/Cargo.toml`; no remap is needed — the names come out
relative (`src\nox.rs`). Proof: the wasm and the page built in a fresh worktree are byte-identical to the
repo's. `build.ps1` builds into `rust\target\`; `check.ps1` now builds THROUGH `build.ps1`;
`tests/sandbox_page.rs::the_embedded_build_names_no_absolute_folder` fails on a drive-letter path in the
committed page (red-checked: 42 hits before). The old `rust\sandbox-wasm\target\` is dead build output.

The original note:

The compiled model inside `docs/sandbox/turbojet-sandbox.html` carries the absolute folder it was built in
(`W:\Claude_projects\jet engine…`, 42 times — Rust's panic-location strings). So a moved or re-cloned
repo fails `check.ps1`'s `the_committed_page_is_current` with no change at all, and a page built in a
worktree cannot be committed. Fix: build the wasm with the path remapped (e.g. `--remap-path-prefix`
for the repo root, set in BOTH `rust/sandbox-wasm/build.ps1` and `check.ps1`, or in a
`rust/sandbox-wasm/.cargo/config.toml` both pick up), rebuild and commit the page, and add a check that
the blob contains no drive-letter path. Do it when `rust/src/` is clean and the gate is green (not while
rung 110's wip sits on `main`), since the rebuilt page bakes in whatever `src/` holds.

### A11. Draw the turbofan and the afterburner on the Engine view — DONE 2026-12-03

**Done** (`docs/plans/a11-cutaway-fan-afterburner-plan.md`). The fan is computed as the compressor is (rung 85 on its
own work, continuity at its face for all the air): its stages, its size over the core's (the engine is drawn at that
proportion) and its speed — a second shaft, usually slower (the user's choice). The bypass share, stations 13 and 19, the fan
jet and its sonic throat are the model's. Lit, the burning zone ends at the model's `Tt7` and the nozzle throat opens
by `√(A8 lit / A8 dry)`. A silent fault found on the way: the nozzle throat was computed on a REBUILT plain turbojet,
so lit or with a fan it would have drawn the wrong gas's throat while every check passed (the drawing and the reply
agreed with each other); it is now the run's own station 9 on the run's own gas, and a native test asserts it differs.


The rule at the top of this file (user, 2026-11-25): engine modifications must reach the cutaway. Two already
shipped without it. The Engine view (`rust/src/sandbox_cutaway.rs`, `docs/sandbox/template.html`) draws a plain
turbojet and refuses, in words, a design with a fan (rung 109's bypass ratio > 0) or a lit afterburner (rung 102,
Part A) — `docs/plans/a9-cutaway-view-plan.md` § 2's "out of scope". The task: draw both from the Design run's own
reply — the fan, the bypass duct and its own nozzle with the bypass stream's station readouts; the afterburner's
flame holders, its burning zone at the model's exit temperature and the larger nozzle — and add each new drawn item
to the "Drawn, not computed" list. Gates as A9's § 6: the native test (every new number is the model's own call),
the template check, and the browser check on designs that move every new number (fan on/off, afterburner lit/unlit).
Then remove the two refusals and their browser checks' "refused" cases. When rung 111 puts Fly it on the turbofan,
the Engine view still draws the design point (as today) unless the user asks otherwise.

---

## Part 3 — Larger directions (the user chooses)

Each of these is a new family of rungs or a new view. None should start without the user picking it
and without the project's usual first step: an anchor document with a published case to check against
and predictions written before the code. Any of them that changes the engine's hardware also carries the
Engine view step (the rule at the top of this file).

### B1. A turbofan

The most natural next engine. Experiment 2 in the guide ends on it: a hot, fast jet wastes energy, so
move more air more slowly. What it adds: a fan, a bypass duct and a second nozzle; two new design
knobs (bypass ratio, fan pressure ratio). The two-shaft machinery (rungs 38–45) already carries a
low-pressure compressor on its own shaft; a fan is that compressor with most of its air going around
the core.

- *Smallest useful step:* the design point only, separate exhausts, on the Design view. Published
  check cases exist in the same textbooks the turbojet was anchored to (Mattingly, *Elements of
  Propulsion*, the turbofan chapters).
- *What a user would see:* fuel per thrust falling as bypass ratio rises, and the best fan pressure
  ratio moving with it.
- *Then:* flying it off design, and the fan's own stall line.
- **Status: the smallest step is DONE — rung 109, 2026-11-19** (`docs/rung109-spec.md`; the Design view's *Fan
  (turbofan)* box). **Flown off design: DONE — rung 110, 2026-11-24** (`docs/rung110-spec.md`; the textbook method,
  no maps, on the two-shaft engine — model and a CLI panel, no page change). **On charts, on the page: DONE — rung 111,
  2026-12-07** (`docs/rung111-spec.md`; the fan and HP-compressor charts with a stall line each, *Fly it* switched to
  this engine for every design (two shafts at bypass 0, with the slam and the afterburner), the edge of running named).
  **The throttle slam: DONE — rung 114, 2026-12-29** (`docs/rung114-spec.md`; cooled or not, the fan weighed, on *Fly it*).
  **The mixed exhaust, and with it an afterburning turbofan: DONE at the design point — rung 115, 2026-12-29** (`docs/rung115-spec.md`; cooled or
  not, on *Design* and *Engine*). **The mixed engine flown: DONE — rung 116, 2026-12-30** (`docs/rung116-spec.md`; cooled or not, dry or lit, on *Fly it*). **And slammed: DONE — rung 117, 2026-12-30** (`docs/rung117-spec.md`; cooled or not). B1 is complete. The fan is on the Engine view (task A11, done 2026-12-03); each
  later step draws its own change there too.

### B2. Real seconds

Give the shafts a weight. Rung 85 already sizes the blades (radii, speeds, stage counts); from those,
estimate each rotor's inertia (discs and blades as simple rings of the chosen material), and show a
second time axis in seconds beside τ. It ships as knobs: material density is already there; add a
"disc thickness" factor. Published spool-up times for small turbojets give the check (a few seconds
from idle to full thrust).

- **Status: DONE — rung 113, 2026-12-28 (`docs/rung113-spec.md`): the rotors' weights in the model, seconds on *Fly it*'s slam, the rotors on
  *Engine*, the shaft-weights switch. O28 SETTLED 2026-12-29: *Controls* has a turbine-stages knob, seconds and the switch too.
  (Anchor 2026-12-07; the turbine's sizing rule changed, D47/D48; split by the user's D19 from rung 112, the turbine
  cooling air charged on every page view, which is DONE since 2026-12-28: `docs/rung112-spec.md`)** — anchor
  `docs/plans/rung113-anchor-real-seconds.md`. The user's
  scope REPLACES the sketch above: the turbine is sized for the first time (hot-strength wall, stage count from
  loading); discs are sized from the pull of their blades (material strength + a safety factor), NOT a tuned
  thickness factor; a two-shaft switch "shaft weights: equal / from the rotor sizes", off by default. The turbofan
  slam moved to rung 113, then (D19) to rung 114.

### B3. Starting and stopping

The model lives between idle and full power. Below idle — the starter motor, light-off, the windmilling
engine in flight, relight at altitude — is where much of real engine design effort goes, and the
project's solvers already stop there in words ("below idle"). This needs compressor behaviour at very
low speed, which the invented maps do not have; so it depends on B4.

### B4. A measured compressor map

The oldest open item: every stall margin on the page rests on an invented map and a stall line the
user types in. NASA published complete measured maps for research compressors (for example the Stage
35 and Stage 37 reports, and the Energy Efficient Engine compressor reports); digitise one as a plain
table file, read it through the existing map interface (`rust/src/map.rs`), and offer it as a fourth
"map shape" on *Fly it*. The stall margin then stops being "trend only". Honest limit to state: one
compressor's map, scaled to this engine's size.

- **Status: ANCHORED 2027-01-02 as rung 118** (`docs/plans/rung118-anchor-measured-charts.md`): a NASA two-stage fan for the fan's
  chart (tabulated) and the front three stages of NASA's compressor 74A for the HP chart (digitised), data in `rust/data/`, ten
  predictions frozen. **The chart alone is BUILT** (`rust/src/measured_chart.rs`, its gates green; the anchor's § 5.1).
  ***Fly it* steady is BUILT** on both, every two-shaft engine, T1 to T8 scored (§ 5.2).
  **The throttle slam is BUILT** too (`rust/src/chart_forward.rs`), T9 and T10 held (§ 5.3): a fast slam from part throttle stalls the
  high-pressure compressor. The page does not offer the charts yet: that is next, then the close-out.

### B5. A mission

Join the pieces: take-off (needs A3), climb, cruise, descent, flown by *Fly it*'s engine with a simple
aircraft (weight, drag). Readout: fuel burned and range. It makes "fuel per thrust" mean something —
and shows why the design that wins on a test stand is not the one that wins on a route.

### Standing items carried from `CLAUDE.md` ("Still OPEN")

They remain open and are unchanged by this review: a real spatial mixing model for the burner; a
pocket that freezes at the burner exit; detailed prompt-NO chemistry; fuel control on the reacting gas;
the two internal clocks of rung 37 on two shafts; feeding a chemically shifting gas back into the main
cycle. All are deep, none is visible to a sandbox user, and B1–B5 are better uses of the next sessions.

### A recommendation

A1 and A4 first: they turn work that already exists into something a person can learn from, at no
risk to the model. Then A3 and B1. B1 is the single change that would most widen what the project
teaches.
