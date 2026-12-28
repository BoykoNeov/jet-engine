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

**2026-12-07, session 3:** the user CONFIRMED D5 (1.2 × design speed). O1–O3 sourced first-hand (anchor § 7): blade
rupture = Larson–Miller on RAW rows of cast B-1900 (TP-1781 p. 30) checked by cast IN-100 (TN D-6015 p. 14), the two
within 8 %; ψ_max = 2 and the 60° stator angle (SP-290 Vol. 1 pp. 74–78); Rotor 37 blade shape (TP 1659 p. 22);
Zweifel 0.9 (SP-290 Vol. 2). **The advisor caught a mis-posed design rule of my own:** on a fixed shaft speed the
blade root stress is `ρω²A/2π`, radius-free, so "blade strength sets the radius" (D1's wording) could not work.
**User decisions:** D6 stage count a knob (default 1), smallest turbine meeting loading + 10 000 h life, life a
reading; D7 CHARGE the cooling air (over my "cap, don't charge"; a side note flagged that I had chosen the temperature
rule silently). O7 open: rung 93's cooled design is perfect-gas only, and what D7 moves must be stated first.
**Lesson: when a source's limit is expressed through a formula already in the plan, re-derive which variables the
formula leaves free before calling it a "wall" — and surface any rule I invent to close a gap, don't bury it.**

**2026-12-07, session 4:** O3's turbine `t/c` SOURCED — NASA CR-165608 (E3 HP turbine, cooled, 54 blades), read off
the PAGE IMAGES (its OCR text is garbage): `t/c` 0.36/0.22/0.11, area factor 0.61/0.50/0.60, metal share ~½ (hollow).
O7 written up as six choices with recommendations; ASKED the user — wait for the answer. **Lesson (a side note + the
advisor):** a stress check `force/area` cannot see a metal share that is uniform along the span — it cancels; say what
a check is blind to before quoting its match.
**User answers (same session):** D8 charge shows in THE PAGE'S CYCLE TOO (over my "sizing only"); D9 EXTEND rung 91's
mixers to the real gases (over my "perfect gas"); D10 vane AND blade held; D11 hollow-when-cooled. O8 opened: which
results (CLI golden, oracles, panels, page) move under D8, stated before code.

**2026-12-07, session 5:** O8 written up (anchor § 7) — the advisor's frame: decide WHERE the charge enters before
listing what moves. Facts: no cooling code outside the two-shaft perfect-gas engine; at the Design view's `Tt3` 589 K
the vane needs air from `Tt4` ≈ 997 K, the blade ≈ 1111 K — nearly every page run is over. **User answers:** D12 a
page-only entry point (CLI/oracles/charts untouched; "maybe the main run afterwards"); D13 EVERY over-limit view (over
my "one-shaft only" — fan, afterburner, two-shaft flown too); D14 switch ON by default; D15 shares RE-SET at every
point, slam instants included (over my "frozen at design"). O9 opened: the rigs, the Burner nozzle reading, the
real-gas blend, staging/numbering (cooling in five engines before the seconds), D15's per-instant cost.
**Lesson: when a scope answer is wider than recommended, list what it now reaches (rigs? side readings? numbering?)
and ask, rather than reading the widest or narrowest meaning into it.**
**Same session, O9 answered:** D16 the rig views (*Controls*, *Size the blades*) charge too (over my "leave them");
D17 the Burner view's nozzle reading uses the cooled engine; D18 RE-EQUILIBRATE at each mixer on the equilibrium gas
(over my "frozen blend"); **D19 SPLIT: rung 112 = cooling charged on every over-limit view, rung 113 = real seconds,
the turbofan slam → rung 114.** O10 open: the renumbering edits (roadmap, rung111 spec, page refusal + its gate,
splitting the anchor into a 112 cooling anchor and a 113 seconds anchor).
**Same session, the anchor SPLIT (O10 part done):** `docs/plans/rung112-anchor-cooling-charged.md` (cooling: D7–D19,
O7–O11, predictions NOT yet written) and `docs/plans/rung113-anchor-real-seconds.md` (git mv of the old file: D1–D7,
D11, O1–O6). Numbers kept so old commits still point right. O11 OPEN (a forwarded side note): D15's re-set shares
hold the metal exactly at its limit, so the page can never show a turbine overheating — asked the user: keep, frozen,
or both on a switch. Still to do in O10: the turbofan slam 113 → 114 (roadmap, rung111 spec, page refusal + gate).
**O11 answered:** D20 BOTH on a switch — "cooling air: re-set at every point / fixed at design", re-set the default; fixed-at-design shows overheating as a reading. Next: O10's 113 → 114 renumbering, then rung 112's predictions.
**Session 6 (2026-12-07): O10 DONE** — the turbofan slam is rung 114 everywhere (roadmap, rung111 spec + anchor note +
plain note, sandbox README/template/page, the refusal and its gate, memory); page rebuilt, republished 2026-12-07 (version 1796674831-48c2). The gate now
also checks the refusal NAMES rung 114 (the words-only check had let the stale number stand). Next: rung 112's
predictions (anchor § 4) and § 3's derivations. Gate note: browser.mjs check 16 (a knob move stops a slow sweep) lost a race once under the
8-at-once load (sweep finished first, kills unchanged) and passed alone — rerun it alone before calling a break.
**Session 6 cont. (2026-12-07): D21, D22.** One-shaft blade air: the user asked for "what is closer to reality", then
"why not research first" — so a TURBINE-STAGES knob, default 3 (user's pick over my 2; J79-like), blade air working in
the stages after the first; 1 stage = no work exactly. A side note then pointed out the stage knob makes cooling cheaper
while the left-out spin-up (pumping) power makes it dearer: user chose INCLUDE IT, RESEARCH FIRST (needs a turbine
blade speed from the stage count + a sourced stage-loading figure; convention U² vs 2U² unsettled). Sources in the
anchor § 2. Lesson: "closer to reality" is a CRITERION, not a pick among offered options — say how far it reaches, ask
again; and a realism fix can leave its opposite-signed twin out (ask about the twin).
**2026-12-08: D23–D26.** D23 stage-loading knob default 2 (NASA SP-290: efficient stages 1–2), loading fixed when the
stage count moves. D24 every engine pays the spin-up (two-shaft HP turbine = one stage, same loading). D25 a pre-swirl
knob (user over my "none"), default to be researched. D26 Gauntner as published (coolant = Tt3, no rotor-frame heating).
Lesson: the spin-up is NOT lost power — Euler puts it into the blade air's enthalpy; charge both halves (I first told
the user the gross figure as the cost; corrected).
D25 default 0.5 (user over my 0; chosen, not published — SR 1 at ~70 % radius).
**2026-12-08 cont.: D27, D28; 3.1 and 3.4 derived.** D27 cool EVERY stage of the one-shaft turbine as needed (a probe
showed stages 2–3 need 5.1 % air vs stage 1's 4.8 % at 1500 K — first-stage-only undercharged by half); the two-shaft
LP turbine stays uncooled (rung 93's concession, told, not widened). D28 the Cool the turbine view pays the spin-up
too. D18's onset step measured negligible (0.001 K at the 1111 K onset). § 3.4 carries a "TO REWRITE per D27" box.
Next: rewrite § 3.4 per stage, then (c) the off-design pins, (d) the rung-93 mapping, then § 4. Lesson: a "realistic"
choice (3 stages) can expose a simplification nearby (uncooled later stages) — run the model's own correlation on the
new parts before building on them.
**2026-12-08 cont.: § 3.4 REWRITTEN per D27** (commit 1143300): one cooled stage repeated; the 2n shares in closed
form (`G = (1−c)A/(1+A(P−1))`, `P = Π(1+w_r)`, reduces to `shares_for`); the split follows the ACTIVE mixers (only
vane 1 active = rung 91's path, a partly-cooled reduce gate). Later onsets measured (`onset_stages.*`): all < 0.02 K.
**O14 → D29 (user, over my `Tt3`): a TAP partway along the compressor for stage 2 on; O15 OPEN (its reach — one tap or per stage, tap-pressure rule, the compressor split on/off design): RESEARCH FIRST, then ask.** Was: `Tt3` everywhere (overcharges) or an interstage tap
(cheaper, new physics). Blocks § 4, not § 3(c)/(d). Lesson (advisor): extending a user's rule (D26) to parts it was
never given for is a rule I invent — and a realism fix (D27, dearer) has an opposite-signed twin (the tap, cheaper).
**2026-12-08 cont.: O15 RESEARCHED, put to the user** (anchor § 7 O15; excerpts `scratch-archive/rung112/e3_cooling_sources.txt`).
NASA CR-168069 (GE E3 core) read first-hand: stage-2 VANES from compressor stage 7 of 10; every BLADE row from
compressor-exit air (pressure-boosted for backflow margin); tap height set by "supply pressure exceed gas total
pressure". Margin 1.5–2 % (one patent). Off design: NPSS/pyCycle hold the tap's fractions fixed (a convention).
Asked: (a) later vanes only vs every later row (D29 literal); (b) continuous tap vs whole stage; (c) margin 2 %;
(d) one tap per row. Lesson: research can NARROW a user's decision (D29 said every later row; the source taps only
vanes) — put the narrowing to the user with the measured stake (vanes 54 % of the later air), never apply it silently.
**O15 SETTLED (same day): D30 later VANES only (as E3); D31 a WHOLE compressor stage (user over my "just enough
pressure", kept after my rough estimate that on the default 5-stage compressor vane 2's tap lands at the exit — no
saving); D32 margin 2 %; D33 one tap per later vane row; D34 stage count = rung 85's own (Engine view, 5 at default,
equal work per stage).** Next: measure the off-design margin and the stage-move step, then § 3(c)/(d), then § 4.
Lesson: a "where does it sit" rule needs a COUNT — find whether the model already computes one (rung 85 did) before
offering a new knob, and show what the user's pick does at the DEFAULT (here: no saving on vane 2) before building it.
**2026-12-08 cont.: O15's two measurements DONE → O16, O17 OPEN** (probe `scratch-archive/rung112/tap_margin.rs`).
Step per tap move ≈ 0.1 % thrust (a digit, not a chart jump). The off-design guess was WRONG: a tap's margin falls
whenever `π_c` rises above design (choked turbine), so near-2 % taps (right after a design-knob step, e.g. `π_c` 10.25)
blow backwards — at/below design throttle only at 11–20 km, Mach 0–0.6; default design safe (+13 % worst). O16 options
put to the user: E3 fallback switch (step on the throttle) / larger margin from the closed form / refuse / reading only.
O17: the two gases disagree on 1 of 260 designs. Lessons: my first slam re-check read `pi_t` upside down (Mattingly
`pt5/pt4 < 1`) — a result that is the SAME number for every slam is a bug signal; the closed-form "check" matched to
round-off because it is an identity given the measured share — say what such a check cannot see.
**O16/O17 SETTLED same day: D35** a tap that would blow back switches to compressor-exit air when its spare pressure
falls below 2 % (user picked the switch over a bigger margin/refuse/warn, and 2 % over 0 %; a throttle step ~0.1 %
thrust accepted); **D36** the design's own gas places the taps, Fly it reuses them. § 4 unblocked. Next: § 3(c)/(d)
(off-design pins, rung-93 mapping), then § 4's predictions (D35's switch step gets a bar).
**D37 (same day, from a side note on D35):** the exit-air valve has a GAP in slams (opens < 2 %, closes > 2.5 %, my
unsourced figure), steady points decided valve-closed-from-design; a missing steady balance is named in words. Lesson:
an all-or-nothing switch inside a solver whose action moves its own trigger back across the line needs a stated edge
rule — check the feedback SIGN of any new switch before calling its cost "a small step".
**2026-12-08 cont.: § 3.5 (the off-design pins) DERIVED; O18, O19 put to the user.** O18 (blocks § 4): throats sized
on the cooled design (recommended; rung 110's return-to-design rule) vs uncooled (rungs 91/93) — under A, D15's "cold
point = today's" is FALSE (cold point = old equations on the cooled design's throats). O19: rung 105's vane law with
cooling — carry over two shafts' shipped convention (`cooled_a4_trial`) vs refuse. Shares wrapped AROUND the closure at
a speed, zero start. Lesson: before asking a "new scope" question, grep whether the combination already ships on a
sibling engine (the advisor called item 6 new; two shafts already ran it).
**O18/O19 SETTLED same day: D38** throats sized on the COOLED design (Fly it returns to the Design view, gated; D15's
row and § 5's reduce restated); **D39** the vane law with cooling as two shafts ship it. Next: § 3(d) (how rung 93's
*Cool the turbine* view maps onto this rung), then § 4's predictions.
**2026-12-08 cont.: § 3.6 (the existing cooling/metal knobs, rungs 91/93/94/95) MAPPED; O20, O21 put to the user.**
Three traps written: rung 94's cap / rung 95's metal leg are refused-before-evaluating in re-set mode (they'd chase a
limit the air already holds — tolerance-decided); old saved requests with shares meet the default-ON switch; rung 93's
crossing headline may be an artifact of its uncooled sizing (stake read from its archive: fixed needs 0.2–0.8 points
less air at 1500 K) — registered for § 4, not claimed. Lesson: a new loop that holds a variable AT a threshold makes
every existing limiter on that variable degenerate — list them and switch them off by rule.
**O20/O21 SETTLED same day: D40** a sizing switch on *Cool the turbine*'s Fixed framing (user over my "follow D38"),
default cooled at design, rung 93's uncooled sizing one click away; **D41** charging wins over Controls' own shares
(greyed + note; reachable with the switch off). § 3 is now complete (3.1, 3.4, 3.5, 3.6; 3.2/3.3 are headings over
rung 93's fixed point and the engine list). Next: § 4's predictions.
**2026-12-08 cont.: O9 (v) cost MEASURED IN PART (a side note asked early; user: measure now).** Two-shaft rig, native:
steady re-set point ×3.5–29 (5–27 passes, 1100–2100 K); default Controls slam 11.5 → ~100 ms (×8–10), passes set by
the 1e-12 tolerance (1e-6 halves them); slam peak shares 7.5 % total, far under caps. One-shaft equilibrium cost
UNMEASURED (no code) — a § 4 cost bar. Lesson: a fixed point's pass count is mostly its TOLERANCE — read passes per
digit before calling a loop expensive.
**2026-12-08 cont.: § 4 PREDICTIONS WRITTEN** (commits cb3a323, 859ba71): gates (§ 3's identities) split from
predictions P1–P11; estimates from an INDEPENDENT hand route (`scratch-archive/rung112/hand_estimates.py`, perfect
gas, never the shipped code). Signs: dry the charge saves fuel per thrust (P1), more stages DEARER (P2, inverts D21's
"upper bound"), lit it raises the fuel bill (P6), rung 93's crossings move to the design temperature with convection's
direction OPPOSITE film's (P5, from rung 93's LOCAL slopes). **O22 OPEN** (page share tolerance 1e−6 vs rung 93's
1e−12; blocks P11 the cost) and **O23 OPEN** (a default *Fly it* flies TWO shafts since rung 111 — fan ratio 1.6 at
bypass 0 — while its Design view is one-shaft; cooled they differ; recommended B: HP 1 stage + LP n−1 stages all
cooled; blocks P7). Asked the user both — wait for the answer.
**Lesson (the advisor caught both before push):** before freezing a bar, (1) check the engine the estimate modelled IS
the engine the page's request reaches (grep the dispatch: `two_shafts`), and name it in each grid; (2) check no cell
contradicts a refusal the design makes ON PURPOSE (D37) or one the page already makes today (run every cell uncooled
first — Fork B refuses at 2100 K); (3) a slope for a sign claim is the LOCAL slope at the point, never the average out
to a far crossing (P5's convection flipped).
**Same day, ANSWERED:** D42 (O23) cool the LP turbine too — a two-shaft design's stage knob = 1 HP + n−1 LP stages,
all cooled, the Design view split the same way; D43 (O22) 1e−6 on the new paths only, *Cool the turbine* keeps
1e−12. Next: derive D42 in § 3.3 (LP blade speed, taps on two compressors, source the J57's 1 HP + 2 LP), then
re-estimate and re-freeze P7; then code.
**2026-12-08 cont.: § 3.3 (D42) DERIVED** (commit b981ae4; hand route `scratch-archive/rung112/hand_two_shafts.*`).
One balance per shaft (LP carries the fan's bypass work), blade speed per shaft, `η_HPT/η_LPT` from `split_rung109`
on the UNCOOLED lumped design (forced), `n = 1` on two shafts refused in words, compressor counts per spool by rung 85
(the Engine view then draws the same 5 compressor stages as 1 LP + 4 HP, switch on; my first re-typed formula said 1+3 — it lacked the chart slope l 0.7; the advisor had me check it against the real 5). J57 1 HP + 2 LP sourced
(NASM J57-P-4, first-hand; its turbine uncooled; compressor split disputed, not used). Opening design: air 6.56 %
vs one-shaft 8.24 % (HP stage does 85 % of the work). P7 re-estimated, bars PROPOSED. **O24 OPEN** (an LP-compressor
stage qualifies for a tap in 232/2358 hand cells; recommend HP stages only on simplicity — E3 has one compressor, it sources nothing here) and **O25 OPEN** (rung 104's default-ON
LP law with air joining between LP rows; recommend D39's blind convention). Asked the user — wait.
Lesson (advisor): before asking where a rule's input comes from, RUN the rule over the range — it may answer itself,
or show exactly where it doesn't (here: 232 cells, never at the default).
Lesson (advisor, same step): a formula RE-TYPED from the code for a hand route must be checked against one value the
page already shows before any number from it is quoted (the stage count missed the chart slope: 3 vs the real 5);
and a source that never faced the choice (a one-compressor core) cannot support an option about two compressors.
**Same day, ANSWERED:** D44 (O25) rung 104's LP law kept, blind to the air joining between LP rows, stated (exact in
fixed mode; ~2 % of core air moves in re-set). D45 (O24) HP-compressor stages only — the user chose "research first";
P&W E3 (NASA CR-167973 pp. 166–167, read off page images, PDF page = report page + 20) takes every LP-turbine air
stream from HP-compressor stages (its LP airfoils uncooled, p. 114). P7 FROZEN (unchanged under D45: 0.0 difference
on its cells). § 3 and § 4 complete — NEXT: CODE (rung 112's build).
**2026-12-24: PART 2 BUILT** (one-shaft *Fly it* + slam, `rust/src/flown_cooling.rs`, anchor § 9). P4 9 of 16 (TSFC sign
0 of 6, the 1600 K size), P8 (a) missed on both readings of its row, (b) on the row as written (`π_c` 19.5 on a 1240 K
design, 15–16 K). One cause: the estimates borrowed DESIGN points, which hold `π_c`; a flown engine's `π_c` moves with
its air. NEXT: the user's call on the cost (equilibrium gas 2.5 s a point native), then two shafts.
**Lessons:** (1) never carry a design-point slope to a flown claim: ask what the shaft does to `π_c`. (2) Before a
registered grid is scored, compare the scan's cells with the ROW'S OWN WORDS; I scanned another reading of P8 and wrote
"the whole registered grid" (caught before commit). A row that lists knobs must say which go together. (3) A law fed its
own last answer can diverge in one regime only (the vane law below choke): test every law × an UNCHOKED design.
**2026-12-24: D46** (user): the cooled *Fly it* on the equilibrium gas works out the chosen point only by default, the whole
running line SELECTABLE. Built on the page for one shaft (anchor § 10; `sandbox_cooled_fly.rs`); the full line measured 47 s in
a browser. The charge switch is OFF by default until two shafts and the Design view charge too (D14 = on, still owed). NEXT:
two shafts, or the cooled slam on the page.
**Lesson:** a shared page helper can hold an identity that a new effect breaks (the T–s chart read station 5 on station 4's
mixture, true until air joins between them): grep the helpers for "the same value, so" comments before reusing them.
**2026-12-24: PART 3 BUILT** (two-shaft DESIGN POINT, `rust/src/charged_two_shaft.rs`, anchor § 11), user said yes to two shafts
first. P7 18 of 18. NEXT: the same engine in *Fly it* (rungs 110/111's matcher with D38 throats, D44's LP law), then the Design
and Engine views, then the switch ON (D14).
**Lessons:** (1) when an independent route disagrees, compare the UNCOOLED pair and each intermediate state before moving the
bar: here air and temperatures matched and only a pressure did not, which named the cause (one held efficiency against two).
(2) A hand solver that stops after N passes must say whether it converged; one of my reference cases was an endless alternation.
(3) A bar I called "second order" was first order; halve the input and look.
**2026-12-24: PART 4 BUILT** (two shafts and the turbofan in *Fly it*, steady, `rust/src/flown_two_cooling.rs`, anchor § 13; on the
page). D46 not applied on two shafts (its reason, the wait, is not there). NEXT: the cooled slam (page view, then two shafts),
the Design and Engine views, then the switch ON (D14).
**Lessons:** (1) look for other branches' versions of a part before building it: `claude/nifty-fermat-dm24ew` had one; ported and
compared, it exposed a tap convention. (2) A rule made for a cost must be re-measured when the engine changes.
**2026-12-24: PART 5 BUILT** (the *Design* and *Engine* views, `sandbox_cooled_design.rs`, anchor § 14). The two views D14 waited
for exist; D14 itself is ONE constant (`COOLING_OPENS` in the template), put to the user because ON makes the opening *Fly it*
refuse its slam. NEXT: D14, the cooled slam on the page, D17.
**Lessons:** (1) look at the picture: every drawn-stream check passed while the streams were invisible (grey on grey). (2) A note
written by one view's render goes stale in another view that shares its knobs. (3) Two routes to one fixed point agree to its
tolerance, not to 1e-12.
**2026-12-27: PART 8 BUILT** (*Size the blades*, `rust/src/charged_steady.rs`, anchor § 17), D16 done; Q1–Q5 5 of 5. NEXT: D14's switch ON,
*Cool the turbine* (D28, D40), the afterburner with cooling in *Fly it*, D17.
**Lessons:** (1) a random test that accepts "did not settle" as a refusal hides solver bugs: make "gave up" a failure, and trace
a physical-sounding refusal too: one came from an overshooting trial pass (the advisor's catch). (2) A fixed point whose
answer opposes itself swings near its limit: divide the step by one minus the measured response. (3) `rung104`'s r1b fails on Linux (its
record is Windows's libm, last digits); the Windows gate decides it.
**2026-12-27: PART 9 BUILT** (*Cool the turbine*, `rust/src/charged_fixed.rs`, anchor § 18), D28 and D40 done; P5 21 of 24, S1 and S2 hold.
Still not charged: the Burner's nozzle reading (D17), *Fly it* with an afterburner. NEXT: D14's switch ON, the afterburner with cooling in *Fly it*, D17.
**Lessons:** (1) a slope measured on one sizing does not carry to another: this engine and a fresh one cross where their `Tt3` are equal, so
predict from that. (2) A solve that needs a second special rule needs a better step: rules on the scalar step fixed one engine and
lost others, Broyden on all the moving numbers fixed them all. (3) Hunt every form of a view: the knob form gave up where the sweep never did.
**2026-12-28: PART 10 BUILT** (the afterburner in the cooled *Fly it*, `rust/src/cooled_afterburner.rs`, anchor § 19), one shaft and two; B1-B5 46 of 48
(B3 misses twice: thrust is push minus intake drag, I predicted from the airflow alone). NEXT: D17, then D14's switch ON.
**Lessons:** (1) a continuation must carry ALL its unknowns: the walk restarted the cooling shares at zero, so its first trial was the uncooled
engine running away, and I had called the resulting chart-edge refusals genuine. (2) A refusal's direction is part of it: "too slow" was
printed for a compressor asked to go too fast (the sign of the two bracket numbers tells). (3) "Did not settle" next to a clean edge: scan close
to the edge. Speeds falling like a square root ALL the way in say it is the edge; the last steps shrinking 4x instead of 2x said the loop was merely slow
(I first read that table as a clean fold). (4) Renaming a give-up hides it from the hunt: hunt on the raw reasons (the advisor's catch).
**2026-12-28: PART 11 BUILT** (D17, the *Burner* view's nozzle reading and flows, anchor § 20); N2 misses at 1900 K (fuel adds moles). Every view is charged.
NEXT: D14's switch ON (`COOLING_OPENS` = 1 in the template), the user's call. **Lesson:** before a page states a result as a rule, count it over random engines: 5 of 245 broke it.
**2026-12-28: D14 BUILT** (the page OPENS with the cooling air charged, anchor § 21). Page only: the model's defaults stay off, a link always names its
switch, one without it opens off. **Lessons:** (1) moving a default changes the meaning of everything stored as a difference from it. (2) Test a
link on EVERY view: a shared *Design* link had shown the opening engine's numbers under its own knobs, and the one check used *Fly it*.
**2026-12-28: CLOSED OUT** (spec, CLAUDE.md row, plain note, charts page): [[rung112-cooling-charged]]. NEXT: rung 113.
**2026-12-28: RUNG 113 STARTED: its predictions checked against rung 112's page** (anchor § 8, no rung-113 code). D6's turbine rule is mis-posed (O12): at a
fixed stage count blade stress RISES with radius, and the opening engine's LP turbine at loading 2 has blades past the shaft's centre line. O13: rung 112 already has a
stage knob (3) beside D6's (1). Both put to the user. P4 is settled by construction; P5/P6 need a named engine. P1 and P1b scored: MISS (0.45 τ, bar 0.7–1.4).
**Lessons:** (1) when moving one variable in a formula, list what the RULE holds fixed (stage count and work, not loading); O6 held the wrong one. (2) Run a registered
cell with ITS registered knobs: my first P2 probe used the page's 1.4 tip Mach, not 1.0, and flipped the verdict. (3) A source's formula may be a FIT: read its derivation before
using it as a property of every engine.
**Same day, ANSWERED:** D47 blade life a READING (exit axial Mach 0.35 and a hub/tip floor 0.68, both knobs, sourced); D48 rung 112's stage knob sets the turbine that is weighed. **RUNG 113 PART 1 BUILT**
(`rust/src/rotor_inertia.rs`, anchor § 10): P2 rpm and `τ` 3 of 3, inertia 1 of 3; P5 0.441 s hit; P6 76 % MISS; P7 1.75 hit. NEXT: part 2, the page (measure the spin-up the floor's faster blades leave out first).
**Lessons:** (1) "every omission makes it lighter" must be checked against the ASSUMPTIONS too: a cooled blade's shape used solid made it heavier. (2) A wall added late (the hub/tip floor) moves
a quantity another rung already charged for (blade speed): re-estimate the mismatch at the FINAL defaults.
