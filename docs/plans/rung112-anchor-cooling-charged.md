# Rung 112 anchor — THE COOLING AIR CHARGED (the page pays for its turbine cooling)

**Status: PARTS 1 AND 2 BUILT. Part 1, 2026-12-23: the one-shaft design point (`rust/src/charged_cooling.rs`), P1, P2,
P3, P6 and P10 scored: § 8. Part 2, 2026-12-24: the one-shaft *Fly it* and slam (`rust/src/flown_cooling.rs`), P4 and P8
scored, BOTH MISSED IN PART: § 9. On the page's *Fly it*, one shaft, OFF by default so far: § 10. Part 3, 2026-12-24: the
two-shaft design point (`rust/src/charged_two_shaft.rs`), P7 scored 18 of 18: § 11. Part 4, 2026-12-24: that engine and the
turbofan in *Fly it* (`rust/src/flown_two_cooling.rs`), steady points only, on the page: § 13. Part 5, 2026-12-24: the page's
*Design* and *Engine* views (`rust/src/sandbox_cooled_design.rs`, `sandbox_cutaway.rs`): § 14. Part 6, 2026-12-26: the throttle
slam, two shafts in the model and both engines on the page (`rust/src/sandbox_cooled_slam.rs`): § 15.** **PREDICTIONS WRITTEN, 2026-12-08 — split out of the real-seconds anchor by D19 (2026-12-07).** The user's
decisions (D7–D41), the derivations (§ 3) and the predictions with their frozen bars (§ 4) are here; no rung-112 code
existed then. O22 and O23 are settled as D43 (the share tolerance) and D42 (a two-shaft design cools its LP turbine too).
**D42 DERIVED in § 3.3 (2026-12-08); P7 re-estimated on the split turbine and its bars FROZEN after O24 (D45, HP
stages only) and O25 (D44, the LP law kept) were settled. Next: code.**

**Origin.** Rung 113 (real seconds, `docs/plans/rung113-anchor-real-seconds.md`) sizes the turbine blades for creep
at a metal temperature. Its D7 cools the blade to Gauntner's 1985 limit with rungs 91/93's cooling air and CHARGES
the engine for that air. D8 put that charge into the cycle the page shows, and D19 made the charge its own rung,
built first: **rung 112 = the turbine cooling air charged on every page view whose metal is over its limit.** The
decision numbers (D7–D19) and open-item numbers (O7–O11) are kept from the joint anchor so earlier commits and
memory still point at the right line.

| decision | the user's choice |
|---|---|
| D7 blade temperature (O1) | **CHARGE THE COOLING AIR** — the blade is cooled to Gauntner's 1985 limit by rungs 91/93's cooled design, and the engine pays for that air (user, 2026-12-07, over my "cap, do not charge"); its reach is O7 |
| D8 where the charge shows (O7.1) | **THE PAGE'S CYCLE TOO** — thrust and fuel move on every run whose metal is over its limit (user, 2026-12-07, over my "sizing only"); § 5's bit-for-bit rule no longer holds as written — which runs move is O8 |
| D9 gas of the cooled run (O7.2) | **EXTEND THE MIXERS TO THE REAL GASES** (user, 2026-12-07, over my "perfect gas, disclosed") — rung 91's two mixers gain the thermally perfect / reacting / equilibrium gases |
| D10 rows held at their limit (O7.3) | **VANE AND BLADE BOTH** (user, 2026-12-07, as recommended) — rung 93's `try_limited_design` fixed point |
| D12 where the charge enters (O8.1) | **A NEW ENTRY POINT THE PAGE CALLS** (user, 2026-12-07, as recommended): `build_turbojet(…).run` stays rung 6 bit for bit — "for now; we may consider it in the main run afterwards" (a later step, not this rung) |
| D13 which views (O8.2) | **EVERY OVER-LIMIT VIEW** (user, 2026-12-07, over my "one-shaft engine only") — the fan and afterburner designs and the two-shaft *Fly it* / slam too; their cooled code is part of this rung. Its reach (the rigs, the Burner view, the staging) is O9 |
| D14 the switch (O8.3) | **"charge the turbine cooling air", ON by default on the page** (user, 2026-12-07, as recommended); off = today's page, bit for bit |
| D15 off-design shares (O8.4) | **RE-SET AT EVERY POINT** (user, 2026-12-07, over my "frozen at design") — each steady point and each instant of a slam takes the air that holds its metal at the limit (rung 93's framing A, applied off design); zero air below the limit, so a cold point is today's uncooled point — **restated by D38:** it runs today's uncooled equations on the cooled design's throats, so it is today's point only when the design itself needs no air |
| D16 the rig views (O9.i) | **CHARGE THEM TOO** (user, 2026-12-07, over my "leave the rigs") — *Controls* and *Size the blades*; every fuel-limiter and airflow-lever cell that refuses cooling today (`refuse_cooling`) gains it |
| D17 the Burner view's nozzle reading (O9.ii) | **THE COOLED ENGINE** (user, 2026-12-07, as recommended) — with the switch on, rung 14's bracket reads the cooled station 9 (the diluted gas) |
| D18 mixing on the equilibrium gas (O9.iii) | **RE-EQUILIBRATE AT EACH MIXER** (user, 2026-12-07, over my "frozen blend") — the chemistry re-balances at each mixer outlet, then is frozen downstream as today; on the reacting gas the two coincide (lean complete products blend linearly in `f`) |
| D19 staging (O9.iv) | **SPLIT, COOLING FIRST** (user, 2026-12-07, as recommended) — **rung 112 = the cooling air charged on every over-limit view; rung 113 = real seconds (this anchor's §§ 0–6); the turbofan slam moves to rung 114.** The renumbering edits are O10 |
| D20 overheating (O11) | **BOTH, ON A SWITCH** (user, 2026-12-07) — "cooling air: re-set at every point / fixed at design"; **re-set the default** (D15 stands); fixed-at-design sizes the shares at the design point and holds them, the metal temperature then a READING that can exceed its limit (rung 93's fixed-engine framing B, off design). Every engine D13/D16 reaches carries both |
| D21 blade air on ONE shaft | **A TURBINE-STAGES KNOB, DEFAULT 3** (user, 2026-12-07: "what is closer to reality", then "why not research first", then 3 over my 2) — on the one-shaft engine the blade air rejoins after the FIRST wheel and works in the remaining stages; 1 stage = no work (the upper bound on cooling's cost) exactly. Sources (§ 2): Masci & Sciubba 2019's cooled first stage + uncooled rest; Yin & Gangoli Rao 2017's "50 % of the cooling air for the first stage HPT rotor participates in the work output" (their own compromise, citing Walsh & Fletcher 2004); real one-shaft turbojets near our pressure ratio 10 — J85 (8.3, 2 stages), Atar 9 (2), J79 (about 12, 3). The Engine view draws the knob's count (today 2, a fixed drawing choice). **Under D27 (every stage cooled) the "upper bound" wording is predicted FALSE: § 4 P2 predicts one stage is the CHEAPEST to cool.** The two-shaft HP turbine stays ONE stage (its blade air works in the LP turbine) — named, not widened. Which variable splits the stages (work, temperature drop or pressure ratio) is a § 3 derivation choice, not a user one |
| D22 the spin-up (pumping) power | **INCLUDE IT, RESEARCH FIRST** (user, 2026-12-07, prompted by a side note: the stage knob makes cooling cheaper, the left-out spin-up dearer). Blade air must be brought to the wheel's speed before it enters it — shaft power of order blade speed squared per kg of blade air (the Euler work equation). The model has no TURBINE blade speed: derive it from the stage count (D21) and a published stage-loading figure, sourced before any bar. ~~A rough size before research: a quarter to a third of the work D21 gives back~~ — **SUPERSEDED, never a bar**: that was the GROSS spin-up, counted as lost. By the Euler work equation the shaft power goes INTO the blade air's total enthalpy (it rejoins hotter, and the later stages and the nozzle recover part), so § 3 charges BOTH halves — the shaft debit and the same energy added to the blade air at the mixer after wheel 1 — or the mixer's energy assertion checks something false. Pre-swirl nozzles, which cut it, would be a further user choice |
| D23 the turbine blade speed | **A STAGE-LOADING KNOB, DEFAULT 2** (user, 2026-12-08, as recommended) — the loading `Δh_stage/U²` (NASA SP-290's reciprocal speed-work parameter; efficient stages 1–2, § 2), default 2 (the few-stages end); the blade speed follows from the turbine's own work, the stage count and the loading. **Loading stays fixed when the stage count moves** (more stages ⇒ slower blades). `Δh` from the model's own run, never a hand estimate |
| D24 which engines pay the spin-up | **EVERY ENGINE** (user, 2026-12-08, as recommended) — the two-shaft HP turbine gets its blade speed the same way (its own work, ONE stage — D21 — and the same loading), so the spin-up is charged by one rule everywhere |
| D25 pre-swirl | **A PRE-SWIRL KNOB** (user, 2026-12-08, over my "none") — `k`, **the share of the spin-up the pre-swirl saves**: the blade air's angular momentum on arrival as a share of what it leaves the blade with, `k = SR·(r_p/r_b)²` (SR the nozzle's swirl over disc speed, `r_p` the nozzle's radius, `r_b` where the air leaves the blade; Euler, § 3), so the charge is `U_b²(1−k)`. 0 = no pre-swirl, the full spin-up; **capped at 1** (above it the coolant would drive the rotor); `k = 1` is an exact reduce (no debit, no enthalpy added — D22 off). Researched: SR near 1 is sourced (losses least near 1; a patent gives 1.15–1.25); `r_p/r_b` is engine geometry, NOT sourced, so any default above 0 is chosen. Per D26 it moves shaft power only — it does NOT lower the blade's air demand (a concession). **Default 0.5** (user, 2026-12-08, over my 0): a CHOSEN middle, not published — about SR = 1 from nozzles at roughly 70 % of the blade radius; the spec says so |
| D26 the coolant temperature the metal sees | **GAUNTNER AS PUBLISHED** (user, 2026-12-08, as recommended) — the blade's coolant stays the extraction temperature (`Tt3`, rung 93's `TC`, the temperature his fit was made with); the rotor-frame heating of an unswirled coolant (≈ `U²/2cp`, 25–50 K at these speeds, rough) is NOT added, so nothing is counted twice. Stated in the spec's concessions |
| D27 the later stages (O13) | **COOL EVERY STAGE AS NEEDED** (user, 2026-12-08, as recommended) — every row of every stage of the one-shaft turbine takes the air Gauntner says its metal needs (later rows: pattern factor 0.13, rung 93's rules), each stream rejoins after its own row, and each stage's blade air pays its own spin-up. § 3.4 is restructured from "cooled first stage + uncooled rest" to per-stage cooling. The two-shaft LP turbine stays uncooled — rung 93's existing concession, told to the user, not widened |
| D28 the spin-up on *Cool the turbine* (O12) | **YES, CHARGE IT THERE TOO** (user, 2026-12-08, as recommended) — one rule on every view; that view's page numbers move (rungs 91/93's own tests and oracles do not) |
| D29 the later rows' coolant (O14) | **A TAP PARTWAY ALONG THE COMPRESSOR** (user, 2026-12-08, over my "compressor exit") — stage 2 onward is cooled by colder, cheaper air taken from partway along the compressor; stage 1 keeps `Tt3` (D26). New physics, RESEARCH FIRST; what it reaches is O15 — **narrowed by D30** |
| D30 which later rows are tapped (O15 a) | **THE LATER VANES ONLY** (user, 2026-12-08, as recommended) — as the GE E3 (NASA CR-168069 p. 48): the stage-2 vanes from compressor stage 7, every blade row from compressor-exit air. Later blades keep `Tt3` (D26's coolant); D29 narrowed to the vanes |
| D31 how high each tap sits (O15 b) | **A WHOLE COMPRESSOR STAGE** (user, 2026-12-08, over my "just enough pressure", and KEPT after my rough estimate that on the default 5-stage compressor the stage-2 vane's tap lands at the compressor exit — no saving — and the stage-3 vane's at stage 4) — at design, the lowest stage EXIT whose pressure is at least (1 + margin) × the row's inlet total pressure; the taps step from stage to stage as design knobs move (stated, accepted) |
| D32 the margin (O15 c) | **2 %** (user, 2026-12-08, as recommended) — the top of US 9 797 261's 1.5–2 %; pipe losses folded in |
| D33 taps per row (O15 d) | **ONE PER LATER VANE ROW** (user, 2026-12-08, as recommended) — the same rule row by row; at `n = 2` one tap |
| D34 the compressor's stage count (from D31) | **THE PAGE'S OWN COUNT** (user, 2026-12-08, as recommended) — rung 85's sizing (`blade_speed::size`, the Engine view's `compressor.stages`, 5 at the default design), each stage an equal share of the work (rung 85's repeating stage, `K* = Δh(1+l)/U²`); no new knob, and the drawing agrees |
| D35 a tap that would blow back (O16) | **SWITCH TO COMPRESSOR-EXIT AIR** (user, 2026-12-08, as recommended) — E3's fallback (NASA CR-168069 p. 58): at any point, a later vane whose tap's spare pressure falls **below 2 %** (D32's own margin; user, as recommended over "below 0 %") is fed from the compressor exit instead (coolant `Tt3`, no work saved). Decided at every steady point and every slam instant, like D15's shares; never at the design point (the tap is placed with ≥ 2 % there). In D20's fixed-at-design mode the shares stay frozen and only the coolant switches, so the metal reading rises. **Cost, accepted:** a step on the *Fly it* throttle and inside slams where the feed switches, about 0.1 % of thrust (O15's step figure) — a new kind of step, beside D31's design-knob steps. The default engine never switches on the probe's grid (+13 % worst) |
| D36 which gas places the taps (O17) | **THE DESIGN'S OWN GAS** (user, 2026-12-08, as recommended) — the taps (and rung 85's stage count, D34) are placed once on the design's own gas, the Engine view's; *Fly it* and the slams reuse that placement, so the drawing always matches the engine flown. Cost: one design run on that gas per *Fly it* call |
| D37 the valve at its switch point (a side note on D35) | **A GAP IN SLAMS, A CLOSED-VALVE RULE FOR STEADY POINTS** (user, 2026-12-08, as recommended over a gap knob, no gap, or a gradual valve). Why it is needed: switching to exit air adds compressor work, the spool settles slightly slower, `π_c` falls and the tap's margin RISES back over 2 % — so a stateless switch has a thin zone with no self-consistent state (hand estimate: a few hundredths of a point of margin, a couple of kelvin of throttle; to be MEASURED in § 4), the trap of rungs 83–84. **Rule:** in a slam the valve is a STATE — it opens when the tap's margin (read in the instant's own state) falls below 2 % and closes only when it rises above **2.5 %** (my choice, unsourced; E3 gives no gap). A steady point has no history: it is decided as if arriving from design (valve closed there): open only if the margin read with the tap feeding is below 2 %. If the steady balance then does not exist (the balance residual jumps across zero at the switch), the page says so in words ("the valve sits at its switch point") rather than report the switch speed as a balance. In a slam's settle phase inside that zone the valve may cycle ("hunting"), as a real one would; shown, not hidden |
| D38 which design sizes the throats (O18) | **THE COOLED DESIGN** (user, 2026-12-08, as recommended) — with the switch on, `A4` is sized on the cooled design's burner gas and `A8` on its nozzle gas (an unchoked design at its actual exit, rung 110's rule), so *Fly it* at the design flight and throttle returns to the Design view (gated). Both D20 modes fly these throats; the *Cool the turbine* view keeps its own sizing. Cost, accepted: a cold point is today's uncooled equations on the cooled design's throats (D15's row restated) |
| D39 the vane law with cooling (O19) | **AS TWO SHAFTS** (user, 2026-12-08, as recommended) — rung 105's law reads the turbine's expansion on the burner gas and does not see the vane air between its rows, as `cooled_a4_trial` already ships on two shafts; no shortcut while any share is active |
| D40 *Cool the turbine*'s sizing (O20) | **A SIZING SWITCH** (user, 2026-12-08, over my "follow D38") — "throats sized: cooled at design / uncooled (rung 93)" on the *Fixed* framing (its limited shares, its knob form and its bare columns); **default cooled at design**, so by default the *Fixed* engine is the *Controls* engine (D38) and rung 93's published result stays one click away. *Fresh* is unaffected. Reduce: uncooled sizing with `k = 1` ⇒ rung 93's view bit for bit. Experiment 19's numbers move (default sizing and the spin-up) |
| D41 *Controls*' own shares (O21) | **CHARGING WINS** (user, 2026-12-08, as recommended) — with the switch on, the vane/blade share knobs are greyed and ignored, with a note ("set by the metal while the cooling air is charged; turn charging off to set your own"); your own shares stay reachable with the switch off (today's rung-91 page). An old saved request with shares and no switch key runs charged: valid, not refused, its numbers moved. Experiment 19's closing sentence is rewritten to say so |
| D42 the turbine a two-shaft design cools (O23) | **COOL THE LP TURBINE TOO** (user, 2026-12-08, as recommended). Whenever the design flies two shafts (bypass above 0 or fan ratio above 1, the page's opening design included), the stage knob counts the WHOLE turbine: one HP stage plus `n − 1` LP stages (`n ≥ 2` there), every row cooled as needed, the later vanes tapped. The HP stage's work is the HP compressor's; the LP stages share the LP compressor's (and fan's) work equally. The Design view splits its turbine the same way, so *Fly it* returns to it (D38, rung 111's gate 11). It widens D27's "LP stays uncooled" on the page's flown engine only; the rig views keep rung 93's engine. **DERIVED in § 3.3 (2026-12-08)**: the LP blade speed from its own shaft, the taps on two compressors (O24), rung 104's LP law (O25); the J57's 1 + 2 turbine sourced (NASM J57-P-4) |
| D43 the share tolerance on the page (O22) | **1e−6 ON THE NEW PATHS ONLY** (user, 2026-12-08, as recommended) — every re-set path this rung adds stops at 1e−6 (a ten-thousandth of a percent of the air; O9 (v): about half rung 93's passes); *Cool the turbine* keeps rung 93's `SHARE_TOL` 1e−12, so gate 6's reduce to rung 93 stays bit for bit |
| D45 where the LP turbine's tapped air comes from (O24) | **HP-COMPRESSOR STAGES ONLY** (user, 2026-12-08, as recommended, after asking to research first) — D31's rule runs over the HP compressor's stage exits only; an LP-compressor stage is never named (asserted). Sourced: Pratt & Whitney's E3 (NASA CR-167973 pp. 166–167) takes every LP-turbine air stream from HP-compressor stages; its LP airfoils are uncooled (p. 114), so the source covers where the air comes from, not that LP vanes are cooled (D42's). Every compressor passes the same core air; cost on the hand route's 232 cells where an LP stage would qualify: median −0.04 % of thrust, worst −5.6 % |
| D44 rung 104's LP law with air joining between the LP rows (O25) | **KEEP IT, STATED** (user, 2026-12-08, as recommended) — the law as it ships, reading the LP turbine's overall expansion on the gas entering it, blind to the air joining between its rows (D39's convention, now on a default-ON law). Exact at the design point and in D20's fixed mode; in re-set mode off by however much the ~2 % of core air joining between the LP rows moves with throttle — a concession in the spec. The capture is the cooled design's (D38) |
| D46 the running line on the equilibrium gas (§ 9's cost) | **THE CHOSEN POINT ONLY BY DEFAULT, THE WHOLE LINE SELECTABLE** (user, 2026-12-24: the default as recommended, the option theirs) — only with the cooling air charged and only on that gas; the page says why there is no line. Built: § 10 |

## 0. What it adds, in one paragraph

Since rung 91 the model can bleed compressor air to cool the turbine vanes and blades, and since rung 93 it knows how
much air the metal needs (Gauntner's correlation, a material year and a part life). But only the two-shaft, perfect-gas
engine of the *Cool the turbine* view ever pays for it; every other view runs its turbine uncooled at temperatures the
metal could not survive (§ 7 O8 fact (c): on the Design view the vanes need air from `Tt4` ≈ 997 K, the page's
default is 1500 K). This rung makes every view pay: behind one switch, ON by default (D14), each point takes the air
that holds its vane and blade metal at their limits (D10, D15), the air rejoins the gas through rung 91's two mixers
extended to the real gases (D9, D18), and thrust and fuel move. The CLI, the oracles and the charts page do not move
(D12).

## 1. Facts (read in the code, nothing run) — see § 7 O7 (a)–(c) and O8 (a)–(c)

## 2. Sources

Rung 91 (`docs/rung91-spec.md`: the two streams, Mattingly's adiabatic constant-pressure mixers) and rung 93
(`docs/rung93-spec.md`: Gauntner, NASA TM-81453, the cooling correlation, the allowable metal temperature). No new
source is needed for the charge itself; D18's re-equilibration uses the equilibrium gas already in the model (rung 6).

**For D21/D22 (researched 2026-12-07, before any derivation):**
- Masci, R. & Sciubba, E. (2019), "A Gas Turbine Cooled-Stage Expansion Model for the Simulation of Blade Cooling
  Effects on Cycle Performance", Int. J. Turbomach. Propuls. Power 4(4), 36 (https://www.mdpi.com/2504-186X/4/4/36) —
  § 3: "the turbine was divided into a HP cooled stage topping a series of uncooled ones"; § 4: the turbine's work is
  "the sum of the cooled first stage and uncooled downstream stages work outputs", the latter "the major portion".
- Yin, F. & Gangoli Rao, A. (2017), "Performance analysis of an Aero Engine with Interstage Turbine Burner",
  The Aeronautical Journal 121, 1605–1626 — their stated assumptions: NGV air "completely mixes with the mainstream
  before the expansion through the blade"; "50% of the cooling air for the first stage HPT rotor participates in the
  work output of the turbine" (a two-stage HPT; a compromise of theirs, among methods citing Walsh & Fletcher 2004).
- Stage counts: J79 17-stage compressor, 3-stage turbine (Smithsonian NASM; USAF Museum fact sheet); J85 8-stage
  compressor, 2-stage turbine, overall pressure ratio 8.3 (Smithsonian NASM J85-GE-17A; Wikipedia); Atar 8/9 a
  nine-stage compressor and two-stage turbine (Wikipedia; Polish Aviation Museum, Atar 09C). J79 pressure ratio "about
  12" is a design goal found in one source, not a confirmed rating.
- D22's stage loading: NOT yet sourced — searches found a 1.5–2.5 range (Cohen et al. 1987, as quoted second-hand)
  and 1.7–1.85 in a definition with 2U² in the denominator (an HPT design review, unreadable to automated fetch); the
  convention must be settled from a primary text before it feeds a bar.
- **Primary text found:** Glassman, A. J. (ed.), *Turbine Design and Application*, NASA SP-290 (full text
  https://archive.org/stream/nasa_techdoc_19950015924/19950015924_djvu.txt). Ch. 2, eq. (2-66): the speed-work parameter
  `λ = U²/(gJ·Δh)` (US units; `λ = U²/Δh` in SI), its reciprocal the "loading factor or loading coefficient" (2-67).
  Ch. 3 (Stewart): "For each diagram type, the highest efficiency occurs at a speed-work parameter, λ, value of 1 …
  Between λ=1 and λ=0.5, the efficiency curves are rather flat. As λ is reduced below 0.5, efficiency decreases more
  rapidly. High total efficiencies, therefore, are achievable with any of these diagram types for λ values greater than
  about 0.5." So the stage loading `Δh/U²` of an efficient stage lies in 1–2 — the value within it is NOT yet chosen.

**For D29 / O15 (researched 2026-12-08):** NASA CR-168069 (the GE E3 core: which compressor stage cools which turbine
row, and the tap-pressure rule), US patent 9 797 261 (the backflow margin), NASA pyCycle's compressor bleed port (the
NPSS off-design convention). Quotes and pages in § 7 O15.

## 3. The physics to build (to DERIVE before code — headings only for now)

- 3.1 The mixers on the real gases (D9, D18) — **DERIVED 2026-12-08**, below.
- 3.2 The limited shares at a point (D10, D15): the vane and blade streams that put both metals AT their limits —
  rung 93's `try_limited_design` fixed point, now at every steady point and every slam instant; zero below the limit.
- 3.3 Each engine (D13, D16): one shaft steady (Design, Engine, Burner's nozzle reading — D17) and flown (*Fly it*,
  slams); the turbofan (rung 109) and its flown two shafts (110/111); the afterburner (102); the rig views' two-shaft
  engine — every *Controls* fuel-limiter and airflow-lever cell that refuses cooling today (`refuse_cooling`).
  **D42's split turbine DERIVED 2026-12-08**, below (after § 3.1); O24, O25 settled as D45, D44.
- 3.4 The one-shaft stage split (D21), the turbine blade speed (D23, D24) and the spin-up with its pre-swirl (D22,
  D25) — **DERIVED 2026-12-08, rewritten the same day per D27** (every stage cooled), below. Its later rows' coolant
  is D29 (a compressor tap), narrowed and placed by D30–D34 (O15 settled). O16 and O17 are settled as D35 (a tap
  that would blow back switches to compressor-exit air, below 2 %) and D36 (the design's own gas places the taps).
- 3.5 The off-design pins (the bill's "§ 3(c)") — **DERIVED 2026-12-08**, below: every place that equates the gas
  through `A4` with the gas through a later throat, each given its cooled form. Two items need the user (O18, O19).
- 3.6 The existing cooling and metal knobs (the bill's "§ 3(d)", rungs 91/93/94/95) — **MAPPED 2026-12-08**, below:
  each knob in the three states (charge off / on, re-set / on, fixed at design). Two items need the user (O20, O21).

### 3.1 The mixers on the real gases

**The energy zero (read in `rust/src/gas.rs`).** Every non-perfect section — the cold air, rung 3's fixed products,
rung 4's reacting products, rung 6's frozen equilibrium mixture — books `h(T) = R·∫cp dT` through the NASA polynomial
with NO constant (`TpgSection::h`: the `a6` formation term dropped, "datum h(0) = 0"), and a mixture's coefficients are
its species' coefficients mole-weighted (`mixture`). So every species carries the SAME zero in every section, and a
mixture's `h` is the mass-weighted sum of its species' `h`. Only the burner adds formation (`h_t_abs`,
`h_products_abs_b`, scale B).

**Air is the same air in both sections (rung 4 on).** `products_composition(0)` is exactly the normalised air (N₂, Ar,
O₂; CO₂ = H₂O = 0), so `h_t(T, 0) = h_c(T)` — equal up to the order the species are summed in (`AIR` is N₂, O₂, Ar;
the products are N₂, Ar, CO₂, H₂O, O₂), i.e. to rounding. **Gate C1:** `|h_t(T,0) − h_c(T)| ≤ 1e−12·h_c(T)` over
200–2400 K on the reacting gas.

**The reacting gas (rung 4/5): today's balance is EXACT.** `products_composition` is linear in the fuel per mole of
air, so lean complete products at `f` plus air ARE the lean complete products at the diluted `f_out` — the dilution
conserves every species, the formation enthalpies cancel, and the sensible balance rung 91 already writes,
`G·h_t(T_g, f) + ε·h_c(T_c) = (G+ε)·h_t(T_out, f_out)`, is the whole energy balance (no approximation). Fork B
(scale B) reduces to it by the same cancellation. The code needs only `mixed_tt`'s perfect-gas gate lifted for this gas.

**The thermally perfect gas (rung 3): the same balance, with rung 3's concession.** Its hot section is ONE fixed
products mixture (`PRODUCTS`, `far` ≈ 0.030) that does not hear `f`, so the diluted gas is booked as those products —
the concession rung 3 already makes for the burner's own products at every `f`. The outlet's `h` is off by about
`ε/(G+ε)·(h_products − h_air)` (a few per cent of a few per cent); stated, not repaired.

**The perfect gas:** today's `mix`, unchanged (the reduce).

**The equilibrium gas (rung 6, D18): a new solve on the ABSOLUTE balance.** Station 4 is the dissociated equilibrium
mixture, frozen. Re-equilibrating at the mixer outlet changes the species (recombination), so the formation enthalpies
no longer cancel: the balance must carry them, on the burner's own scale B, per mole of air:

  `A_g·H_p(comp_in, T_in) + A_c·H_air(T_c) = (A_g + A_c)·H_p(comp_eq(f_out, T, p), T)`

(`H_p` = `h_products_abs_b`, `H_air` = `h_air_abs_b`, `A_g`, `A_c` the moles of air in the gas and the coolant), solved
for `T` — a one-dimensional root with the composition re-solved at every trial, the burner's own pattern with `T` in
place of `f`. `p` is the mixer's total pressure (unchanged across it), the burner's convention. The outlet section is
then frozen at `f_out` (`try_freeze(f_out, T_out, p)`) and every property call downstream reads it, as today.
**Implementation hazard:** the frozen-section cache is keyed by `f` alone and asserts a reused gas never sees a second
burn condition at the same `f`, so each point must run on a fresh gas (rung 33's rule) — check in code.

**A consequence D18 brings, to MEASURE and put to the user before § 4: a step at the onset of blade air.** The vane
mixer sits at `Tt4` and `p4`, so as its share → 0 its outlet composition → station 4's: continuous. The BLADE mixer sits
after the rotor's expansion: as its share → 0⁺ it still re-equilibrates the rotor-exit gas (frozen since `Tt4`) at the
lower `Tt44`, so recombination warms it with no air added, while at zero share the mixer is skipped (the reduce). So on
the equilibrium gas the page's thrust and fuel STEP where blade air begins (≈ 1111 K on the Design view, § 7 O8 (c)).
Expected small there (rung 6: equilibrium vs Fork B moved `f` by +0.02 % at 1500 K) and growing with `Tt4`; a frozen
blend (my earlier option) has no step. **MEASURED 2026-12-08** (`docs/plans/scratch-archive/rung112/onset_step.*`, the
page's default design, zero air added; after one third of the turbine's drop / after all of it): `Tt4` 1111 K +0.0009 /
+0.0013 K · 1500 K +0.07 / +0.13 K · 1800 K +0.56 / +1.20 K · 2000 K +1.74 / +3.92 K. At the onset (≈ 1000–1200 K on
any engine) the step is about a thousandth of a kelvin, invisible; above it the warming is D18's physics (recombination
at the mixer), smooth in `Tt4`. **Not put to the user** — no visible step exists. The § 4 bars must not read the
equilibrium gas's cooled point to better than this warming unless they model it. **Under D27 every later row has its
own onset** (1100–1300 K); measured in § 3.4, every one under 0.02 K.

### 3.3 The two-shaft turbine (D42) — one HP stage, `n − 1` LP stages, every row cooled as needed

**Derived 2026-12-08.** § 3.4 is the one-shaft turbine; this is the same stage, repeated, on two shafts. Everything §
3.4 says carries over unless a line below changes it. Estimates are from `scratch-archive/rung112/hand_two_shafts.py`
(output `hand_two_shafts.txt`), the hand route of § 4 re-split onto two shafts: it imports `hand_estimates.py`'s gas,
losses and Gauntner, never the Rust model.

**Which engine.** A design flies two shafts when it has a bypass stream or a fan ratio above 1
(`sandbox_two_shaft::two_shafts`); the page's opening design (fan ratio 1.6, bypass 0) is one. On such a design the
Design view, the Engine view, *Fly it* and the slams all run THIS turbine (D42: the views agree, D38's gate 7 and rung
111's gate 11). A fan-ratio-1 design keeps § 3.4's one-shaft turbine. The rig views (*Controls*, *Size the blades*,
*Cool the turbine*) keep rung 93's engine — one cooled HP stage, LP uncooled (D42's scope).

**The source for the shape.** The Smithsonian's J57-P-4 page (read first-hand, National Air and Space Museum object
A19710059000): "Turbine: Single-stage high pressure and 2-stage low pressure axial". Wikipedia's J57-P-23 and JT3C-7
tables agree ("single-stage HP turbine, 2-stage LP turbine"). **What it sources:** the 1 + 2 layout of a two-spool
turbojet near our pressure ratio (J57-P-23 11.5, Wikipedia). **What it does not:** cooled LP rows — the J57's turbine
was uncooled; cooling the LP rows is D42's (the model's metal rule applied everywhere), not the J57's. The two sources
disagree on the J57's compressor split (NASM 9 HP + 6 LP, Wikipedia 9 LP + 7 HP), so no compressor count is taken from
it.

**The stages (forced by D42).** Stage 1 is the HP turbine: vane 1, rotor 1, blade-1 air after it (rung 91's HP path,
`n = 1` of § 3.4). Stages 2 … `n` are the LP turbine, each § 3.4's stage. So `n ≥ 2` on two shafts: **`n = 1` on a
two-shaft design is refused in words, with the switch on** ("a two-shaft engine has one turbine stage on each shaft at least; set the
turbine stages to 2 or more, or the fan pressure ratio to 1 for one shaft"), with a gate driven by a real page
request; with the switch off the page is today's (gate 6), where the turbine-stage knob does nothing on two shafts.
Rows, flows and the shares' closed form are § 3.4's, unchanged (`V1, B1, V2, B2, …`, `G`, `P`, `Σε`).

**The work — one balance per shaft** (per kg of core face air, `c` = rung 90's customer share as § 3.4):

  HP: `Δh_H·R_1 = P_HPC/η_m,H + (1 − k)·U_H²·ε_b1`
  LP: `Δh_L·Σ_{j≥2} R_j = P_LP/η_m,L + (1 − k)·U_L²·Σ_{j≥2} ε_bj`

- `P_HPC = (h3 − h25) − Σ_taps on HP ε_vj·(h3 − h_tap,j)`; `P_LP = (h25 − h2) + α·(h13 − h2)` — **the LP shaft carries
  the fan's bypass work** (rung 110's balance); no tap sits on the LP compressor (D45), so `P_LP` carries none.
- **Equal work per kg within the LP turbine** — § 3.4's argument per shaft: one LP shaft, one radius, one loading.
  The two shafts' stages do NOT share a work: the HP stage's is the HP compressor's.
- **Blade speeds, each shaft its own (D23/D24 per shaft):** at design `U_H,d² = Δh_H,d/ψ`, `U_L,d² = Δh_L,d/ψ`; off
  design `U_H = U_H,d·ν_H`, `U_L = U_L,d·ν_L` (§ 3.4's "the shaft's, not the loading's", per shaft; rungs 110/111
  carry both speeds). Each line is § 3.4's linear balance, solved in closed form at a trial share set; each has the
  bracket of gate 3 (asserted).
- **Each shaft's spin-up sits outside its own `η_m`** (§ 3.4's choice, per shaft; `η_m,H = η_m,L` = the page's `η_m`,
  as `split_rung109` builds them).

**The efficiencies — one rule for both views (CHOSEN, with reason; § 3.4's one-shaft rule re-converts `η_t` at every
cooled point instead, a different rule that was available here too).** The two-shaft hardware carries `η_HPT` and `η_LPT`, split from
the page's lumped `η_t` (or `e_t`) by `split_rung109` on their polytropic paths. **With the switch on, that split reads
the UNCOOLED lumped design** — the efficiencies are the blading's, the user's knob divided between the shafts, and the
cooled design cannot be run before it has them; D38 sized the throats on the cooled design, the efficiencies are not
throats. Then:
- the HP rotor expands as ONE block at `η_HPT` (rung 91's path: vane-1 air mixed in before it, blade-1 air after);
- the LP rotors expand at one `e_t,LP`, the exponent that makes ONE LP reference block reproduce `η_LPT`'s pressure
  ratio — inlet after vane 2's mixer, gas `R_2`, work `(n − 1)·Δh_L` (§ 3.4's conversion, on the LP turbine);
- the conversion runs only while some mixer after rotor 2 is active; otherwise the LP turbine is one block at `η_LPT`
  (§ 3.4's dispatch, per turbine).
The Design view of a two-shaft design runs exactly this, so *Fly it* at the design point returns to it (gate 7).
**Zero shares DISPATCH:** the Design view to today's lumped turbine (`build_turbojet`, rung 109's `build_turbofan`),
*Fly it* to today's split engine — bit for bit, counted (gate 5). As shares → 0⁺ the split cooled turbine composes
back to the lumped one only to round-off (`split_rung109` is exact on the tables, not in the last bit): gate 9's
continuity, not a bit-for-bit claim.

**Gauntner's rows:** § 3.4's table, unchanged. Vane 2 (the LP turbine's first vane) sees the gas after blade 1's
mixer, `Tt45 + S`, pattern factor 0.13.

**The taps on two compressors (D29–D36 carried).**
- **The stage counts — rung 85 per spool (carried, not chosen).** Rung 85 already sizes each spool of a two-shaft
  engine on its own duty (`blade_speed::build`, the *Size the blades* view): the LP compressor on `h25 − h2` at face
  `Tt2`, the HP compressor on `h3 − h25` at face `Tt25`, equal work per stage within each. D34's "the page's own count,
  and the drawing agrees" then means: **with the switch on, a two-shaft design's Engine view draws the compressor
  split, `k_L` LP + `k_H` HP stages, and the turbine 1 HP + `n − 1` LP** (the user's cutaway rule); with the switch
  off it draws today's picture (lumped compressor, `TURBINE_STAGES_DRAWN` turbine stages), bit for bit (gate 6). With a bypass stream the LP
  compressor is the fan's core side (`η_root`); the drawn fan keeps its own tip sizing (its count read beside `k_L`,
  any difference stated on the page, not hidden). Hand estimate at the opening design (rung 85's formula re-typed in
  the hand route, checked: it gives the Engine view's real 5 on the one-shaft default): **1 LP + 4 HP stages — the same
  five stages, drawn as two compressors**, with the switch on.
- **The rule (D31) over the HP compressor only (D45):** each later vane (vanes 2 … `n`, all on the LP turbine) takes
  the lowest HP-compressor stage exit whose design pressure is ≥ 1.02 × the vane's inlet total pressure; an
  LP-compressor stage is never named (asserted). So every compressor passes the same core air, and only the HP
  compressor's power drops. (The analysis below, made before D45, ran the rule over both compressors.)
  **Off design a tap keeps its share of ITS OWN compressor's pressure rise** (the NPSS convention, O15, per
  compressor), its temperature by that compressor's polytropic `e_c`. D35's exit-air valve and D37's gap apply to
  every tap, each reading its own margin.
- **Where the rule lands (hand route, 2 358 design cells: two flights × `π_c` 5–40 × `π_f` 1.2–4 × bypass 0–15 × `n`
  2–5 × `Tt4` 1300–2100 K, cells the page would refuse left out):** at the opening design and P7's turbofan (bypass 6,
  `π_f` 1.6, `π_c` 10) on HP stages; at the opening design vane 2 taps HP stage 3 of 4 (524 K) and vane 3 HP stage 2
  of 4 (460 K), against `Tt3` 589 K. **But in 232 of 2 358 cells an LP-compressor stage qualifies** — high fan ratios (2–4), or low `π_c` with high bypass
  and 4–5 turbine stages. **That was O24, settled as D45 (HP stages only).** Taking an LP stage makes the HP compressor pass less air than the LP one (a
  mass split between the compressors, which rung 42's interstage bleed ships on rung 39's matcher, not on rungs
  110/111's flown turbofan); restricting the rule to HP stages costs, on those cells, a median −0.04 % of thrust (worst
  −5.6 %, TSFC up to +5.7 %); every one of them still runs.

**The off-design pins (§ 3.5 (g) carried).** The HP turbine's pins are rung 91's (`π_HPT·√(Tt4/Tt45) = A4·MFP4/(A45·
MFP45)·(G + ε_v1 + ε_b1)/G` with rung 104's law in place of `A45·MFP45`). The core nozzle passes `G·P` per kg of core
air; the bypass stream and its nozzle are untouched.
- **Rung 104's LP law (`W45` from the LP turbine's own expansion; the ellipse, ON by default) — O25.** Vane 2's air
  joins after vane 2's throat (rung 91's rule), so the flow through that throat is `M_1`, and rung 38's choked pin
  (`Pin`) stays exact. But the ellipse, one-row and two-row laws read the WHOLE LP turbine's expansion `pt5/pt45` as if
  one mass passed every row; with air joining between the LP rows it does not.
- **D38 forces the law's design capture onto the cooled design:** `W45` captured at the cooled design's station 45
  (`ṁ·M_1`, `Tt45`, `pt45` after blade 1's mixer).

**What D42 does at the opening design (hand route, 1500 K, cruise, film, `n` 3; the one-shaft `n` 3 bill beside it):**

| | two shafts (opening design) | one shaft (fan ratio 1) |
|---|---|---|
| the HP stage's share of the turbine work | 0.85 | — (three equal stages) |
| blade speed | HP 363 m/s, LP 106 m/s | 226 m/s |
| gas at the rows `V1, B1, V2, B2, V3, B3` (with `S`, B's relative) | 1583, 1436, 1329, 1225, 1302, 1201 K | (§ 3.4's equal drops) |
| air, % of core face air | **6.56** (rows 3.02 / 1.68 / 0.63 / 0.47 / 0.49 / 0.36) | **8.24** (3.02 / 1.68 / 1.34 / 1.07 / 0.74 / 0.58) |
| thrust / TSFC change, charged vs uncooled | −5.4 % / −1.3 % | −6.7 % / −1.7 % |

**In plain words:** the HP stage does most of the work in one wheel, so the gas reaching the LP turbine is already
cool and its two stages need little air. The LP blades turn slowly (106 m/s), because two LP stages share a small job
at the same loading. That is unrealistic hardware — a real engine would use one LP stage for it — but it is what the
stage knob at 3 asks for; it costs almost nothing (the spin-up goes with `U²`). The HP blade air's spin-up is about
1 100 J/kg of core air, against 850 J/kg for the whole one-shaft turbine.

**Reduces and gates this section adds (to § 4.1 and § 5):**
- `n = 1` on two shafts refused in words, before any model call (gate 13's list);
- zero shares ⇒ the lumped Design view and today's split *Fly it*, bit for bit, by dispatch (gate 5);
- *Fly it* returns to the split cooled design (gate 7), the design re-run on *Fly it*'s gas;
- with the switch on, the Engine view draws `k_L + k_H` compressor stages and 1 + `(n − 1)` turbine stages on a
  two-shaft design; with it off, today's drawing bit for bit (gates 6 and 14);
- no tap ever names an LP-compressor stage (D45), asserted at every placement.

### 3.4 The stages, the blade speed and the spin-up

**Rewritten 2026-12-08 per D27 (every stage cooled as needed).** The first version (commit `e9bfe0a`) cooled the
first stage only. What carries over unchanged: equal specific work per stage, the spin-up's two halves, the blade
speed off design from the shaft, the polytropic split, the reduces. Which engines run this `n`-stage turbine, and
which run the two-shaft one-stage HP turbine, is § 3.3's.

**One stage, repeated (D21, D27).** Stage `j` (`j = 1 … n`), in order:
1. **vane row `j`** — its air `ε_vj` joins AFTER the row (rung 91's rule: after the throat, at the row's total
   pressure), so it does no work in that row and works in rotor `j` and every row after: mixer `V_j`;
2. **rotor `j`** — takes the specific work `Δh_s` from the gas passing it;
3. **blade air `ε_bj`** — joins after rotor `j`, carrying its own spin-up: mixer `B_j`.

Flows, per kg of HP-compressor air (rung 91's bookkeeping): the burner gas `M₀ = G`; the gas through rotor `j`
`R_j = M_{j−1} + ε_vj`; the gas leaving stage `j` `M_j = R_j + ε_bj`. The nozzle passes `M_n = G + Σε`, every stream
included: every stream joins downstream of the first vane's throat.

**The stage split — equal specific work, forced.** One shaft turns every stage at one `ω`; a repeating design keeps
one mean radius, so every stage has the same blade speed `U`; D23 gives every stage the same loading `ψ`. So every
stage takes the same work PER KILOGRAM OF THE GAS PASSING IT, `Δh_s = ψU²`. That is work per kg: not temperature
drop (each mixer changes the gas's `cp` and temperature), and not pressure ratio (that follows from the work and the
efficiency).

**Gauntner's rule for every row (rung 93's constants: `S` = 83.33 K safety, `×4/3` endwall, FACTOR, the coolant
`Tt3`).**

| row | the gas it sees | pattern factor | limit | its stream over the gas entering it |
|---|---|---|---|---|
| vane 1 | `Tt4 + S` | 0.30 | vane | `w_V1 = ε_v1/M₀` |
| vane `j ≥ 2` | `T_{j−1} + S` (the stage's inlet gas, absolute frame, no 0.92) | 0.13 | vane | `w_Vj = ε_vj/M_{j−1}` |
| blade `j` | `0.92·T'_j + S` (`T'_j` = the gas AFTER vane `j`'s air has mixed in) | 0.13 | blade | `w_Bj = ε_bj/R_j` |

Rows 1 are rung 93's exactly. For the later rows: Gauntner gives 0.13 to "every other row" (rung 93 anchor G0), and
the 0.92 relative-frame factor is read as applying to every rotor, not only the first (my reading; stated).
**The coolant of the later rows: a TAP partway along the compressor (D29, the user over my `Tt3`); its reach is O15, settled as D30–D34: only the later VANES are tapped, each at the lowest compressor stage exit (rung 85's count, equal work per stage) giving 2 % over its inlet pressure, placed at design and held off design; the later BLADES keep `Tt3`. The march below still writes `Tt3` for every row; vane `j ≥ 2` reads `T_tap,j` there — to fold in with § 3(c)/(d).** The `Tt3` version was D26 extended — a rule I would have been choosing. Its sign:
real engines often feed the later stages from a tap partway along the compressor. That air is colder and costs less
compressor work, so `Tt3` everywhere OVERCHARGES the later rows. They are now more than half the bill: the
`later_rows` probe gave 5.1 % against stage 1's 4.8 % at 1500 K. That figure is a SIZING ESTIMATE (equal temperature
drops, each blade fed the un-mixed stage inlet), never a bar. O15 blocks § 4, not this section.

**The shares at a point — closed form over all `2n` streams (exact).** Order the rows `V1, B1, V2, B2, …` and let
`w_r` be each row's need (Gauntner inverted, `try_need`) over the gas entering it. With `A = 1 + f` and the customer
share `c`, the burner gas is `G = (1 − c − Σε)·A`. Each row's entering gas is
`G·Π_{s<r}(1 + w_s)`, so `ε_r = w_r·G·Π_{s<r}(1 + w_s)`, `Σε = G(P − 1)` with `P = Π_r(1 + w_r)`, and so

  `G = (1 − c)·A / (1 + A(P − 1))`,  `Σε = (1 − c)·A(P − 1) / (1 + A(P − 1))`.

At `n = 1`, `c = 0` the denominator is `1 + A(w_v + w_b + w_v·w_b)` = `shares_for`'s `det`, and the two shares are
`shares_for`'s. **Gate:** the general form reproduces `shares_for` at `n = 1` to round-off. `shares_for` drops `c`,
while `of_shares` (the transient reading) carries it. The one-shaft engines have no customer bleed (`c = 0`); the
two-shaft HP turbine carries rung 90's `c`, as `of_shares` does. Only the NEEDS are iterated: they hang on the row
temperatures, which hang on the shares. That is rung 93's Picard fixed point (`MAX_PASSES`, `SHARE_TOL`, its pass
count reported), widened from two streams to `2n`. `check_shares` widens to every stream (each `< SHARE_MAX`) and the
total (`c + Σε < TOTAL_MAX`), refused in words. D15 applies this at every point and every slam instant. D20's
fixed-at-design mode freezes all `2n` shares at the design's, and all `2n` metal temperatures become readings.

**The blade speed and the spin-up (D22–D25) — one linear balance.** Rotor `j` brings its blade air from the angular
momentum it arrives with to the blade's: per kg, `U²(1 − k)` (Euler; `k` = D25's share saved). That power comes off
the shaft, and the SAME energy enters that blade air before mixer `B_j`. Both halves are charged, so the engine's
energy balance and each mixer's assertion close. The shaft balance (the compressor's power `P_c`, rung 2's `η_m`):

  `Δh_s·Σ_j R_j = P_c/η_m + (1 − k)·U²·Σ_j ε_bj`

At design `U² = Δh_s/ψ`, so `Δh_s = (P_c/η_m) / [Σ_j R_j − (1 − k)·Σ_j ε_bj/ψ]`. That is a closed form at each trial
share set, with no new loop. The bracket is positive on every knob: `ψ ≥ 1`, `k ≥ 0`, and `Σ_j R_j ≥ G > Σε` under
`TOTAL_MAX` = 0.5. It is stated as an assertion. **Two shafts (D24):** the HP turbine is ONE stage (`n = 1`), so the
same line applies with `P_c` the HP compressor's; the LP turbine's law is unchanged (its inlet runs hotter by the
spin-up energy, and it stays uncooled — rung 93's concession, D27). `Δh_s` always comes from the run itself, never a
hand estimate.
**The spin-up sits OUTSIDE `η_m`** (a choice, written down): the rotor does it aerodynamically, so it adds to the
turbine's load beside `P_c/η_m`, not inside it.

**Off design the blade speed is the SHAFT'S, not the loading's (forced).** The loading sets the blade speed ONCE, at
the design point: `U_d² = Δh_s,d/ψ`. After that the blades are hardware, so `U = U_d·N/N_d` and the loading is an
OUTPUT: `Δh_s = (P_c/η_m + (1 − k)·U²·Σ_j ε_bj) / Σ_j R_j`. Every flown path carries its shaft speed: the one-shaft
*Fly it* and slams run rung 34's `SpoolTransient` (speed `ν = N/N_d`), and the two-shaft paths carry their HP speed.
The design point (Design, Engine, Burner views) is `ν = 1`. Holding the loading fixed off design would make the
blade speed follow the work instead of the shaft, which is wrong in both D15's and D20's modes.

**The temperatures — the march** (`T₀ = Tt4`, `f₀ = f`; `T_n = Tt5`; each mixer's outlet fuel ratio is the fuel over
all the air in its outlet flow):

  `V_j`: `M_{j−1}·h_t(T_{j−1}, f_{j−1}) + ε_vj·h_c(Tt3) = R_j·h_t(T'_j, f'_j)`
  rotor `j`: `h_t(T''_j, f'_j) = h_t(T'_j, f'_j) − Δh_s`
  `B_j`: `R_j·h_t(T''_j, f'_j) + ε_bj·[h_c(Tt3) + (1 − k)U²] = M_j·h_t(T_j, f_j)`

`V_1` is rung 91's mixer 1 (station 41). On the equilibrium gas every mixer is § 3.1's absolute solve, with the
spin-up on the coolant's side at `B_j`. That makes up to `2n` one-dimensional roots per pass, each on a fresh gas
(§ 3.1's cache hazard, now at `2n` outlet fuel ratios).

**Every row has its own onset — MEASURED 2026-12-08** (`scratch-archive/rung112/onset_stages.*`: § 3.1's zero-air
re-equilibration at one third, two thirds and all of the turbine's temperature drop, the page's default design). The
later rows' air begins at about 1100–1200 K (vane 2, at the one-third place), about 1200 K (blade 2, two thirds),
about 1250 K (vane 3, two thirds) and about 1300 K (blade 3, after all); onsets read from `later_rows.txt`. The
steps there are 0.003, 0.005, 0.009 and 0.018 K; every one is under 0.02 K at every place up to 1350 K. So § 3.1's
"no visible step" holds at every onset, not only blade 1's. The places come from equal temperature drops (sizing
only); the steps grow smoothly with `Tt4` and the place, so a real place nearby changes nothing.

**The pressures — the efficiency as POLYTROPIC, forced by continuity.** Turbine parts each at the page's isentropic
`η_t` do NOT compose to the single block at `η_t` (the reheat factor): the page would step where each stream begins.
A polytropic efficiency composes exactly on one frozen gas (the expansion is an integral of `cp/T`), so:
- the page's `e_t` is used as is;
- when the page gives `η_t`, the point's `e_t` is the one that makes ONE REFERENCE BLOCK reproduce `η_t`'s pressure
  ratio. The block: inlet station 41 (`T'_1`, `p41`, `f'_1`) on the gas `R_1`, total specific work `n·Δh_s` on that
  gas, `η_t` giving its ratio, and `e_t` the polytropic exponent with the same ratio over the same work;
- every rotor `j` then expands at that `e_t`, on its own gas, from its own inlet (`T'_j`, `p'_j`);
- the mixers hold total pressure (rung 91), so the interstage pressures are the chain of rotor ratios, and they are
  the pressures D18's re-equilibration needs at each mixer.

**The split follows the ACTIVE mixers (the dispatch).** A mixer at zero share is skipped, and the rotors with no
active mixer between them expand as ONE block. With every share zero the turbine is today's one block at `η_t`, bit
for bit. With only vane 1 active it is rung 91's vane-only path (one block from 41 at `η_t`). The `e_t` conversion
runs only when some mixer after rotor 1 is active, and as those shares → 0 the parts compose back to the reference
block: continuous to the root's tolerance. It runs at EVERY such point: today's off-design turbine holds `η_t`, so a
conversion made once at design would step at the onset. That is one more one-dimensional root per pass. **`n = 1`**
places blade 1's mixer after the whole turbine: no split, rung 91's rule (blade air does no work), and the spin-up
still charged unless `k = 1`.

**The reduces it adds (to § 5):**
- `k = 1` ⇒ no spin-up (no debit, nothing added);
- `n = 1` and `k = 1` ⇒ rung 91's one-block rule;
- every share zero ⇒ the uncooled path, bit for bit, dispatched;
- **only vane 1 active ⇒ rung 91's vane-only path**, a gate on a PARTLY cooled state (per-mixer dispatch);
- the general share form at `n = 1` ⇒ `shares_for`;
- the switch off ⇒ today's page.

**The bill this design brings (each stated now, measured or derived later):**
- **The off-design pins:** DERIVED in § 3.5 (more than the one factor this line first named: the throats' sizing,
  both nozzle branches, the face-air relation, the closure's order, the vane law, the other engines).
- **The cost per pass:** up to `2n` mixers (each a one-dimensional root on the equilibrium gas) plus the `e_t` root,
  inside every matcher iteration and every slam instant, times the fixed point's passes. O9(v)'s per-instant cost
  scales with all of that; measure it on the first march built, before any bar relies on it.
- **The page (§ 6):** `2n` shares and `2n` metal temperatures as readings, and the Engine view draws `2n` streams
  (user rule, memory `engine-changes-reach-cutaway`).

### 3.5 The off-design pins (the bill's "§ 3(c)")

**Derived 2026-12-08.** Every off-design solver on the page takes the engine's air from the first vane's throat `A4`
and makes a LATER throat pass the same gas. Cooling air joins after `A4` (rung 91's rule), so every such equality
gains a mass ratio. The places, each with its cooled form, are listed below. Notation per kg of compressor FACE air on
one shaft, where `c = 0`: the burner gas is `G = (1 − Σε)(1 + f)`; the nozzle gas is `M_n = G + Σε = G·P` (§ 3.4's
closed form, `P = Π_r(1 + w_r)`); the nozzle gas's fuel ratio is `f_n = (1 − Σε)·f` (all the face air is back in it).
The page's one-shaft off-design paths all run through rung 34's `SpoolTransient` (`fly_solver`, `sandbox.rs:1384`).
**But a DEFAULT *Fly it* request is not one-shaft:** since rung 111, a design with a fan ratio above 1 (the page's
opening design has 1.6 at bypass 0) flies TWO shafts (`sandbox_two_shaft::two_shafts`), and one shaft needs the fan
ratio set to 1 (`FlySettings::one_shaft`). Such a design cools one HP stage plus `n − 1` LP stages (D42).
No page view calls rung 31's bare `match_point` on one shaft (grep), so the bare matcher gets no cooled form.

**(a) Where the throats are sized — a DECISION (O18), not a derivation.** Today `OffDesignMatcher::with_hooks`
(`matcher.rs:364–385`) captures `A4` and `A8` from the UNCOOLED design run, with `ṁ(1 + f)` through both. With the
switch on, the Design view is the cooled point (D8, D14). If the throats stay uncooled, *Fly it* at the design flight
and throttle does not return to the Design view's numbers. The rung-110 rule exists to forbid exactly that (user,
2026-11-20, `matcher.rs:377`: "the engine flown at its own design point would not return to it"). Rungs 91/93 size
uncooled and call it a concession, and the *Cool the turbine* view's fixed engine (framing B) is built on it.
**Proposed:** with the switch on, `A4` is sized on the cooled design's burner gas, `A4 = ṁ_d·G_d·√Tt4/(pt4·MFP*(Tt4, f))`,
and `A8` on its nozzle gas, `A8 = ṁ_d·M_n,d·√Tt9/(pt9·MFP*(Tt9, f_n,d))`. An unchoked design takes its `A8` at its
actual exit (rung 110's rule, on `M_n,d`). Both of D20's modes fly the same throats (one design point). The *Cool the
turbine* view keeps its own sizing (§ 3(d)'s business). **What it costs:** D15's row says "a cold point is today's
uncooled point". Under this sizing that is no longer true. A point cold enough to need no air runs today's uncooled
EQUATIONS, but on the cooled design's THROATS, so it is today's point only when the design itself needs no air (design
`Tt4` below ≈ 997 K, § 7 O8 (c)). § 5's reduce is then restated: switch off ⇒ today's page; switch on, every share
zero AT DESIGN ⇒ today's throats, and then a cold point is today's.
**Gates it brings:** flown at its design flight and throttle, the cooled engine returns to the cooled design (`π_c`,
`ṁ`, thrust, every share) to the solver's tolerance, on one gas. *Fly it* re-runs the design on its own gas, and that
re-run is what it is compared against. With the switch off, the captured `A4`, `A8` and every flown number are bit for
bit today's.

**(b) The choked pin, rung 31's (★).** Through `A4` passes `ṁ·G`, through `A8` passes `ṁ·M_n`, so

  `(pt5/pt4)·√(Tt4/Tt5) = A4·MFP*(Tt4, f) / (A8·π_n·MFP*(Tt5, f_n)) · P`  (★c)

with `Tt5`, `pt5` the last mixer's outlet (§ 3.4's march) and `MFP*` on that mixer's outlet gas. On the equilibrium gas
that gas is re-equilibrated there and then frozen (D18). On the thermally perfect gas it is the fixed products (rung 3's
concession, § 3.1). At `P = 1`, `f_n = f` it is (★) exactly. `pt5/pt4` and `Tt5` are no longer one isentropic block:
both come out of the march at given shares, `Tt4` and blade speed `U`. One unknown remains, the stage work `Δh_s`.
**The search variable stays the overall ratio `y = pt5/pt4`.** The existing searches keep their range (0.05–0.9995),
their marches and their measured walls. `Δh_s(y)` is an inner root on the march, monotone (more work, lower `y`), and
`e_t`'s conversion (§ 3.4) is nested inside it. Whether to flatten that nesting is a cost question, measured on the
first build. The bracket is asserted, never assumed. **Bounds rung 31 a second time:** "`τ_t` constant on the perfect
gas" fails whenever a share moves. Under D15 shares move at every point; under D20 the coolant's temperature (`Tt3`, the
taps) still moves the mixers. Rung 91 found the same on two shafts.

**(c) Below choke, rung 33's (★★).** The residual becomes `ṁ·M_n − A8·ρ9·V9` (rung 33's `ṁ·(1+f)` was the same gas),
at `p9 = p0` on the nozzle gas at `f_n`, with `ṁ` fixed by the closure (d). Rung 33's dispatch reads the COOLED station
9 (`p9 > p0 + 1e−6` on the cooled exit). The marches of `try_turbine_subsonic` (`spool.rs:766`) keep `y` as their
variable, as in (b).

**(d) The face air in rung 34's closure — easy to miss.** `eval_m` (`spool.rs:636`) takes `ṁ_air = ṁ4/(1 + f)`. The
vane choke now fixes the BURNER gas, so `ṁ_face = ṁ4/G`, `G = (1 − Σε)(1 + f)`. The tapped vane air (D29–D35) leaves
partway along the compressor, but it entered at the face. The mass relation is therefore unchanged, and only the
compressor POWER changes: `ṁ·[Δh_c − Σ_taps ε_vj·(h3 − h_tap,j)]`, where a tap switched to exit air (D35) drops its
term. The map reads the face's corrected flow, unchanged. The rear stages' unloading by the extraction is not
modelled: the map stays the whole machine at its face (NPSS's convention, O15). That is a concession, stated. The burner
solve is per kg of burner air, so `try_solve_f(Tt3, pt4, Tt4)` is unchanged in form.

**(e) The closure stops being independent of the turbine — the structural consequence.** Rung 34's closure at a speed
(`try_close_compressor`, `spool.rs:643`: "branch-INDEPENDENT … closes `m` without knowing the expansion") needs only
the face, the map and the vane choke. Under D15 it needs `G`, hence `Σε`, hence every row's need. Vane 1's need reads
`Tt4` and `Tt3`, both known at a closure trial. Blade 1 and every later row read the march: on the choked branch the
march needs only (★c), but below choke it needs the nozzle and so the absolute `ṁ`. **Order chosen: the shares are
WRAPPED AROUND the closure at a given speed** (rung 93's framing-B order, one level down). Each pass runs:
1. hold the shares;
2. close `m` (turbine-free at fixed `G`, exactly today's closure with (d));
3. solve the turbine by (★c) or (★★c);
4. read the row temperatures, the taps from this closure's `π_c` and the valve (D35, D37);
5. compute Gauntner's needs and the closed-form shares;
6. repeat until `SHARE_TOL`.

That unit, "a closure at a speed and `Tt4` (or fuel)", is what the steady speed search calls and what every slam
instant calls; rung 35's fuel closure (`try_close_compressor_fuel`) is wrapped the same way. **Why around, not inside
the root on `m`:** inside, each trial's residual would carry a fixed point's leftover. The root would then search a
residual with noise in it, the trap of rungs 83–84. Around it, the root's residual is exact at fixed shares. Every
pass starts from zero shares (rung 93's start). A point therefore never depends on what ran before (rung 105's
"cleared at every instant" rule). Warm starts are an optimisation, allowed only once a gate shows the result
start-independent to tolerance. "Branch-independent" now holds within a pass, and the closure's doc comment must say
so. **The cost, in concrete form (O9 (v)):** a fixed point (rung 93: 8–40 passes on the fixed engine) around a root
on `m`, a root on `y` and a root on `Δh_s` with `e_t` inside, `2n` mixers per march, inside every speed trial and every
time step. Measured on the first march built, before any bar relies on it. D20's fixed-at-design mode has no fixed
point: shares frozen, one pass, metals read. Only the valve state (D35/D37) still decides the coolant.

**(f) Rung 105's vane law (a knob, off by default) — a precedent carried over (O19).** The law gives `A4`'s flow from
the turbine's expansion through a vane row and a rotor row in series. Vane-1 air enters BETWEEN those rows. **On two
shafts this already ships:** `cooled_a4_trial` (`turbine_cooling.rs:348–376`) reads the law at the HP turbine's own
expansion on the station-4 gas, `a4_at(wg, π_HPT, Tt4, f, η_HPT)`. The vane air in the rotor row is not seen by the
law, and a cooled turbine never takes the law's shortcut (rung 105 spec § 1). On one shaft, today's law reads the whole
turbine's expansion as one "stage" (`a4_flow`, `spool.rs:530`). Carried over unchanged: the law reads `y` on the burner
gas. Its inner root ("the nozzle passes this trial's gas") becomes "passes `ṁ4·P`" through the march, with no shortcut
while any share is active. The alternative is to refuse the combination in words.

**(g) The other engines (D13, D16), one line each.**
- **Afterburner (rung 102).** Its device `π_t·π_AB·√(Tt4/Tt7) = A4·MFP4·(1+f7)/((1+f5)·A8·π_n·MFP7)`: the mass ratio
  `(1+f7)/(1+f5)` becomes `M7/G`, where `M7 = M_n` plus the afterburner's fuel per kg of face air. The afterburner's
  fuel solve runs on the diluted gas at `f_n` (more oxygen per kg). Unchoked: `ṁ·M7 = A8·ρ9·V9`. Its *match* sizing
  applies the same rule to `M7`. Unlit, it is (★c) with the throat `A8·π_fh`. The dry throat is the cooled design's (O18).
- **Flown turbofan (rungs 110/111) and the two-shaft rigs (*Controls*, *Size the blades*).** The HP turbine is one stage
  (D21, D24), so its pins are rung 91's as written: `π_HPT·√(Tt4/Tt45) = A4·MFP4/(A45·MFP45)·(G+ε)/G`, and rung 104's
  LP step with `A45·MFP(Tt45)` replaced by the law's `W45` (`try_cooled_pair`, `turbine_cooling.rs:247`). The core
  nozzle passes `G·P` per kg of HP-compressor air; the bypass stream and its nozzle are untouched. Cited, not
  re-derived. What is new there: the real gases (D9/D18; rung 91's code is perfect-gas only), the re-set shares (D15),
  the HP blade air's spin-up at `U_H = U_H,d·ν_H` (D24), the throats per O18, and the fan (rung 91's matcher refuses
  it today, `turbine_cooling.rs:733`). The LP turbine stays uncooled (D27).
- **The spin-up moves no pin directly.** The pins are mass statements. It enters the shaft balance (§ 3.4) and heats
  the blade air before each `B_j`, which moves `Tt5` and so `MFP*(Tt5)` through the march, and that is already in (★c).

**Reduces this section adds (to § 5):** `P = 1` ⇒ (★c) = (★), (★★c) = (★★), `ṁ_face = ṁ4/(1+f)` — each by DISPATCH
to the old body when every share is zero, counted, not by trusting the arithmetic. The switch off ⇒ the captured
throats bit for bit. The return-to-design gate of (a).

### 3.6 The existing cooling and metal knobs (the bill's "§ 3(d)")

**Mapped 2026-12-08.** Four rungs already put cooling or metal knobs on the page, all on the two-shaft perfect-gas rig
(rig A: `π_LPC` 3 × `π_HPC` 6, design 1500 K, 250 K / 50 kPa / Mach 0.85): rung 91's shares, rung 93's metal (a
readout on *Controls* and the *Cool the turbine* view), rung 94's cap ("stop the burner at the metal limit") and rung
95's governed metal leg. D16 and D28 reach all of them. Below, each knob in the three states the page can be in:
charge **off** (D14), charge **on, re-set** (D15, the default), and charge **on, fixed at design** (D20).

***Controls*** (`sandbox_controls.rs`; the knobs at `:275–297`):

| knob | off | on, re-set | on, fixed at design |
|---|---|---|---|
| `cool_vane` / `cool_blade` (rung 91, default 0) | today's | **superseded** (D41): greyed, with a note; the shares come from the metal | **superseded** (D41): the design's limited shares, frozen |
| `metal_on` + technology / year / life (rung 93, off) | today's: a reading | the three knobs SET the limit the shares hold; the metal is shown and sits at its limits | the three knobs size the design's shares; the metal is a reading and can exceed its limit |
| `hold_cap` (rung 94) | today's (already refused in words without cooling) | **refused in words, never evaluated** (trap 1 below) | live, as rung 94 |
| the governed metal leg (rung 95: `govern` + `hold_cap`) | today's | **refused in words, never evaluated** | live, as rung 95 |
| `ψ`, `k` (D23, D25: new on this view) | absent (no spin-up: today's) | live | live |
| the rig's throats | today's (sized uncooled) | D38: sized on the cooled 1500 K design | D38 |

**Trap 1 — a limit on a quantity another loop already holds AT the limit.** In re-set mode the shares hold both metals
exactly at their limits at every point and every instant. Rung 94's cap would bisect toward a limit the metal already
sits on. Rung 95's min-select would see a residual of zero at every instant. Whether either one "fires" would then be
decided by solver tolerance, the trap of rungs 60 and 83–84. **Rule:** in re-set mode both are refused in words, as rung
94 already refuses its cap without cooling ("the cooling air holds the metal at its limit, so the metal cannot stop
the burner; switch the cooling air to *fixed at design*"). **Gate:** the refusal returns before any model call (a
counter reads zero). In fixed mode both stay live: there the metal is a reading that can reach its limit, the thing
they were built to stop.

**Trap 2 — saved settings.** `from_json` keeps the default for any missing key, and the switch defaults ON (D14). So an
old saved request carrying `cool_vane = 0.05` arrives charged, and the page needs a stated rule for which one wins
(O21). Requests in this bill: `browser.mjs:536–577` (the cooling and metal checks, run with explicit shares) and `:860`;
experiment 19 (`docs/sandbox/EXPERIMENTS.md:282`, which ends "go back to *Controls*, give the vanes and blades cooling
air").

**The slam under re-set (a § 4 measurement, not a § 3 claim).** Rung 93 recorded that the *Controls* fuel slam's `Tt4`
overshoots by 230–580 K. Under D15 that overshoot is held by air at every instant, so the peak's shares must be read
against `SHARE_MAX` (0.25 a row) and `TOTAL_MAX` (0.5). A refusal there would end the page's default slam.

***Cool the turbine*** (`sandbox_cooling.rs`; rung 93's view): it already charges cooling, so it has **no charge
switch**. Its "bare" columns (the same engine uncooled at the same `Tt4`) play the part of "off".

| part | under rung 112 |
|---|---|
| *Fixed* framing ("this engine, run hotter": the *Controls* engine) | its throats: **D40** — a sizing switch, cooled at design (the *Controls* engine, D38) by default, or uncooled as rung 93 |
| *Fixed*, the limited shares at each `Tt4` (`FixedEngine::try_limited`) | IS D15 on fixed throats; unchanged in form, plus the spin-up |
| *Fresh* framing (`try_limited_design`) | IS § 3.4 at `n = 1` on two shafts (the HP turbine one stage) plus the spin-up: a cooled design at each `Tt4`, sized on itself (D38's rule, trivially) |
| the knob form (your shares → the hottest `Tt4` the metal allows) | IS D20's frozen mode with YOUR shares in place of the design's; plus the spin-up |
| the bare columns | on the framing's own throats: *Fixed* on O20's, *Fresh* the uncooled design at that `Tt4` (unchanged) |
| technology / year / life | its own, unchanged |
| `ψ`, `k` | **new on this view**, forced by D28 (the spin-up is charged here) and D23/D25 (they are knobs) |
| gas | the perfect gas only, as today (the rig has no gas knob; D9's real gases are not offered here, stated) |

**Reduce:** `k = 1` (`ψ` is then inert: on two shafts the HP blade air joins after the whole HP turbine, so blade speed
enters only through the spin-up) with rung 93's sizing ⇒ rung 93's view, bit for bit (a gate). Rung 93's own tests
and oracles never call the page and do not move (D28).

**Trap 3 — rung 93's headline may belong to the uncooled sizing.** Rung 93: "the fixed engine and a fresh design
TRADE PLACES … the crossing rises as the technology worsens" (1624 / 1672 / 1875 K, none to 2200 K for convection).
Its fixed engine was sized UNCOOLED at 1500 K. With the throats sized on the cooled 1500 K design, *Fixed* and *Fresh*
are the same engine at 1500 K by construction, so B − A = 0 there. **The stake, read from rung 93's archive**
(`scratch-archive/rung93/score.txt`, the flat map, total share of HP-compressor air at 1500 K, fixed vs fresh):
convection 0.0962 vs 0.1044, coated 0.0762 vs 0.0815, film 0.0539 vs 0.0567, transpiration 0.0442 vs 0.0461. The
uncooled sizing makes the fixed engine need 0.2–0.8 percentage points LESS air at the design temperature. Where the
crossings go under cooled sizing is **not claimed here**. It is registered in § 4 as a prediction with a bar, one per
technology. Page prose that quotes them: the plain note `docs/notes/90-94-loads.md:133` (rung 93's own finding, which
stays true on rung 93's sizing) and experiment 19's table (its numbers come from the knob form on the *Fixed* engine,
so they move with O20 and with the spin-up).

***Size the blades*** gains the switch (D16) and has no cooling or metal knob to map. (Built with the metal's three knobs: § 17.)

## 4. PREDICTIONS — written 2026-12-08, before any rung-112 code; bars FROZEN here

**Where the estimates come from.** One independent route, never the shipped code: `scratch-archive/rung112/
hand_estimates.py` (output `hand_estimates.txt` beside it). It is a closed-form, two-gas, perfect-gas turbojet written
from § 3.4/§ 3.5's equations and Gauntner's published correlation (rung 93 spec § 1). It never calls the Rust model
and never reads the earlier probes (`later_rows`, `onset_*`, `tap_*`, `cost_probe`). Its approximations are listed in
its header: a fixed `cp` pair, 43 MJ/kg fuel, every mixer outlet booked as hot gas, one polytropic `e_t` taken from the
uncooled block, and five equal compressor stages. The estimates size the bars. None of them is a bar.
**Rung 93's warning applies** (its § 4): borrowed perfect-gas slopes overstated its M5 by 1.5–3×. So every magnitude
window below is a factor 2–3 wide, and the content sits in the SIGNS.

**Scoring rules (rung 111's).**
- A refused point is recorded and scores as a MISS of every claim that needed it, **except D37's designed refusal**
  (the valve at its switch point, no steady balance): those points are what P8 (b) measures.
- **Every cell below was RUN TODAY, uncooled, on the page's own entry points (`sandbox::run`, `sandbox::fly`)**
  before the bars were frozen: 293 cells, all run except Fork B at 2100 K, which the page already refuses in words
  (the burner cannot reach that temperature on that gas). Those six cells are left out of P1.
- Thresholds are fixed here. A count is frozen at the first run and never re-thresholded.
- A claim with no scoring cell is VACUOUS and is asserted as such (the guards at the end).
- The equilibrium gas's cooled point is never read finer than D18's recombination warming (≈ 0.13 K at 1500 K,
  3.9 K at 2000 K, § 3.1). A cross-gas comparison on the thermally perfect gas is never read finer than rung 3's
  mixer concession (§ 3.1).
- **Every grid names its engine.** The one-shaft engine is reached with the fan ratio set to 1 (the Design view
  then runs `build_turbojet`, *Fly it* rung 34's spool). The page's opening design (fan ratio 1.6, bypass 0) flies
  two shafts (D42's split turbine, § 3.3), so no claim but P7 and P9 (the rig) uses it.
- **What a HIT cannot prove.** The hand route is independent of the code, but not of § 3's modelling choices (equal
  work per stage, the 0.92 factor on every rotor, Gauntner's correlation on every row, the tap rule). A HIT says the
  code agrees with the derivation, not that the derivation is right.
- Knobs not named take the page defaults: film cooling, 1985 metals, 10 000 h, `n` 3, `ψ` 2, `k` 0.5, taps on,
  re-set (D15), the design flight (250 K / 50 kPa / Mach 0.85), `π_c` 10, `Tt4` 1500 K, the equilibrium gas on the
  Design view, the thermally perfect gas on *Fly it*.

### 4.1 Gates — § 3's promises collected (pass/fail identities, never scored)

1. **C1:** the reacting gas's air is the cold air, ≤ 1e−12 relative over 200–2400 K (§ 3.1).
2. **The share form:** the general `2n` form reproduces `shares_for` at `n` = 1, `c` = 0, to round-off (§ 3.4).
3. **The spin-up bracket** `Σ_j R_j − (1 − k)·Σ_j ε_bj/ψ > 0` is asserted at every evaluation (§ 3.4).
4. **Every mixer's energy balance closes** (asserted). The spin-up's enthalpy is booked on the coolant's side at `B_j`.
5. **Dispatch counters:**
   - every share zero ⇒ the uncooled body;
   - only vane 1 active ⇒ rung 91's vane-only path;
   - a mixer at zero share is skipped.
   Each is counted. § 3.5's reduces hold by DISPATCH, not by trusting the arithmetic.
6. **Reduces:**
   - `k` = 1 ⇒ no spin-up (no debit, nothing added), bit for bit;
   - `n` = 1 and `k` = 1 ⇒ rung 91's one-block rule;
   - the switch off ⇒ today's page at every knob: the captured throats and every flown number, bit for bit (D14, § 5);
   - `k` = 1 with the uncooled sizing on *Cool the turbine* ⇒ rung 93's view, bit for bit (D40);
   - `P` = 1 ⇒ (★), (★★) and `ṁ_face = ṁ4/(1+f)`, by dispatch.
7. **Return to design (D38).** *Fly it* at the design flight and throttle returns the cooled design (`π_c`, `ṁ`, thrust,
   every share) to the solver's tolerance. It is compared against the design RE-RUN on *Fly it*'s own gas (thermally
   perfect), not against the Design view's equilibrium run.
8. **A cold point is today's point** — checked ONLY on designs that need no air (design `Tt4` below ≈ 997 K; D15 as
   restated by D38). There, every flown point below the onset is today's, bit for bit.
9. **Continuity at every onset.** A share → 0⁺ lands on the zero-share point to the root's tolerance (perfect gas), or
   to D18's warming (equilibrium).
10. **Trap 1 (§ 3.6).** In re-set mode, rung 94's cap and rung 95's metal leg refuse before any model call (a counter
    reads zero). In fixed mode they stay live.
11. **Start-independence before any warm start (§ 3.5 (e)).** The same point from a zero start and from a warm start
    agrees to the share tolerance.
12. **The re-set metal sits at its limit** (Gauntner round-trip, every row). This is construction and is never scored.
13. **Refusals in words**, each driven by a real request: a share past `SHARE_MAX`, a total past `TOTAL_MAX`, a limit
    at or below the coolant, and D37's no-balance zone.
14. **The page:** native ⇄ page replies are equal, and with the switch on the Engine view draws the `2n` streams, the
    taps and (two shafts, § 3.3) the split compressor and turbine; with it off, today's drawing.

### 4.2 The predictions (scored HIT/MISS)

| | claim | cells |
|---|---|---|
| P1 | **Dry, the charge costs thrust but SAVES fuel per thrust.** This is rung 93's M5 carried to the one-shaft, three-stage, real-gas engine, now with the spin-up and the taps. On the Design view, TSFC charged sits below TSFC uncooled by ≥ 0.1 % relative at every cell. At the default cell, thrust falls by 3.3–13 % and TSFC falls by 0.6–5 % one shaft (fan ratio 1): 5 gases × `π_c` {5, 10, 20} × `Tt4` {1300, 1500, 1800, 2100} × {cruise, standing}, less Fork B at 2100 K = 114 |
| P2 | **More turbine stages make the cooling DEARER.** Each stage added (`n` 1 → 5) lowers the charged thrust over the uncooled thrust at the same `n`, strictly, by ≥ 1e−4 per step. The rows that newly need air outweigh the work that air does. D21's "1 stage = no work, the upper bound on cooling's cost" held only for the superseded first-stage-only cooling | Design view, one shaft × {equilibrium, thermally perfect} × `Tt4` {1500, 1800} × 4 steps = 16 (the stage knob must reach 5) |
| P3 | **The spin-up is a small bill.** Thrust rises strictly with `k` over (0, 0.5, 1). At the default, `k` 0.5 → 1 gains 0.03–0.25 % of thrust | Design view, one shaft, 2 gases × `ψ` {1, 2} × 2 steps = 8, + 1 magnitude |
| P4 | **Re-set against fixed at design: the sign flips at the design throttle.** Flown at the design flight, the re-set thrust is ABOVE the fixed engine's below the design throttle and BELOW it above. TSFC goes the opposite way (P1's sign). In fixed mode the hottest row's metal exceeds its limit at every throttle above design by 40–160 K per 100 K over design. At 1600 K, re-set minus fixed thrust is −1 % to −5 % | *Fly it* on ONE shaft (fan ratio 1, thermally perfect, the design flight), throttle `Tt4` {1200, 1300, 1400, 1600, 1700, 1800}: 6 × 2 signs + 3 metal + 1 magnitude |
| P5 | **Rung 93's crossings belong to its uncooled sizing.** On *Cool the turbine* with D40's default (cooled) sizing, *Fixed* and *Fresh* are one engine at 1500 K (a gate), so every technology's B − A passes through zero AT the design temperature (rung 93: 1624 / 1672 / 1875 K, none for convection up to 2200 K). The content is the DIRECTION, which differs by technology: (a) film and transpiration: B − A < 0 at 1300 and 1400 K, and > 0 at 1600 … 2200 K by 100; (b) **convection the other way round, locally:** B − A > 0 at 1400 K and < 0 at 1600 K (nothing claimed further out); (c) coated: no sign claimed (its local slope is flat), reported only. Each scored \|B − A\| ≥ 1e−5 of HP air. (d) On rung 93's uncooled sizing with `k` 0.5, every crossing sits within 25 K of rung 93's, and convection still has none up to 2200 K: the spin-up alone does not move them | flat map: (a) 2 × 9 = 18; (b) 2; (d) 4 |
| P6 | **Lit, the sign flips: the charge RAISES the fuel bill.** With the afterburner lit, TSFC charged sits ABOVE TSFC uncooled at every cell. The lit thrust lost is under half the dry thrust lost at the same core | Design view with the afterburner, one shaft, {equilibrium, thermally perfect} × `Tt4` {1300, 1500, 1800} × `Tt7` {1900, 2000, 2200} = 18 × 2 parts |
| P7 | **RE-ESTIMATED on D42's split turbine (§ 3.3); bars FROZEN 2026-12-08 after D44/D45** (no P7 cell taps an LP stage on the hand route, and all are design points, so neither decision moved them). Design view, two shafts, `π_c` 10, `n` 3. **(a) A fan can flip P1's sign at low temperature.** On the turbofan `α` 6, `π_f` 1.6 (rung 110's grid), TSFC charged sits ABOVE uncooled at 1200 K and BELOW at 1800 K, with the sign change between 1250 and 1650 K (probed by 50 K). At 1500 K the fan's TSFC saving is smaller than the opening design's (`α` 0, `π_f` 1.6, same core, two shafts). **(b) The opening design, the engine every visitor sees:** TSFC charged below uncooled by ≥ 0.1 % at 1300, 1500 and 1800 K; at 1500 K thrust falls by 2.1–13 %; and its total cooling air is BELOW the one-shaft design's (fan ratio 1, same `π_c`, `Tt4`, `n`) — the split turbine is the cheaper one to cool | {equilibrium, thermally perfect} × ((a) 2 signs + 1 bracket + 1 order; (b) 3 signs + 1 magnitude + 1 order) = 18 |
| P8 | **The exit-air valve (D35/D37) is a small step with a thin gap.** On the near-rule designs (`π_c` 10.25, 12.25, 19.5; design `Tt4` 1240 K), flown at 11, 15 and 20 km × Mach 0, 0.3, 0.6, with the throttle swept by 1 K: (a) thrust steps by ≤ 0.3 % where a vane's feed switches; (b) the steady no-balance zone, where one exists, is ≤ 10 K wide in throttle. All on ONE shaft (fan ratio 1). **Each switch is found by a 5 K scan, then bracketed and bisected to 0.01 K**, and the zone is measured there, so a zone narrower than the scan step cannot read as "none" | every switch found; (b) every zone found |
| P9 | **What is new on the *Controls* slam.** Under re-set, the default fuel slam's peak total share moves from the 7.4–7.6 % measured on the shipped rig (O9 (v), D38's sizing absent, no spin-up) by −0.2 … +1.0 percentage points, and stays under `SHARE_MAX` and `TOTAL_MAX` | 4 map shapes |
| P10 | **No hottest-is-best: charging leaves thrust rising with `Tt4`.** On the Design view, the charged specific thrust rises strictly with `Tt4` from 1100 to 2400 K by 100, for every technology, and no point is refused at a cap | Design view, one shaft, equilibrium × 4 technologies × 13 steps = 52 |
| P11 | **The cost, per view (O9 (v)), at D43's tolerance.** (a) On the *Controls* rig, the default fuel slam with the shares re-set at every instant to 1e−6 takes ≤ 8× the same slam with the shares fixed (O9 (v): 4.9 passes from a zero start at 1e−6, so about ×5 plus the solve's overhead), native; (b) the one-shaft views (Design, *Fly it* sweep, one-shaft slam) are MEASURED on the first one-shaft march built, on the page's own path (WebAssembly in the browser, or native times a stated native-to-browser factor), and put to the user before more is built on them — no bar frozen, as no estimate exists | (a) 4 map shapes; (b) reported |

**Vacuity guards (asserted).**
- P4 scores ≥ 1 cell on each side of the design throttle.
- P5 (a) scores ≥ 1 cell below and above 1500 K for film and for transpiration; P5 (b) scores both convection cells.
- P7 (a) scores ≥ 1 cell each side of its sign change (1200 K and 1800 K both run charged, over the metal limit); (b)
  asserts every cell is a two-shaft design (`two_shafts` true) with at least one LP row taking air — else VACUOUS.
- P8 (a) finds ≥ 1 switch on its grid, else VACUOUS. Its grid was chosen because the default design never switches
  (O16: +13 % worst).
- P8 (b) is vacuous if no zone exists (reported, not a miss).
- Every claim's refused cells are counted and reported.

### 4.3 Reasoning, so a miss can be read (the estimates are `hand_estimates.txt`'s)

* **P1.** At a fixed `Tt4` the burner heats less air at the same fuel ratio, so the fuel falls by the whole share
  (default: −8.2 %). The cooling air still leaves through the nozzle, and part of it works in the turbine, so thrust
  falls by less: −6.7 %, and TSFC −1.7 %. Over the grid the hand route's TSFC change runs −0.27 % (`π_c` 20, 1300 K,
  cruise) to −10.7 %. The bar 0.1 % is 2.7× under the smallest. `Tt4` 1100 K is left out on purpose: the hand route
  gives +0.03 % there at `π_c` 20, a sign at the onset that no bar can read. Risk: the equilibrium gas's `cp` and the
  spin-up; rung 93 measured this sign on two shafts at 1300–2200 K.
* **P2.** The two effects pull against each other. More stages let more of the air work (blade `j`'s air works in
  every stage after `j`), and slower blades (`U ∝ 1/√n`) shrink the spin-up. Against that, every added stage keeps its
  rows hotter: at a fixed total drop, stage 2 of 4 runs hotter than stage 2 of 3, so more rows cross their onset. The
  hand route has the second effect winning at every step: thrust change −3.9 / −5.3 / −6.7 / −7.8 / −8.8 % for `n` 1–5
  at 1500 K, and −6.5 → −16.6 % at 1800 K. The smallest step is about 1 point, far over the 1e−4 bar. Risk: the hand
  route's equal-work split books the later rows' temperatures by `cp` alone.
* **P3.** Spin-up power `(1 − k)·U²·Σε_b`: at the default, 846 J/kg, 0.28 % of the compressor's work. Its thrust cost
  is 0.081 % (`k` 0.5 vs 1). The hand route's GROSS counterfactual (shaft debit, no enthalpy to the air) costs 1.47×
  the net: Euler's half comes back through the later stages and the nozzle. That ratio is not scored, because the
  model has no switch that throws the energy away. Window 0.03–0.25 %, about 3× each side.
* **P4.** Above the design throttle the re-set shares grow (1600 K: 10.9 % against the frozen 8.3 %), and P1's slopes
  give less thrust and lower TSFC. Below, they shrink and both flip. Estimated from DESIGN points at each `Tt4` (the
  slopes borrowed, rung 93's warning): −2.3 % at 1600 K, +2.4 % at 1400 K. The frozen metal rises about 79 K per
  100 K: the hot spot moves 1.3 K per K and the frozen effectiveness (≈ 0.6) holds only part of it. Risk: on the flown
  engine `Tt3` also rises with throttle (a hotter coolant), which ADDS to the metal and to the re-set air. That widens
  the magnitudes and does not flip the signs.
* **P5.** No hand number: the two-shaft rig is not in the hand route. The estimate is rung 93's own archive
  (`scratch-archive/rung93/score.txt`, flat map). It uses B − A's LOCAL slope at 1400–1600 K, not the average slope out
  to each crossing, which an earlier draft of this section used (the advisor caught it). B − A in points of HP air at
  1400 / 1500 / 1600 K, on the uncooled sizing:
  - convection −0.699 / −0.823 / −0.862;
  - coated −0.497 / −0.537 / −0.480;
  - film −0.305 / −0.280 / −0.151;
  - transpiration −0.234 / −0.192 / −0.049.
  Cooled sizing removes the offset at 1500 K (B = A there). If the local slope survives that move, B − A at ±100 K
  is about ±0.08 points for film and transpiration (rising), about ∓0.08 for convection (FALLING), and about 0 for
  coated.
  **The mechanism is the coolant, not the spool speed.** Rung 93 § 4: with convection the HP spool stays at
  0.90–0.94 of design speed all the way to 2200 K. Run hotter, the fixed engine needs more air, and that air slows
  the HP spool, which cools its own coolant `Tt3` (rung 93's M2). A fresh design holds its `π`, and so its `Tt3`.
  Where the air is plentiful (convection) the self-cooling wins locally and the fixed engine needs LESS extra air
  than a fresh one. Where the air is scarce (film, transpiration) the hotter gas wins.
  **Risks.**
  - The cooled sizing moves the spool's starting speed, not only the offset.
  - Convection's B − A turns back up further out (−0.53 points at 2200 K on the uncooled sizing), so it may cross
    again; nothing is claimed beyond ±100 K.
  - (b) is the likeliest miss of P5.
  (d) The spin-up enters *Fixed* and *Fresh* alike to first order.
* **P6.** Lit, the afterburner reheats to a FIXED `Tt7`. Whatever the cooling took out of the turbine-exit temperature
  is bought back with afterburner fuel, burnt at a low pressure, and the main burner's saving is spent there. Thrust
  sees only the lower turbine-exit pressure. Hand route: lit TSFC +0.9 … +3.7 % (dry −1.7 … −4.3 %); lit over dry
  thrust lost 0.24–0.31, against the bar 0.5.
* **P7 (re-estimated on the split turbine, `hand_two_shafts.txt` Q2/Q3).** On a turbofan the core jet is what is
  left after the fan is driven. A cooling bill comes out of that remainder while the fan's thrust stays. At a low `Tt4`
  the remainder is small, so the thrust lost outweighs the fuel saved. Split hand route (`α` 6): TSFC +1.44 % (1200 K),
  +1.03 (1250), +0.41 (1350), +0.11 (1400), −0.24 (1450), −0.61 (1500), −3.73 (1800): the sign change sits between
  1400 and 1450 K, well inside the 1250–1650 K bracket. (The superseded lumped route put it near 1400 K, +1.03 % at
  1200 K: the split moves it up by under 50 K.) At 1500 K: `α` 0 −1.27 %, `α` 6 −0.61 % — the order bar has a factor
  2. (b) The opening design: TSFC −0.30 / −1.27 / −3.58 % at 1300 / 1500 / 1800 K (the 0.1 % bar is 3× under the
  smallest); thrust −5.36 % at 1500 K, the window 2.1–13 % about 2.5× each side; air 6.56 % against the one-shaft
  8.24 % (§ 3.3's table), a 1.7-point gap. **Risks:** the hand route's LP rows sit near their onset (1201–1329 K
  against limits of 1172 K blade / 1228 K vane), so the real gas's `cp` moves their air the most; and rung 109's fan
  efficiency split (`η_root` vs the tip) is the hand route's single 0.88. **(a)'s bracket is the likeliest miss of the
  table.**
* **P8.** (a) A switch costs one tapped vane's whole saving. The hand route's taps-on vs taps-off at `π_c` 10–12.25 is
  0.087–0.088 % of thrust, and O15's step estimate is about 0.1 %. The bar 0.3 % is 3× over. (b) D37's hand estimate is
  "a couple of kelvin", bar 10 K.
* **P9.** D38 sizes the rig on its cooled 1500 K design. Rung 93's archive shows the uncooled sizing needing 0.28
  points less film air at 1500 K, so expect about +0.3 points at the peak. The spin-up on the HP blade air (one stage,
  `U²` ≈ 150 kJ/kg at `ψ` 2, ≈ 0.7 % of the HP work) slows the HP spool a little, giving a slightly cooler `Tt3` and
  about ±0.05 points. The caps sit at 25 % a row and 50 % in all, over 3× away.
* **P10.** A charged kilogram of air at a hotter `Tt4` still adds thrust: the hand route's charged thrust rises at
  every 100 K step for every technology. Convection at 2400 K is the closest call: one row at 21.8 % against the 25 %
  cap (total 42.2 % against 50 %). A refusal there is a MISS: **the likeliest miss after P7.** Rung 93 M4 found the same
  monotone rise to 2200 K on two shafts.

## 5. Reduce

The switch OFF ⇒ today's page, bit for bit, at every knob (D14). Below the metal limit the shares are zero and every
body dispatches to its uncooled path, bit for bit — on the throats D38 sizes, so a cold point is TODAY'S point only when
the design itself needs no air (design `Tt4` below ≈ 997 K on the Design view); § 3.5's return-to-design gate stands
beside it. On the perfect gas the mixers are rung 91's. `build_turbojet(…).run`
is never touched (D12), so the CLI golden, every oracle, the fingerprint, every per-rung test and the charts data stay.

## 6. The page (sketch)

The switch on every view it reaches; every row's cooling share and metal temperature as readings (`2n` of each on a
one-shaft turbine of `n` stages, § 3.4); the Engine view draws the cooling air (user rule, memory `engine-changes-reach-cutaway`),
each later vane's tap piped from its compressor stage (D31, D34) and the tap stage as a reading.

## 7. OPEN and SETTLED items (moved from the joint anchor, 2026-12-07)

- **O24 — SETTLED 2026-12-08 as D45 (HP-compressor stages only), after the research the user asked for.** From § 3.3. May an LP-compressor stage feed an LP-turbine vane's tap?
  D31's rule ("the lowest stage exit with ≥ 2 % over the row's inlet") runs over both compressors in flow order, and
  on the hand route it picks an LP stage in 232 of 2 358 design cells: high fan ratios (2–4), or low `π_c` with high
  bypass and 4–5 turbine stages; never at the opening design or P7's turbofan (hand route, 2 358 cells). **Options:**
  - **(A, recommended) HP-compressor stages only.** The rule runs over the HP compressor's stage exits; an LP stage is
    never named (asserted). Every compressor passes the same core air, so rungs 110/111's matcher, both charts and both
    stall margins are untouched; only the HP compressor's power drops. Recommended on SIMPLICITY and cost alone: **no
    source read so far decides whether a two-spool engine feeds its LP-turbine vanes from the LP compressor** (E3,
    CR-168069, has one compressor in its core, so it never had the choice). Cost on the 232 cells: a median −0.04 % of
    thrust, worst −5.6 % (TSFC up to +5.7 %); every cell still runs.
  - **(B) Both compressors.** The cheaper air where it qualifies, but the HP compressor then passes less air than the
    LP one: the flown turbofan, both charts' flow referrals, both stall margins and the LP shaft balance must carry an
    extraction between the compressors. Rung 42 ships that structure (`TwoSpoolBleedMatcher`, on rung 39's matcher,
    air thrown overboard); here it would be ported into rungs 110/111's flown turbofan with the air returned to the LP
    turbine — new structural work in every two-shaft path, steady and slams.
  - **(C) Research first** — look for a two-spool engine whose LP-turbine cooling source is published (a booster or
    LP-compressor bleed, or HP mid-stages), then choose between A and B.
  **RESEARCHED 2026-12-08 (the user's choice C; quotes in `scratch-archive/rung112/e3_cooling_sources.txt`):** NASA
  CR-167973 (Pratt & Whitney's E3 low-pressure turbine, read off the page images) — a two-spool turbofan with ONE HP
  turbine stage and a four-stage LP turbine (D42's shape). Its LP-turbine air, 2.64 % of core flow in four streams,
  comes from the "tenth", "twelfth" and "fifteenth stage high-pressure compressor" — **every source an HP-compressor
  stage, none the LP compressor** (pp. 166–167). Its LP airfoils are uncooled by design ("uncooled vane airfoils",
  p. 114; single-crystal materials, p. 7): the air cools discs, case and clearance control, not the vanes D42 cools.
  So the source supports A for where the air comes from; it does not show cooled LP vanes (D42 is the model's metal
  rule, not this engine's). GE's E3 LP-turbine report (CR-167956) mentions only fan air blown on the casing for
  clearance control. Put back to the user with A now sourced.
- **O25 — SETTLED 2026-12-08 as D44 (keep the law, stated).** Was OPEN (from § 3.3). Rung 104's LP-turbine flow law with air joining between
  the LP rows. The law gives the flow into the LP turbine (`W45`) from the LP turbine's own expansion `pt5/pt45`, as if
  one mass passed every row; with cooling air joining after each LP row it does not. **The law is ON by default**
  (ellipse), so the choice reaches every default two-shaft cooled run, steady and slams. Refusing is not an option (it
  would refuse the opening design). **Options:**
  - **(A, recommended) The law as it ships, blind to the air joining between the LP rows** — the convention D39 chose
    for rung 105's vane law (a knob off by default), now on a law that is on by default. The law reads `pt5/pt45` on
    the gas entering station 45 (`M_1`); the march carries the added air through every row and the nozzle. Captured at
    the cooled design (D38), so the design point is exact. **The size:** the air joining between the LP rows is about
    2 % of core air at the opening design (hand route: 0.63 + 0.47 + 0.49 + 0.36 %). In D20's *fixed at design* mode
    those shares stay at their design values, so the law sees the same mass pattern it was captured with: nothing to
    be blind to. The blindness exists only in *re-set at every point* (the default), where that ~2 % moves with the
    throttle — zero when the LP rows are below their limit, more when hotter. A concession, stated in the spec.
  - **(B) A law per LP stage** — each stage its own ellipse with its own mass and its own pressure ratio, captured at
    design: new physics, `n − 1` laws in place of one, one more joint root per pass inside every two-shaft solve.
  The choked `Pin` law needs neither: vane 2's air joins after its throat, so it stays exact.

- **O23 — SETTLED 2026-12-08 as D42 (cool the LP turbine too).** Was OPEN (from § 4, the advisor's check; blocked P7 and § 3.3's two-shaft line). Which turbine
  does a design cool when the page flies it on TWO shafts? **The fact:** since rung 111, *Fly it* flies two shafts
  whenever the design has a bypass stream or a fan ratio above 1 (`sandbox_two_shaft::two_shafts`). The page's OPENING
  design has fan ratio 1.6 at bypass 0, so the default *Fly it* is the two-shaft engine. Its Design view, meanwhile,
  runs the one-shaft `build_turbojet` (the fan ratio does nothing at bypass 0), and rung 111's gate 11 holds the two
  equal at the design point. Uncooled that costs nothing: one lumped turbine and an HP + LP pair give the same cycle.
  **Cooled they differ:** D21/D27 cool the Design view's `n`-stage lumped turbine (every stage, later vanes tapped),
  while D24/D27 cool the two-shaft engine's ONE HP stage and leave its LP turbine uncooled. So under the switch, at
  the page's default, *Fly it* would not return to the Design view (D38's rule, gate 7; rung 111's gate 11). The
  hand route's size of the gap: HP stage only ≈ 4.7 % of the air against 8.2 % for three cooled stages
  (`hand_estimates.txt` E3, `n` 1 vs 3).
  **Options:**
  - **(A) The two-shaft structure wherever the design flies two shafts.** The Design view cools as the flown engine
    does: one cooled HP stage whose work is the HP compressor's, its blade air working in an uncooled LP turbine. The
    stage knob and the taps then act only on a fan-ratio-1 design. This is the simplest, but at the page's default
    the LP turbine's rows (about 1200 K in) run over their limit uncharged, against D27's "every stage as needed".
  - **(B, recommended) Cool the LP turbine too.** The stage knob counts the whole turbine: one HP stage plus `n − 1`
    LP stages (`n ≥ 2` on two shafts), every row cooled as needed, the later vanes tapped. The HP stage's work is the
    HP compressor's, and the LP stages share the LP compressor's work equally. The Design view splits its turbine
    the same way whenever the design flies two shafts, so the two views agree.
    - This widens D27's two-shaft concession, on the page's flown engine only. The rig views keep rung 93's engine,
      unless asked.
    - A real engine of this shape: the J57 (one HP and two LP turbine stages), to be sourced before building.
    - What it adds to derive (§ 3.3): the LP blade speed from its own shaft, and the taps on two compressors.
  - **(C) Keep the two structures and give up return-to-design on two-shaft requests**, stated in words. Not
    recommended: rung 110's rule exists to forbid exactly this.

- **O22 — SETTLED 2026-12-08 as D43 (1e−6 on the new paths only).** Was OPEN (from § 4 P11; blocked only the cost bar). The share tolerance on the page's path. Rung
  93's fixed point stops at `SHARE_TOL` = 1e−12 (`metal_temperature.rs:294`). O9 (v) measured that the passes are the
  TOLERANCE's: 1e−12 takes 9 a slam instant, 1e−6 takes 4.9, about half the cost. 1e−6 is a ten-thousandth of a
  percent of the air (memory `needless-precision`: set tolerances by physical meaning). But § 3.6 promises rung 93's
  view bit for bit with the uncooled sizing and `k` = 1 (gate 6), which holds only on rung 93's own tolerance.
  Options: (A, recommended) 1e−6 on every re-set path this rung ADDS (one shaft, turbofan, afterburner, the flown two
  shafts, the *Controls* and *Size the blades* re-set); *Cool the turbine* keeps rung 93's 1e−12, so its reduce stays
  bit for bit; (B) 1e−6 everywhere the page re-sets, *Cool the turbine* included, with gate 6 restated as "to 1e−6";
  (C) keep 1e−12 everywhere and accept about ×8–10 per *Controls* slam and the one-shaft cost unmeasured.

- **O20 — SETTLED 2026-12-08 as D40 (a sizing switch, default cooled).** Was OPEN (from § 3.6). What sizes that view's *Fixed*
  engine? The view says it is "this engine, run hotter", i.e. the *Controls* engine, which D38 now sizes on the cooled
  1500 K design. (A, recommended) follow D38: the *Fixed* engine stays the *Controls* engine; at 1500 K *Fixed* and
  *Fresh* coincide, and rung 93's crossings move to wherever they move (measured in § 4); experiment 19's numbers
  move. (B) keep rung 93's uncooled sizing and say in words that this is no longer the *Controls* engine. (C) a
  sizing switch on the view (cooled at design / uncooled as rung 93), which keeps rung 93's published result one
  click away; default cooled.
- **O21 — SETTLED 2026-12-08 as D41 (charging wins).** Was OPEN (from § 3.6). *Controls*' own share knobs while
  charging is on, and old saved settings that carry them. (A, recommended) charging ON wins: the share knobs are greyed
  and ignored, with a note ("set by the metal while the cooling air is charged; turn charging off to set your own"), so
  your own shares stay reachable with the switch off (today's rung-91 page). An old saved request with shares and no
  switch key runs charged: valid, not refused, its numbers moved like every other view's. (B) shares present in a
  request with no switch key ⇒ read as charging OFF, so old saved runs replay as they were (a default that depends on
  another key). (C) both present ⇒ refused in words.

- **O18 — SETTLED 2026-12-08 as D38 (the cooled design).** Was OPEN (from § 3.5 (a); blocked § 4). Which design are
  the throats sized on? (A, recommended) the COOLED design the page shows. *Fly it* at the design throttle then returns
  to the Design view (rung 110's rule), but a cold point is no longer today's uncooled point (D15's row is restated).
  (B) the UNCOOLED design (rungs 91/93's convention). Cold points stay today's, but the flown engine at its design
  throttle sits off the Design view's point, which is the thing rung 110's rule forbids.
- **O19 — SETTLED 2026-12-08 as D39 (as two shafts).** Was OPEN (from § 3.5 (f)). Rung 105's vane law with cooling on: (A, recommended)
  carry over what two shafts already ship (the law reads the turbine's expansion and does not see the vane air between
  its rows); (B) refuse the combination in words, as a named seam.

- **O16 — SETTLED 2026-12-08 as D35 (switch to compressor-exit air below 2 %).** Was OPEN (measured; put to the user): a tap can BLOW BACKWARDS off design. Probe
  `scratch-archive/rung112/tap_margin.rs` (outputs `tap_*.txt` beside it). One-shaft *Fly it* (thermally-perfect
  gas, the design captured as the page does), uncooled runs, the plan's own tap convention (the tap keeps its share
  `f` of the compressor's pressure rise, as NPSS — O15's cost note); the turbine split as § 3.4 (equal work per kg,
  polytropic). **Facts:**
  - **The closed form.** While the turbine is choked the vane's inlet is a nearly fixed share `v` of `pt3` (drift
    ≤ 1.04 % over the whole grid, ten designs), and the tap's is `f + (1−f)/π_c`, so
    `1 + m = (1 + m_d)·(f + (1−f)/π_c)/(f + (1−f)/π_c,d)·(v_d/v)`. It reproduces the flown margin to round-off — an
    algebraic identity given `v`, so the content is `v`'s small drift: **the margin falls whenever the compressor's
    ratio rises above design**, at a high throttle OR a cold, slow inlet (high corrected speed). **This CORRECTS O15's
    guess** ("may shrink only below turbine choke"): it shrinks above design `π_c`, choked.
  - **The default design is safe:** its taps have 27–36 % to spare (vane 2 sits AT the compressor exit, D31's
    no-saving case); lowest flown margin +13 % (steady, 859 points: throttle 600–2400 K, 0–20 km, Mach 0–3.5) and
    +24 % in every slam tried (both throttle modes, three flights, ramps 0.5 and 2).
  - **A near-rule tap is not.** D31's whole-stage rule leaves a tap with 2.0–3 % at design wherever a design knob has
    just moved it down a stage (36 such designs on the `π_c` and `Tt4` sweeps; e.g. `π_c` 10.25 — ONE NOTCH above the
    default — and 12.25, 19.5, design `Tt4` 1240). Flown, these reach **−7 % at the page's extremes** (`Tt4` 2250–2400 K on
    a 1500 K design, 20 km) and go negative **at or below the design throttle** too: vane 3 of `π_c` 12.25 at −1.24 %,
    of 19.5 at −0.78 %, vane 4 of a 4-stage `π_c` 25 at −0.70 % — **all at 11–20 km, Mach 0–0.6** (cold, slow air). No
    negative cell at cruise speed or below 11 km at or below the design throttle.
  - **The page's range of `π_c/π_c,d`** on *Fly it*: 0.09–3.61 over the ten designs (the 3.6 at 2400 K on a 1500 K
    design, cold). A tap stays ≥ 0 over it only with a design margin of 2.3–7.3 % depending on its `f` and `π_c,d`
    (from the closed form; the 2 % rule gives 2.0–3 % near a jump).
  - **Sensitivity, the other convention** (the tap keeps its share of the WORK, pressure by the point's `e_c` — a rule
    the probe added, not the plan's): the same cells reach −21 %, and some go negative from 1200 K. Stated only so the
    convention's weight is known.
  - **The step and the backflow are one problem:** every design-knob step that moves a tap down a stage leaves a
    near-2 % tap, and those are the taps that blow back.
  **Options (to the user):** (a) **E3's fallback** — compressor-exit air switched in when the tap's pressure would fall
  below (NASA CR-168069 p. 58, sourced); a STEP on the *Fly it* throttle and inside slams at the switch, a new kind of
  step (D31 accepted steps only on design knobs), of the size below; (b) **a larger design margin, from the closed form**
  so the tap holds over the page's whole range — no step, but D32 changes and taps move up the compressor (less saved;
  at the page's 3.6 ratio up to ~7 %); (c) refuse the run in words; (d) a reading only — the air computed as if it
  flowed, with a warning that it would blow backwards.
- **O17 — SETTLED 2026-12-08 as D36 (the design's own gas).** Was OPEN (measured): which gas places the taps. The Engine view sizes on the design's own gas
  (equilibrium by default), *Fly it* re-runs the design on the thermally-perfect gas. Along the two sweeps (260
  designs) they agree on every tap but ONE: `π_c` 12.25 (vane 3 at stage 5 of 6 on equilibrium, 4 of 6 on
  thermally-perfect) — at a jump edge, so the drawing and the flown engine could differ there. A rule to state.
- **O15 — SETTLED 2026-12-08 as D30–D34** (later vanes only; a whole compressor stage, the page's own stage count;
  2 %; one tap per later vane row). **Both measurements DONE 2026-12-08:** the off-design margin is O16. **The step
  where a tap moves stage** (Design view, equilibrium gas, `n` = 3, sweeps `π_c` 3–40 by 0.25 and `Tt4` 1100–2200 by
  10): the tapped air's temperature jumps 10–60 K, the vane's air need by up to 0.17 percentage points of core air,
  and the compressor work the tap saves by up to 0.3 % of the compressor's work (e.g. `π_c` 10.00 → 10.25: a sixth
  compressor stage, vane 2 leaves the exit, 583.5 → 538.5 K, saving 0.02 → 0.25 %). **Rough page size** (the model's own
  sensitivity: compressor work −0.25 % ⇒ specific thrust +0.105 %, fuel per thrust −0.032 %; the air-need step adds
  the same sign, not counted): **about a tenth of a percent of thrust per step** — a visible digit on the page, not a
  visible jump on a chart. **The rough estimate behind the
  user's D31 (hand arithmetic, constant `γ`, never a bar):** default design, 1500 K — the stage-2 vane's inlet ≈ 0.732
  `pt3` (burner loss 0.95, stage-1 turbine ratio ≈ 1.30 from `later_rows.txt`'s temperatures), × 1.02 = 0.747; the
  5-stage compressor's stage exits ≈ 0.11 / 0.22 / 0.48 / 0.71 / 1.00 `pt3` (equal work, `pt3/pt2` = 10), so vane 2 ⇒
  stage 5 (the exit itself) and vane 3 (0.567 needed) ⇒ stage 4, ≈ 60 K colder than `Tt3`.
  Was: RESEARCHED 2026-12-08, PUT TO THE USER (from D29): what the tap reaches. The questions were: (i) one tap
  for every later stage, or one per stage; (ii) the tap-pressure rule — a continuous margin over the row's gas
  pressure, or a whole compressor stage; (iii) the compressor split (the tapped air's temperature and work saved, at
  design and off design on rung 32's one map); (iv) which engines; (v) the fixed point's cost. § 3.4's march and shares
  are unchanged in FORM: a tapped row's coolant `Tt3` becomes `T_tap` in Gauntner's need and in its mixer.
  **Sources (first-hand; excerpts with page numbers in `scratch-archive/rung112/e3_cooling_sources.txt`):**
  - **NASA CR-168069** (GE, *Energy Efficient Engine Core Design and Performance Report*, 1982; a 10-stage, pressure
    ratio 23 compressor, p. 14; a two-stage HP turbine, p. 40). "Cooling air for Stage 2 vanes is extracted from
    Stage 7 of the high pressure compressor" (p. 48), a casing port at the stage-7 exit (p. 19). The ROTOR is not:
    "Rotor cooling is extracted from the center of the gas flowpath in the combustor diffuser region" (p. 48, i.e.
    compressor-exit air), an impeller "increases blade coolant air pressure in order to maintain sufficient backflow
    margin" and a tube carries it to "the Stage 2 blades" (p. 40); "Compressor discharge air was used primarily for
    cooling the HP turbine rotor and blades" (p. 135). Pretest flows (Fig. 52, % of core flow): stage 5 1.40, stage 7
    3.40, compressor exit 7.79 (p. 135). **The tap's height was set by pressure:** "given the requirement that the
    second-stage vane coolant supply pressure exceed gas total pressure, it would have been necessary to shift from
    compressor seventh to eighth-stage cooling air extraction with a net increase in sfc", so the turbine's work split
    was chosen as "the minimum consistent with seventh-stage extraction" (p. 36). Starting: compressor-exit air piped
    in "to supplement the seventh-stage cooling air during starting, if required" (p. 58).
  - **The margin:** US patent 9 797 261 (*Internal cooling of engine components*, background section) — backflow
    margin = (feed pressure − gas pressure)/gas pressure, "typically in the range of from 1.5 … to about 2.0%". One
    patent's background, not a design standard; patents generally (US 5 555 721, US 7 870 742) repeat E3's pattern:
    mid-compressor air for the lower-pressure parts, compressor-exit air for the HP rotor.
  - **The off-design convention:** NASA's open-source pyCycle (`pycycle/elements/compressor.py`, after NPSS): a bleed
    port's total pressure and enthalpy are fixed fractions of the compressor's rise, `Pt = Pt_in + frac_P·(Pt_out −
    Pt_in)`, `ht = ht_in + frac_work·(ht_out − ht_in)`, both plain inputs (nothing re-sets them off design), and the
    bleed air pays only `frac_work` of the compressor work. The maintainer (issue 95): a design "used in the base line
    elements for NPSS for a couple of decades". A CONVENTION, not physics.
  **Measured from the archived probe (`later_rows.txt`, 1500 K, sizing estimate):** the later rows' 5.10 % splits into
  later VANES 2.76 % (V2 1.60, V3 1.16) and later BLADES 2.35 % (B2 1.39, B3 0.96): the vanes are 54 % of it.
  **What follows, for the user (asked 2026-12-08):**
  - (a) **Which later rows take tapped air.** E3 taps only the later VANE; every blade row gets compressor-exit air
    through the rotor. D29 as written taps every later row, which goes past the one engine sourced. Recommend: the
    later vanes only (as E3) — the saving then reaches 54 % of the later-row air, not all of it.
  - (b) **How high the tap sits.** Recommend: continuous, the lowest pressure that still flows — at design, tap
    pressure = (1 + margin) × the inlet total pressure of the row it feeds (E3's rule, p. 36). A whole-stage rule needs
    a compressor stage-count knob the one-shaft compressor does not have, and the tap would JUMP between stages as
    knobs move: a step on the page, the thing § 3.1/§ 3.4's onset measurements ruled out elsewhere.
  - (c) **The margin's default.** Recommend 2 % (the patent's upper end; pipe and inlet losses folded into it).
  - (d) **One tap per later vane row, or one shared.** E3 has only one later vane row, so both go past the source.
    Recommend one per row: the same rule, row by row, no new knob; at `n = 2` it equals one tap. One shared tap sized
    for vane 2 overcharges vane 3.
  **Forced or derivation choices (stated, not asked):** the tap is hardware — sized once at design, its place held
  off design in both D15's and D20's modes (as § 3.4 holds the blade speed); the tapped air's temperature follows its
  pressure through the compressor's polytropic `e_c` (the page's `η_c` converted per point, as on the turbine side), so
  one number places the tap where NPSS keeps two (a simplification, stated); the tapped air pays only the work up to
  the tap, so compressor power drops by `ε_tap·(h3 − h_tap)`. Engines (iv): the `n`-stage one-shaft turbine only; the
  two-shaft HP turbine is one stage, its air stays `Tt3`. Cost (v): off design the tap pressure follows directly from
  the compressor's inlet and exit pressures (no new loop); only the design point's fixed point gains one variable.
  **MEASURED 2026-12-08 → O16 (it bites, and the guess below was WRONG in its mechanism: the margin shrinks above
  design `π_c`, turbine choked).** Was: still to measure before § 4, and asked only if it bites: can the tap's pressure fall below its row's off design
  on the page? While the turbine is choked its pressure ratios hold, and the tap's share of the exit pressure rises as
  the compressor's ratio falls, so the margin may GROW at low power and shrink only below turbine choke. A probe over
  the page's throttle and flight range comes first; E3's answer (compressor-exit air piped in, p. 58) is the
  fallback to offer if it does.
- **O14 — SETTLED 2026-12-08 as D29 (a tap partway along the compressor).** Was OPEN (advisor check on the § 3.4
  rewrite): where the LATER rows' cooling air comes from.
  D26 fixed the coolant at `Tt3` for Gauntner's first-stage rows. § 3.4 extends it to every row, and that extension
  is a rule chosen here, not one the user gave. Its sign: real multi-stage turbines often feed the later stages from a
  tap partway along the compressor. That air is colder (a lower need by Gauntner) and costs less compressor work, so
  `Tt3` everywhere OVERCHARGES the later rows. At D27 those rows are more than half the bill (the `later_rows`
  sizing estimate: 5.1 % against stage 1's 4.8 % at 1500 K). This is D27's opposite-signed twin: D27 made the bill
  dearer, a tap makes it cheaper. Choices: (a) `Tt3` for every row (simplest; the overcharge stated); (b) an
  interstage tap for the later stages, which needs the one-shaft compressor split at the tap and a tap-pressure rule
  (new physics, to research first). To the user before § 4; it blocks the predictions, not § 3.

- **O13 — SETTLED 2026-12-08 as D27 (every stage cooled as needed).** Was OPEN (2026-12-08, advisor check, measured): the LATER stages need cooling too.** By the model's own
  correlation (Gauntner's 0.13 pattern factor for every row after the first stator; `scratch-archive/rung112/
  later_rows.*`, uncooled default engine, three stages of equal temperature drop, page limits), stage 2 rows need air
  from `Tt4` ≈ 1200 K and stage 3's from ≈ 1300 K; at the 1500 K default stage 1 needs 3.00 % vane + 1.84 % blade, stages
  2 and 3 need 1.60 + 1.39 + 1.16 + 0.96 = 5.1 % — MORE than stage 1 (a SIZING ESTIMATE, never a bar: equal
  temperature drops, each blade fed the un-mixed stage inlet — § 3.4). So "cooled first stage, uncooled rest" (§ 3.4)
  undercharges by over half at the default, against the user's "closer to reality". Options: every row cooled as
  needed (Gauntner per row, a mixer per stream, each stage's blade air its own spin-up), or first stage only, stated
  as a lower bound with the later rows' metal shown as an over-limit reading (D20's way). The two-shaft LP turbine has
  the same gap — rung 93's existing concession (named, not widened unless asked). Put to the user with O12.
- **O12 — SETTLED 2026-12-08 as D28 (yes, charged there too).** Was: does the spin-up reach the *Cool the turbine* view? That view already pays for cooling
  (rungs 91/93, framings A and B). D24 says every engine pays the spin-up, so with the knob at its default (`k` 0.5)
  that view's numbers would move on the page (rungs 91/93's own tests and oracles do not: they never call the page).
  Put to the user with the predictions.

- **O11 — SETTLED 2026-12-07 as D20 (both, on a switch; re-set the default).** As raised by a side note forwarded by the user: D15 re-sets the shares at every point, so **the
  metal is always held exactly AT its limit — the page can never show a turbine overheating.** A fuel-metered slam's
  temperature overshoot (rung 35) becomes a short burst of extra cooling air instead of hot metal; running hotter
  costs air instead of reaching a metal wall. A real engine's cooling holes are fixed, so it CAN overheat; the
  frozen-at-design option (O8.4's other choice) shows that as a reading. To the user before the transient code: keep
  D15, switch to frozen, or both behind a switch.
- **O10 — DONE 2026-12-07 (from D19).** The split — this anchor (cooling, D7–D19, O7–O11) and
  `docs/plans/rung113-anchor-real-seconds.md` (real seconds, D1–D7, D11, O1–O6), the roadmap's B2 pointer. Then, as
  O5 did it, the turbofan slam → rung 114: `docs/plans/roadmap.md`, `docs/rung111-spec.md`, rung 111's anchor note and
  plain note, the sandbox README and template, memory, the page's refusal (`sandbox_transient::slam_precheck`, the
  `sandbox_two_slam.rs` header) and its gate (`rust/tests/sandbox_two_slam.rs`, which now also checks the refusal
  NAMES rung 114 — the words-only check let the old number stand unseen). Page rebuilt; republished after the gate.
- **O9 (v) — the cost, MEASURED IN PART 2026-12-08** (asked early by a side note: D14 puts re-set cooling on every
  view by default). Probe `scratch-archive/rung112/cost_probe.*`, existing code, two-shaft perfect-gas rig A, native:
  - **Steady** (*Cool the turbine*'s fixed engine, rung 93's `try_limited`): a re-set point costs 3.5× a fixed-share
    point at 1100 K (5 passes), 10.5× at 1500 K (11), 29× at 2100 K (27): about 0.5 ms → 2–19 ms.
  - **Slam** (the default *Controls* slam, all four map shapes, 126 points): 11.5 ms with fixed shares; re-set at every
    point takes 9.0 passes from zero, 7.6 from the previous point, so ≈ 90–120 ms a slam (×8–10). The passes are the
    TOLERANCE's: 1e−12 takes 9, 1e−9 takes 6.9, **1e−6 takes 4.9** (each pass gains about 1.5 digits). A share tolerance
    set by physical meaning (memory `needless-precision`: 1e−6 is a ten-thousandth of a percent of the air) would halve
    the cost.
  - **The slam's peak needs 7.4–7.6 % of the HP air in all** (vane ≈ 4.6 %, blade ≈ 2.9 %, at the 1710 K overshoot),
    far inside rung 91's caps (25 % a stream, 50 % in all). § 3.6's worry that the overshoot could hit a cap and end the
    default slam does not bite on this engine.
  - **NOT measured, and the larger unknown:** the one-shaft engine on the equilibrium gas with three cooled stages (no
    code exists). Each pass there is dearer (up to `2n` mixers, each a root on the equilibrium gas, the `y` and `Δh_s`
    roots), and *Fly it* calls it at every point of its sweeps. The browser (WebAssembly) is slower than native too.
    Measured on the first one-shaft march built, against a cost bar in § 4, and put to the user if it misses.
- **O9 — SETTLED 2026-12-07 as D16–D19 except (v)** (the per-instant cost: measured in part, above).
  As put to the user, from D13 + D15: (i) do the rig views (*Controls*, *Size the blades*, all over the limit
  at 989 K) charge too, or stay held to their rungs; (ii) the Burner view's rung-14 nozzle bracket — the cooled or the
  uncooled station 9; (iii) O8.5's frozen blend on the equilibrium gas (not yet asked); (iv) staging: D13 puts cooled
  code into five engines (one shaft steady + flown, turbofan, flown turbofan, afterburner) BEFORE the seconds — one
  rung, or cooling first as its own rung (renumbering D4 again). (v) D15 inside a slam is a solve per INSTANT (the
  share that holds the metal at that instant's `Tt4`, `Tt3`), on top of each march's own closure — its cost is to be
  measured on the first march built, before the bars that rely on it.
- **O8 — SETTLED 2026-12-07 as D12–D15** (O8.5, the real-gas blend, still open: O9). The write-up as put to the user: D8 puts the
  cooling bill into the cycle the page shows. Which results move is set by ONE fact first: **where the charge enters
  the code.**
  **Facts (read in the code, nothing run):**
  (a) No cooling code exists in `engine.rs`, `spool.rs`, `turbofan.rs`, `flown_turbofan.rs` or `afterburner.rs`
  (grep). Cooling exists only on the two-shaft engine, perfect gas: rung 91's steady matcher and four transient cells
  (`bleed_transient.rs` dispatches to `r91_*`), rung 93's cooled/limited design (`try_cooled_design_run`,
  `try_limited_design`) and fixed engine. Every other two-shaft body REFUSES active cooling (`refuse_cooling`).
  (b) The page's Design view promises it calls `build_turbojet(…).run(…)` "exactly as the CLI does, so every golden
  and oracle is unchanged" (`sandbox.rs` header). The charts page's data also calls `build_turbojet` directly
  (`visuals.rs:451`), as does the Burner view (`sandbox_burner::design_run`).
  (c) **How many runs are over the limit (rung 93's hot-spot algebra, `metal_temperature.rs:150–165`, at 1985 metals,
  10 000 h):** uncooled, the vane needs air once `1.3·(Tt4 + 83.3) > 1227.8 + 0.3·Tt3`, the blade once
  `1.13·(0.92·Tt4 + 83.3) > 1172.2 + 0.13·Tt3`. At the Design view's design `Tt3` = 588.7 K (CLI golden,
  `rust/oracle/main_stdout.txt`, real losses): **the vane from `Tt4` ≈ 997 K, the blade from ≈ 1111 K.** The rig views'
  engine: 989 K (rung 93 spec). So the page's default (1500 K), both slam ends (1100 → 1500 K) and almost every slider
  position are over: **under D8 nearly every run the page shows moves.** Said plainly, not a reason to reopen D8.
  **The choices (a recommendation each):**
  1. **Where the charge enters.** *A (recommended): a NEW entry point the page dispatches to*; `build_turbojet(…).run`
     stays rung 6 bit for bit, so the CLI golden (`cli_golden.rs`), every `*_oracle.rs`, `fingerprint.rs`, every
     per-rung test and panel, and the charts page's data are UNCHANGED (the charts page still gains rung 112's row in
     its rung map: `-- splice` + republish). *B: inside `build_turbojet(…).run`* — breaks the spine (rung 6 bit for
     bit), the CLI golden, every oracle (Rust ≡ the uncooled Python), the fingerprint and the charts data. D8 named the
     page, not the CLI.
  2. **Which views carry the charge in rung 112** — each view either moves (with its new code) or is excluded in words
     on the page; no silent gap. The rule proposed with it: **the rotors are sized on the engine the view flies**
     (cooled where the view charges, uncooled where it does not), so the seconds never mix two engines.
     | view | engine, gas | cooling code today | proposed |
     |---|---|---|---|
     | Design, plain turbojet | one shaft, equilibrium (all 5 gases) | none | **moves** — new one-shaft cooled design run + D9's mixers |
     | Engine (cutaway) | draws the Design run | none | **moves** — draws the cooling air (user rule, `engine-changes-reach-cutaway`) |
     | *Fly it*, one shaft | rung 34 spool, thermally perfect | none | **moves** — new: rung 34's equilibrium with fixed cooling shares |
     | Slam, one shaft | rungs 34/35 marches | none | **moves** — same new code; this is where the seconds show (P1, P5) |
     | Design with fan / afterburner | rungs 109 / 102 | none | **excluded in words** — a named seam |
     | *Fly it* / slam, two shafts | rungs 110/111 split engine | none | **excluded in words** — a named seam; P7's `ρ` sized uncooled, stated |
     | *Controls*, *Size the blades* | rung 43/85 rig, perfect gas | rung 91's cells, but most limiter cells refuse cooling | **unchanged** — a rung's rig, held to its rung |
     | *Cool the turbine* | rung 93 | yes | **unchanged** (D9 could later give it the real gases) |
     | Burner | the Design design, equilibrium | — | **unchanged**: its burner inputs (`Tt3`, `Tt4`, `f`, `pt4`) do not depend on the cooling air; its rung-14 nozzle bracket reads station 9, which DOES — it keeps the uncooled run, disclosed |
     The wider alternative (every over-limit view, fan/afterburner/two-shaft flown engines included) needs cooled
     code in `turbofan.rs`, `flown_turbofan.rs` and `afterburner.rs` as well — several rungs' worth.
  3. **A switch "charge the turbine cooling air"**: it must exist (off = today's page, bit for bit — the reduce gate).
     *Recommended default: ON on the page* (D8 said the page's cycle moves; OFF would quietly reverse it).
  4. **Off design, the cooling shares** (fixed hardware): *recommended FROZEN at the design's limited shares* (the holes
     are drilled; rung 93's fixed-engine framing B), the metal temperature then a READING at each point (hotter than
     its limit above the design temperature, shown, never enforced) — or re-solved at every point (rung 93's
     fresh-design framing A: a valve no engine has).
  5. **Mixing on the real gases (D9).** The cycle freezes the station-4 mixture through the turbine and nozzle;
     *recommended: a FROZEN blend* (no re-reaction), consistent with that freeze. On the reacting (lean, complete
     combustion) gas a blend of products at `f` with air IS the products at the diluted `f` — the two options
     coincide; they differ only on the equilibrium gas (dissociated species carried, not re-equilibrated). Reduce: on
     `is_perfect_gas` the mixer dispatches to today's `mix`, bit for bit.
  **What moves even under 1A (the bill):** the `tests/sandbox*.rs` pins on the moved views; the browser check's grids;
  the try-this menu (A1) entries measured against pins; the standing-engine checks (A3); page prose quoting old
  numbers (grep for each, the rung-102 lesson); the Engine view's drawing; `rust/sandbox-wasm/build.ps1` + commit +
  republish.
- **O7 — SETTLED 2026-12-07 as D8–D11** (choice 4, film + 1985 metals, stands as rung 93's knob defaults; choice 6
  stands as registered). What "charge the cooling air" moves: (i) Rung 93's cooled
  design runs on the PERFECT gas only (`metal_temperature.rs` header, rung 91's mixers), while the default cycle is the
  reacting-equilibrium gas — so on the default engine either the cooled run uses the perfect gas, or rung 91's mixers
  gain the real gas (a larger job). (ii) § 5's reduce contract ("with the switch off, every march is today's, bit for
  bit") — the user accepted that charging the air changes the design point; WHICH results move (only the sized
  engine's seconds, or the cycle the page shows) is to be stated, not discovered.
  **Facts that decide which options exist (checked 2026-12-07, by reading the code, nothing run):**
  (a) the page's design view defaults to the reacting-equilibrium gas (`sandbox.rs:169`), *Fly it* to the thermally
  perfect gas (`sandbox.rs:1160`) — NEITHER is the perfect gas rung 91's mixers accept (`is_perfect_gas`,
  `turbine_cooling.rs:98`; asserted in `try_cooled_design_run`). (b) The cooled design run is TWO-shaft only
  (`build_two_spool_turbojet`); at `π_LPC` = 1 its LP-shaft closure check is a strict `|p_lp − 0| < 1e-6·0`, so it
  cannot stand in for a one-shaft engine — P1/P2/P5's one-shaft engine needs NEW code to charge the air, whatever is
  chosen. (c) CR-165608 (§ 2) shows a cooled blade is a hollow shell (~½ metal) on a thick outline — so charging the
  cooling air also decides the blade's MASS, which § 3.3's "every omission makes `I` LOWER" (P2's one-sided bar)
  does not survive if a solid outline is used for a cooled row.
  **The choices (to the user, with a recommendation each; none settled here):**
  1. **Where the charge shows.** A: only inside the rotor sizing (the turbine's size, the seconds) — the cycle the
     page shows is unchanged and § 5's bit-for-bit rule holds. B: the page's cycle too (thrust and fuel move on every
     run whose blade is over its limit). *Recommend A.*
  2. **Which gas the cooled sizing run uses.** The perfect gas (rung 91's mixers as they are; disclosed — the seconds
     of a real-gas engine read off a perfect-gas cooling bill), or the mixers extended to the real gases (a larger
     job: rung 91's mixers and their gates). *Recommend the perfect gas, disclosed*, since the charge moves the
     turbine's size, not a cycle number the page prints.
  3. **Which rows are held at their limit.** The blade only (D7's wording), or vane and blade both (rung 93's
     `try_limited_design` already does both). The vane does not turn, so it moves `I` only through the air it takes
     from the turbine. *Recommend both* — the vane is the first row to need air (rung 93: 989 K uncooled).
  4. **Cooling technology and metal year defaults.** Film cooling (Gauntner factor 1.0) and 1985 metals, rung 93's;
     both stay knobs. *Recommend these.*
  5. **Solid or hollow blades.** A cooled row a hollow shell at CR-165608's metal share (0.45 / 0.53 / 0.54 root /
     mean / tip of the outline), an uncooled row solid — or every row solid (simpler, but heavier than the real cooled
     blade, against P2's one-sided bar). *Recommend hollow-when-cooled.* P2's 1952 engines are uncooled ⇒ solid; P5 is
     cooled ⇒ hollow.
  6. **Who pays.** P5 (`Tt4` 1500 K) is where the charge bites. P2 at `π_c` 6 sits just over the blade limit
     (1171–1179 K over `π_c` 4–6), so the sensitivity run would pay a tiny charge — stated now, before any run.

## 8. BUILT, part 1 — the one-shaft design point (2026-12-23)

**Code:** `rust/src/charged_cooling.rs` (`try_charged_design`), beside the shipped cycle: `build_turbojet(…).run` is
untouched (D12) and no page view calls it yet. **Tests:** `rust/tests/rung112.rs` (17, half a second).

**Scored on the frozen bars: 229 HIT of 229.**

| | score | measured |
|---|---|---|
| P1 | 116 of 116 | default: thrust −6.03 %, TSFC −2.55 %, air 8.42 % of the compressor's |
| P2 | 16 of 16 | equilibrium gas, 1500 K, 3 → 4 stages: charged over uncooled thrust 0.9397 → 0.9287 |
| P3 | 9 of 9 | default, `k` 0.5 → 1: thrust +0.083 % |
| P6 | 18 of 18, twice | equilibrium gas, 1800 K lit to 2200 K: TSFC +3.81 %; 1500 K lit to 1900 K: thrust −1.84 % lit, −6.03 % dry |
| P10 | 52 of 52 | convection at 2400 K, the closest call, runs: 46.9 % of the air against the 50 % cap |

**What the score does not say.** The bars were sized by a hand route that shares § 3's modelling choices (§ 4's "what
a HIT cannot prove"). A full score says the code is the derivation, not that the derivation is an engine.

**Checks beyond § 4.1.**
- **The hand route on the model's own perfect-gas constants** (`scratch-archive/rung112/hand_on_model_constants.py`),
  six designs: air equal to 0.0001 points, blade speed to 0.01 m/s, thrust within 0.015 %.
- **The whole engine's energy** closes to 1e−6 of the fuel's heat on all five gases (120 designs). It is blind to the
  stages, so it checks them: dropping the heat half of the spin-up opened it to 7e−4, and charging tapped air the full
  compressor work opened it to 6e−5 (both tried, both caught).
- **A census** of 5 328 designs (three gases, `π_c` 2–40, 1000–2400 K, 1–6 stages, two technologies): no crash. The 131
  refusals are all an air cap, in words.

**Decided in code, not in § 3.**
- **A tap at its step.** Placing a tap on a whole compressor stage is a step inside the fixed point, which can alternate
  between two stages for ever (rungs 83–84's trap). After 12 passes a tap may only move UP the compressor. That always
  keeps D32's 2 %, but near a step the tap can sit one stage higher than the lowest that qualifies. Most passes seen: 21.
- **Backflow is checked at the converged point only.** A trial pass can put a tap briefly under its row's pressure; the
  first version refused there, on designs that settle.
- **No stage exit 2 % above the row** (a very weak compressor): the row takes compressor-exit air.
- **The stage knob runs 1 to 6** here (P2 needs 5).

**Cost:** a default design takes 3.8 ms on the equilibrium gas and 0.01 ms on the perfect gas, native. At D43's
tolerance it settles in 5–6 passes, and thrust sits within 1e−6 of the answer at a tolerance a million times finer.

**Gates of § 4.1 still open, because they need a flown engine or the page:** 7, 10, 11, 14, the parts of 6 about the page
switch, *Cool the turbine* and `P` = 1, and D37's refusal in 13.

**The gate, and what is owed on the Windows machine.** Built in a Linux container without PowerShell, so every test
program was run by hand, four at a time: 180 of 250 pass, `rung112` and every `sandbox*` program among them. The other
70 (169 tests: mostly the bit-for-bit oracles, the seat matrices, `cli_golden`, `fingerprint`, `visuals`) fail THE SAME
169 tests on the commit before this one (`2b118f5`), so they are this platform's, not this rung's. **Owed there:**
`rust\sandbox-wasm\build.ps1` (the page's behaviour is untouched, but the new source moves 8 bytes of its compiled
data, and a Linux build does not reproduce the committed page's bytes even from unchanged source), then
`rust\test-all.ps1`, then commit the rebuilt page. The browser check was not run here.

## 9. BUILT, part 2 — the one-shaft engine flown and in a slam (2026-12-24)

**Code:** `rust/src/flown_cooling.rs` (`FlownCooling`: `try_equilibrium`, `try_point`, `slam`), on part 1's turbine march
and rung 34/35's own closure. No page view calls it yet. **Tests:** `rust/tests/rung112_flown.rs` (13).

**Scored on the frozen bars.**

| | score | measured |
|---|---|---|
| P4 thrust sign | 6 of 6 | re-set against fixed: +16.6, +12.5, +6.6 % at 1200, 1300, 1400 K; −6.8, −13.5, −20.0 % at 1600, 1700, 1800 K |
| P4 TSFC sign | **0 of 6** | −1.87, −1.08, −0.42 %; +0.20, +0.20, +0.03 % |
| P4 size at 1600 K | **MISS** | thrust −6.8 % against −1 to −5 % |
| P4 fixed metal | 3 of 3 | over its limit by 75, 151, 226 K at 1600, 1700, 1800 K |
| P8 (a) step ≤ 0.3 %, every ratio on a 1240 K design | **0 of 45** | 0.78 to 1.94 % |
| P8 (b) zone ≤ 10 K, same designs | **36 of 45** | all nine misses at `π_c` 19.5, 15 to 16.3 K |
| P8 (a), the ratios on a 1500 K design | **9 of 45** | worst 0.79 % |
| P8 (b), same designs | 45 of 45 | worst 3.7 K |

**P8's row can be read two ways, so both are scored.** Its words put all three ratios on a design `Tt4` of 1240 K. The
measurement it was drawn from (O16, § 7) means the three ratios at 1500 K, and 1240 K as a fourth design at `π_c` 10. I
scanned the second reading first (`scratch-archive/rung112/p8_scan.txt`) and the first one after noticing
(`p8_scan_1240.txt`). (a) misses on both; (b) holds on one only, so **(b) counts as a MISS on the row as written.** At
`π_c` 10 / 1240 K the valve moves on a row that takes no air: no step and no zone in nine flights, counted in neither
score. One of the 1240 K scans' points (`π_c` 12.25, 20 km, Mach 0.3, 665 K) is refused in rung 34's own words, a gap
in today's subsonic solve and not the valve's.

**Why both missed: one mistake.** The estimates borrowed DESIGN points, which hold their pressure ratio. A flown engine
does not: air that skips the burner and the first rows holds the shaft back, and the pressure ratio falls.
- **P4.** At one pressure ratio the shares alone do what was predicted (TSFC +1.65, +1.43, +0.84, −1.01, −2.14, −3.34 %).
  The re-set engine's own pressure ratio (10.35 against 11.22 at 1600 K) undoes it (−3.53 … +3.52 %) and wins at every
  throttle. So below the design throttle re-setting the air gives more thrust AND burns less per newton.
- **P8.** The switched row's coolant warms to `Tt3`, so it needs up to 40 % more air, and `π_c` drops up to 2.7 %. The
  further the throttle is past the design's, the more air the row was taking and the larger both are, which is why the
  1240 K designs, switching at 1700 to 2210 K, do worse.
- The bars stay as frozen; the tests hold the scores as measured and the reason.

**The slam** (1100 → 1500 K, ramp 0.5). Fuel metered, the temperature overshoots: re-set takes 13.2 % of the air at the
peak (1698 K) and its metal stays at its limit; fixed peaks at 1756 K with its metal **177 K over**. Temperature
commanded, there is no overshoot and neither passes its limit.

**Decided in code, not in § 3.5.**
- **The turbine is searched on the stage work directly**, not on `pt5/pt4` with the work inside: at a known work the
  `η_t → e_t` conversion is closed form. Same root, one search fewer.
- **The vane law has its own search** (a secant on the vane's area) inside each share pass. Feeding it its last answer,
  as first built, diverged below choke: a standing `π_c` 2.4 design was refused at its own design point.
- **Where the valve leaves no steady state** (P8's zone) the search closes in on the jump from both sides and names the
  valve only when the two sides' valves differ.
- **Rung 33's two balances survive cooling.** At `π_c` 2 standing, the design itself is the unstable balance; the flown
  engine settles on the stable one, 2 % faster.

**Gates of § 4.1 now closed for one shaft:** 7, 8, 9, 11, 12 and D37's words in 13. Still open: everything two-shaft, the
fan, the afterburner in flight and the page.

**Cost, P11 (b)** (native, one core of this container; a single run):

| gas | steady point today | fixed air | re-set air | 176-point slam: today | fixed | re-set |
|---|---|---|---|---|---|---|
| perfect | 0.2 ms | 0.6 | 0.6 | 4 ms | 10 | 15 |
| thermally perfect | 6.9 ms | 17 | 31 | 0.26 s | 0.50 | 0.64 |
| reacting | 12 ms | 23 | 30 | 0.25 s | 0.66 | 0.93 |
| equilibrium | 0.48 s | 1.5 | **2.5** (up to 5) | — | — | — |

Steady means are over 600–1800 K (equilibrium: 900, 1500, 1800 K, the first uncooled). The browser was NOT timed: no
page view calls this yet. Scaled by the sandbox plan's own native-to-browser figures (§§ 10.2, 12) a thermally perfect
point is about a tenth of a second and its slam a few seconds; the equilibrium gas's 17-point running line would take
the better part of a minute. **To be put to the user before more is built on it.**

**The gate.** Linux container, every test program by hand: 179 of 249 pass, `rung112`, `rung112_flown` and every `sandbox*`
program among them. The other 70 hold 169 failing tests, the counts § 8 records for this platform before part 2. **They are
the same 169 tests** on commit `e9921af`, the one before part 2, and they fail with the same messages: apart from timing
lines, 69 of the 70 logs match line for line. The other, `slice_w_oracle`, matches when its tests run one at a time. Run
together, its two oracles race on the panic hook the file swaps (`slice_w_oracle.rs:404`), and an expected refusal can be
printed in place of the real message. No test's verdict changes.
**Owed on Windows:** as § 8 (`rust\sandbox-wasm\build.ps1`, `rust\test-all.ps1`, commit the rebuilt page).

## 10. BUILT — the one-shaft *Fly it* on the page, and D46's choice (2026-12-24)

**Code:** `rust/src/sandbox_cooled_fly.rs`, two settings on `FlySettings` (`cooling` off / re-set / fixed; `cool_line` point /
full), the *Turbine cooling air* knobs and table in `docs/sandbox/template.html`. **Tests:** `rust/tests/sandbox_cooled_fly.rs`
(7), twelve requests appended to the browser check, three checks in `browser.mjs`.

- **D46.** On the equilibrium gas with the air charged, `running_grid` answers with the reason instead of a grid, unless the
  whole line is asked for. The choice shows only on that gas. The whole line runs on its own worker, so a throttle move does
  not wait behind it or restart it, and going back to the point stops it.
- **Measured in a browser** (headless Chromium in this container, one run, re-set air): an equilibrium point 3.6 s; the whole
  line **47 s** with one throttle move made during it (§ 9 had estimated "the better part of a minute"); that move answered in 4 s.
- **The switch is OFF by default, which is NOT D14 yet** (ON since: § 21)**.** D14 (on by default) stands for the finished rung. Today the opening
  design flies two shafts, which are not charged, and the Design view does not charge either, so ON would refuse the page's
  first *Fly it*. It goes on when those are built.
- **Refused in words:** two shafts, an afterburner fitted, and the throttle slam (its march is built, § 9; its page view is not).
- **Fixed on the way:** the T–s chart read station 5 on station 4's fuel-air ratio, the same number until cooling air joins
  between them. On the reacting gas the nozzle's entropy rise read 1.05 J/(kg K) where 5.80 is right (put back once, the test
  catches it). Every engine without cooling air is unchanged.
- **The knobs of the cooling itself** (technology, metal, stages, loading, pre-swirl) stay at their defaults, stated on the page.

**Tests run (Linux container).** The 58 test programs that touch the page, the cooling or this file's code: 54 pass; `cli_golden`,
`rung104`, `slice_v_oracle` and `visuals` hold five failing tests, all five on § 9's list from before part 2. Browser build against
the native model: 508 of 508 requests. `browser.mjs`, its Windows paths and process commands swapped for Linux ones: 145 of 145.
The other programs were not rerun.

**Owed on Windows:** as § 8. The committed page was built in this Linux container, so `check.ps1`'s freshness check will call it
stale until `build.ps1` is run there.

## 11. BUILT, part 3 — the two-shaft design point (2026-12-24)

**Code:** `rust/src/charged_two_shaft.rs` (`try_two_shaft_design`), on part 1's march and fixed point, which now take any
stream and any number of shafts. No page view calls it yet. **Tests:** `rust/tests/rung112_two_shaft.rs` (10, half a second).

**P7, on the frozen bars: 18 HIT of 18 at the first run** (equilibrium / thermally perfect gas).

| | measured |
|---|---|
| (a) turbofan, TSFC against uncooled | +1.67 / +1.52 % at 1200 K, −5.12 / −4.67 % at 1800 K; one sign change, 1350–1400 K on both |
| (a) saving at 1500 K, fan against opening design | −1.20 against −1.91 %; −1.08 against −1.79 % |
| (b) opening design, TSFC at 1300, 1500, 1800 K | −0.53, −1.91, −5.10 %; −0.50, −1.79, −4.65 % |
| (b) opening design at 1500 K, thrust | −4.90 / −4.99 % |
| (b) opening design at 1500 K, air | 6.72 / 6.69 % of the core's, against 8.42 / 8.38 % on one shaft |

Every opening-design cell takes air in the LP turbine (0.03 % of the core's at 1300 K, 6.8 % at 1800 K), so none is vacuous. § 4's
"what a HIT cannot prove" holds here too.

**The shape of the opening design** (§ 3.3's hand figures in brackets): 1 + 4 compressor stages (1 + 4), the HP stage 0.853 of
the turbine's work (0.853), blades 363 and 107 m/s (363, 106).

**The hand route on the model's perfect-gas constants** (`scratch-archive/rung112/hand_two_on_model_constants.py`), six
designs: air within 3e-4 points, both blade speeds to 0.01 m/s, turbine-exit pressure to 1e-7, thrust to 2.5e-4 (that
route's rounded gas constant; the uncooled engines show the same).
- **It first disagreed, and the reason is worth keeping.** That route expands every rotor at one polytropic efficiency; § 3.3
  holds two, split on the uncooled design. The turbine-exit pressure moves by 0.05 % on the opening design and 0.2 % on the
  bypass-6 turbofan, and the fan's thrust by 0.08 %. Re-marched on § 3.3's rule the hand pressures land on the model's. So the
  efficiency rule § 3.3 calls CHOSEN is worth that much.
- **One hand case had never converged** (1500 K, 2 stages, no spin-up): its tap sits on a compressor-stage step and
  `hand_two_shafts.py` stops silently after 400 passes. The new script checks convergence. § 3.3's 2 358-cell count was made
  without that check; P7's bars rest on none of it.

**Other checks.**
- Part 1's one-shaft designs did not move: 225 designs dumped at full precision before and after, identical.
- The core's energy closes to 1e-6 on all five gases, with and without a bypass stream.
- With a fan ratio that gives every wheel equal work (3.86) the split turbine is part 1's one-shaft turbine: identical with
  no air, 1.1e-4 apart in pressure at 3 % (the efficiency rule again).
- A census of the knobs (perfect and thermally perfect gas) on designs today's page runs: 2 393 run and settle (25 passes at
  most), 211 are refused in words, none crashes. The one new wall: a turbofan near its limit today cannot also pay for its
  cooling air (130).

**Decided in code, not in § 3.3.**
- **A fan ratio at or above the whole compressor's is refused** (81 of the census): the HP compressor would have no work. Today's
  lumped Design view runs a turbofan there; with the switch on it will not.
- **A bypass stream with a fan ratio of 1 is refused**, in *Fly it*'s own words.
- **Where no row needs air the lumped design is returned**, so stations 25 and 45 are reported only on a charged design.

**Gates of § 4.1 now closed for the two-shaft design point:** 2 to 5, 9, 12 and D42's refusal in 13. **Next:** this engine in *Fly it*
(D38's throats, rung 104's law by D44, rung 111's charts), then the Design and Engine views, then D14's switch ON.

**Tests run (Linux container).** The 29 programs this change can reach (`rung102`, `rung109` to `rung112*`, every `sandbox*`,
`visuals`, `cli_golden`, `claude_md_reference`): 27 pass. `cli_golden` and `visuals` hold one failing test each, on § 9's list, and
fail with the same digits on the commit before. `cli_golden` stops at its first difference, so the three turbofan panels were
compared between the two builds directly: byte-equal. The other programs were not rerun.

**Owed on Windows:** as § 8. The committed page was not rebuilt: no page reply moves.

## 12. The Windows gate run: §§ 8 to 11's debt is paid (2026-12-24)

**The whole gate passes on Windows:** 255 of 255 programs, 3 329 tests passed, 0 failed, 13 ignored, on commit `aa8a084` with
Rust 1.100.0 (GitHub run 51637510068, `windows-latest`). So **the 169 tests that fail in the Linux container (§§ 8, 9) are that
platform's**, as § 8 said; none of them fails here.

- **The page is rebuilt on Windows** (`cba71b8`). It was built on one Windows PC, and `check.ps1` on GitHub's machine built the
  same bytes. The browser checks pass on it.
- **The PC that built the page** also ran 186 of the 255 programs, all passing; the run was then stopped as a repeat of GitHub's.
- **`test-all.ps1` needed a fix** (`aa8a084`): Rust 1.100's cargo writes test programs to `target\release\build\*\*\out`, not
  `target\release\deps`, and the script's pruning step stopped on the missing folder.
- **From now on every push runs this gate** (`.github/workflows/windows-gate.yml`, about 67 minutes), so a rung built on Linux
  no longer owes a Windows run. It still owes the page: a Linux build gives other bytes, so the gate fails until `build.ps1` is
  run on Windows with the pinned Rust and the page committed.

## 13. BUILT, part 4 — the cooled two-shaft engine and the turbofan in *Fly it* (2026-12-24)

**Code:** `rust/src/flown_two_cooling.rs` (the solve; its header holds the equations), `rust/src/sandbox_cooled_fly.rs` (the page).
**Tests:** `rust/tests/rung112_two_flown.rs` (8, one second), two more in `rust/tests/sandbox_cooled_fly.rs`, nine requests on
the browser check, two checks in `browser.mjs`. **No prediction of § 4.2 scores here**: they fly one shaft, or the rigs.

**What is new in the physics.** § 3.5's three throats, each on the gas that has reached it: vane 1 the burner's gas (D39), the LP
turbine that and the HP rows' air (D44), the nozzle everything. Each shaft pays for its own compressor from its own wheels, less
its own blades' spin-up. The throats are the COOLED design's (D38). The charts are rung 111's.

**Measured**, opening design on the equilibrium gas at its own flight, against the same engine cooled for free:

| throttle | re-set air: air, thrust, TSFC | fixed air: air, thrust, TSFC, hottest row |
|---|---|---|
| 1100 K | 0.44 %, +8.3 %, −3.6 % | 6.72 %, −5.7 %, −1.2 %, inside its limit |
| 1500 K (design) | 6.72 %, −4.5 %, −2.4 % | the same |
| 1700 K | 12.0 %, −16.9 %, −2.4 % | 6.72 %, −4.1 %, −2.7 %, 157 K over |

- **Below design the re-set engine makes MORE thrust than the free one.** Its throats were sized with the air passing through;
  give the air back and both shafts run faster (HP 0.888 against 0.838 at 1100 K).
- **A turbofan with fixed air burns more per newton at low throttle** (bypass 6, 1100 K: thrust −10.2 %, TSFC +3.6 %).
- **HP vane law with cooling: it runs** (D39 said it would). It moves the thrust by 0.006 to 0.27 % on four points.
- **The opening design's valve has a gap** near 1740 K at cruise, where no steady state exists (D37), refused in words.
- **Fixed air can end the running line.** Bypass 6, design 1800 K, 2 stages, no pre-swirl help, standing: 1050 K runs, 1000 K
  cannot keep itself running.

**An older branch had built the same part** (`claude/nifty-fermat-dm24ew`, forked before part 2). Its solver was ported onto this
line's march, not merged, and then used as a check. The two share the shape of the solve, so this is NOT an independent route.
976 points (4 gases, bypass 0 and 6, 2 and 3 stages, both air settings, two flights, 750–2000 K;
`scratch-archive/rung112/two_flown_compare.rs`): 945 run in both, the same 31 are refused in both. Thrust agrees to 2e-9
on the three table gases.
- **On the perfect gas they differ by up to 3.7e-4, and the reason is a convention.** The taps are placed by the design's own gas
  (D36). This line carries a tap to the fly gas as a compressor STAGE, that branch as a share of the pressure rise; the two part
  when the design gas and the fly gas differ. With the taps off, 310 perfect-gas points agree to about 1e-12.

**The checks that do not lean on that branch:** the design comes back (every gas, bypass 0, 2 and 6, both air settings; 1e-8 fixed,
3e-5 re-set, the share tolerance); throats and both shafts, tapped air included, redone from the outputs to 1e-8; Newton against a
nested search; a design that needs no air is today's engine bit for bit; nothing jumps where the first row starts to need air.

**On the page.** Two shafts now fly with the air charged, with rung 111's two charts and both stall margins. **D46 is not applied
on two shafts:** its reason was the wait, and here an equilibrium point took 0.5 s and the whole line about 2 s in a browser (one shaft:
3.6 s and 47 s). So the line draws itself and the choice stays hidden. A share just above zero is compared absolutely in
`check.mjs` (1e-11 of the engine's air): relative, 1.6e-13 of the air read as 1.2e-9.

**Not built then:** the cooled slam (since: § 15), an
afterburner with cooling, the Design and Engine views, D14's switch ON (since: § 21). The two-shaft HP vane law with a fan stays refused.

**Tests run.** GitHub's Windows gate on the build commit (`0bef2cd`, run 51672102819): every program passes but `sandbox_page` and
`sandbox-browser`, which saw the page of the commit before. The page committed next is that run's own build. In the Linux container
the 36 programs with a fan, the cooling or the page: `cli_golden`, `rung104` and `visuals` fail there and pass on Windows (§ 12).

## 14. BUILT, part 5 — the *Design* and *Engine* views (2026-12-24)

No new physics: §§ 8 and 11's design points, reached from the page. `Settings` gains the switch (`cooling`, off) and the knobs
of D21, D23 and D25 (`cool_stages` 3, `cool_loading` 2, `cool_pre_swirl` 0.5); *Fly it* reads the same three.

**Which engine.** Two shafts whenever *Fly it* flies two (bypass above 0 or a fan ratio above 1), so D38's return holds. One
consequence is said on the page: at bypass 0 the fan ratio did not move the design point, and charged it does, because it
splits the shafts. The afterburner is charged on one shaft and on two without bypass air; its "unlit" twin is the cooled engine.

**Measured**, equilibrium gas, against the same design cooled for free:

| design | thrust | TSFC | air |
|---|---|---|---|
| one shaft (fan ratio 1) | −6.03 % | −2.54 % | 8.42 % |
| the opening design (two shafts) | −4.90 % | −1.91 % | 6.72 % |
| bypass 6 | −4.84 % | −1.20 % | 5.98 % |
| the opening design, afterburner lit | −1.56 % | +1.77 % | 6.72 % |

Lit, the charge costs fuel per thrust as well: the afterburner burns fuel to reheat the whole, cooler stream.

**The fan's best ratio and chart** are asked for after the run, one bypass ratio at a time, so a slider never waits for them.

**The Engine view** draws the design's own turbine stages, the two compressors (each sized by rung 85 on its own duty, counts asserted
equal to the ones the taps sit on), and one stream per row that takes air, from its tap. Stated there: with bypass air the drawn
low-pressure stages turn with the fan's shaft, though that compressor sized alone would turn faster (13 799 rpm against 5 320 at
bypass 6), so on that shaft it would need more stages than are counted. "Every loss at ideal" switches the charge off.

**Design against *Fly it*, a tolerance.** The two settle the same shares from different first taps and stop inside D43's 1e-6: at
three stages the thrusts are equal, at four they differ by 7e-7. The gate's bar is 2e-6.

**Checks.** Off, all 516 earlier native replies are byte-identical; on three designs, on `run` and `cutaway`, also
with the three knobs moved. Over 3 360 charged designs (5 gases, `π_c` 2–60, fan ratio 1–4, bypass 0–4) the split's assertion never
fired. That grid found one raw model message on one shaft (`π_c` 25 at Mach 2: the air asked for leaves too little gas to drive the
compressor), now a refusal in words. A design needing no air is the
uncooled one number for number. The mixed-in air closes stations 41 and 5 from the reply alone. The chart's best beats a 60-point
grid. The browser check holds every drawn row, stream, share and shaft speed to the native reply.

**Not built then:** the cooled slam on the page (since: § 15), an afterburner with cooling in *Fly it* (since: § 19), D17 (the Burner's nozzle reading; its fuel and
NOx flows are the uncooled engine's too, both said on that view), D16, D28, D40, D41, and D14's switch ON (since: § 21), one page constant (`COOLING_OPENS`) that waits for the user.

## 15. BUILT, part 6 — the throttle slam, on two shafts and on the page (2026-12-26)

**Code:** `FlownTwoCooling::{try_instant, slam}` in `rust/src/flown_two_cooling.rs` (bypass 0; the one-shaft march is § 9's);
`rust/src/sandbox_cooled_slam.rs` (the page, both engines). **Tests:** `rust/tests/rung112_two_slam.rs` (6),
`rust/tests/sandbox_cooled_slam.rs` (3), one unit test, 13 requests on the browser check, 3 checks in `browser.mjs`.

**The instant.** Both speeds are given, so nothing balances: rung 40's flow closure (rung 43's on metered fuel) with the air
taken out of the compressor's exit, § 13's three throats, and each shaft's surplus power turning its rotor. The exit-air valve is
a state (D35, D37): it carries from step to step. **The fuel is the burner's share**: `f · (1 − Σε) · ṁ`. The fuel schedule runs between
the cooled engine's own two steady fuel flows, and the fuel walls are read on the burner's mixture.

**Measured**, the page's opening slam (1100 → 1500 K in 0.5 τ, cruise, thermally perfect gas), fuel metered:

| engine | cooling air | hottest gas | most air | hottest metal over its limit | 95 % of the thrust step | lowest flow coefficient |
|---|---|---|---|---|---|---|
| one shaft | free (today) | 1756 K | — | — | 1.38 τ | 0.814 |
| | re-set | 1698 K | 13.2 % (8.4 % at the end) | 0 | 1.52 τ | 0.878 |
| | fixed | 1756 K | 8.4 % | 177 K | 1.38 τ | 0.814 |
| two shafts | free (today) | 1738 K | — | — | 1.32 τ | 0.828 (LP) |
| | re-set | 1698 K | 11.3 % (6.7 % at the end) | 0 | 1.44 τ | 0.891 (LP) |
| | fixed | 1738 K | 6.7 % | 175 K | 1.32 τ | 0.827 (LP) |

- **Re-set air holds the metal through the whole overshoot and also lowers it**, by 58 K on one shaft and 40 K on two.
- **It moves the engine further from stall.** The cooled engine's cold end takes almost no air through throats sized for it, so it
  starts faster (§ 13).
- **Its effect on the time depends on the throttle.** With fuel metered it takes 0.12 to 0.14 τ longer to 95 % of the thrust step: the
  overshoot that hurries the shaft is smaller. With `Tt4` commanded it is quicker, 2.36 against 2.70 τ on one shaft and 2.20
  against 2.50 τ on two. Each time is of the engine's OWN step, and the re-set one is smaller (it starts higher and ends lower than
  today's), so these compare timing, not thrust.
- **Fixed air is today's slam in shape** (same peak, same timing, same stall distance) with the metal 175 K over its limit at the
  peak. With `Tt4` commanded there is no overshoot and neither setting passes the limit.
- **A caution that belongs to the reading:** the metal is worked out as if it answered at once. Its own warm-up time is rung
  37's clock, not in this engine, so a short overheating reads worse than it is. The page says so.
- **The page's cost, P11 (b)'s slam** (this container, WebAssembly in Node, 176 points, table gases): one shaft 0.3 to 0.5 s against
  0.06 to 0.14 s uncooled; two shafts 0.9 to 1.9 s against 0.6 to 1.1 s.

**The older branch's two-shaft slam as a port check** (`claude/nifty-fermat-dm24ew`; the same shape of solve, so NOT an independent
route): 96 slams, 9 696 points (4 gases, both air settings, cruise and standing, three moves, both throttle modes). The table gases agree to 2.2e-10; the perfect
gas to 2.8e-5, § 13's tap convention again.

**The checks that do not lean on it:** a design that needs no air slams as today's engine (bit for bit on one shaft; on two the
steady ends come from a different solver and agree to 1e-8); both steady ends are *Fly it*'s own points and their fuel is that
view's TSFC times thrust; the march settles on the end; half the step moves
the peak by 1.5e-4 K and the thrust by 1e-6.

**Stops, from 2 160 perfect-gas slams** (3 designs, 3 flights, 5 moves, 4 ramps, both modes, both engines, cooled two thirds): no
panic on the cooled engine and no raw message without a kind. Four cooled two-shaft cuts first read "other": rung 40's closure
words a flame-out as a bracket that failed. They are named a flame-out where the temperature commanded is within 2 % of the
compressor's exit. The cooling itself never ended a run there or in 576 hotter slams (the fuel wall comes first), so its own kind
of stop is a safety net with a unit test. The same census found **an old fault: 16 UNCOOLED one-shaft slams ended in a
panic** (rung 34's equilibrium does not bracket). **Fixed 2026-12-27:** a steady end with no running point is refused in words that
name the end, as on two shafts; all 571 page-check replies are byte-identical.

**The other slam crashes, FIXED 2026-12-27.** 4 000 random slams (3 000 on one shaft, wide knobs) still panicked 72 times: at a solver's
TRIAL point, not at the engine's. None does now, nor do 1 500 more aimed at two shafts on the table gases. What was changed:

- **The rich wall (47).** The two-shaft closure's highest trial flow is barely heated, so reaching a hot `Tt4` there needs more fuel than the air
  can burn. The search now comes down to a flow that burns lean (`hp_wall_rescue`), and most of these slams RUN.
- **The HP face off the gas tables (10):** the same repair; its flow reads as past the HP map's wall.
- **One shaft near 454 K (5):** the turbine search's deepest expansion left the tables. It now starts inside them; all five ends are below
  idle and say so.
- **Designs that do not run (10):** a fan asking at least the whole compressor's pressure ratio, or next to no thrust, is refused in words.

**The rule held to:** of 2 200 random two-shaft slams, the 1 545 that run start and end on *Fly it*'s points (thrust to 1e-7), and none is refused
where *Fly it* runs, but for one named limit: the closures search up to 2.5 times the design's corrected airflow, and hot of a cool design
the engine draws more. Those are refused in words that say it (54 of the 2 200).

**Wider still** (three seeds, about 3 300 slams: ends from 180 K, all three maps, the HP vane's reaction law, every efficiency): 20 more in the first
seed, from the same faults on the turbine's other two solves and a design whose gas reaches the nozzle too weak. Fixed; none panics now. Beside
the flow limit, 2 are refused where *Fly it* runs (OPEN): near 500 K at about half speed, with the vane's reaction law on, below where the slam's
search looks. The page's own check started a slam at 400 K to see a refusal; that was this crash (the engine turns there, making drag): now 300 K.

**A wrong answer found on the way, also fixed.** The two-shaft balance has a second root near a tenth of design speed, which the shafts run away
from. Standing still it still makes a little thrust, so rung 40's search could return it and a slam started or ended there (6 of the 5 500
random slams before this change). The slam now checks that a steady end holds its speed when nudged. Only the slam checks: rung 40 is unchanged.

**The cooled slam** (about 10 000 random ones, over four seeds) had three more, fixed the same way: a metered-fuel trial past the tables'
4000 K, a cooled design without thrust, and rung 39's efficiency search not settling. **Left as it is:** on one shaft with re-set air a few settings take 10 to 40 s before saying the cooling did not settle. On the
reacting gas these filled gigabytes with remembered mixtures; the memory is now bounded, the time is not.

All 585 page-check replies are byte-identical. Tests: `sandbox_two_slam.rs`, `sandbox_transient.rs`, `sandbox_cooled_slam.rs`, `rung4.rs`.

**Off is off:** all 558 earlier native replies, 42 slams among them, are byte-identical to the build of the commit before.

**Not built then** (*Controls* since: § 16; *Size the blades*: § 17): an afterburner with cooling in *Fly it* (since: § 19), D17, D16 (*Controls* and *Size the blades*), D28, D40, D41, D14's switch ON (since: § 21), the
turbofan's slam (rung 114). Then the score of what is left of § 4, the spec, and CLAUDE.md's row.

## 16. Part 7 — the *Controls* engine charged (D16's first half, D41; 2026-12-27)

**Code:** `rust/src/charged_rig.rs` (the rig's cooled design run and the instant's own shares), carried by `TwoSpoolEngine.charged`
through rung 91's two closures (`turbine_cooling.rs`), and the *Controls* view (`sandbox_controls.rs`, the page). **Tests:**
`rust/tests/rung112_rig.rs` (5), `rust/tests/sandbox_controls_charged.rs` (5), 14 requests appended to the page's check list, 2
checks in `browser.mjs`.

**What it is.** The *Controls* / *Size the blades* engine's four throats are sized on its cooled 1500 K design (D38). Its HP turbine is
one stage: a vane row and a blade row, both fed from the HP compressor's exit. **Re-set**, each trial point of the instant's solve finds
the two shares that hold each row's metal at its limit; **fixed** holds the design's shares. The blades' air is spun up by the shaft (loading and
pre-swirl are knobs). Where the metal needs no air the uncooled closure answers. Your own two share knobs are ignored while it is charged (D41).

**Scored, bars frozen in § 4, four map shapes (flow/press, press/flow, tilted, flat-lp):**

| claim | bar | measured | verdict |
|---|---|---|---|
| P9: peak total share, opening fuel slam, re-set | 7.4–7.6 % moved by −0.2 … +1.0 points, under the caps | 7.57, 7.65, 7.64, 7.47 % | **holds** |
| P11 (a): the re-set slam's time over the fixed one's, native | ≤ 8× | 5.7, 5.1, 5.2, 4.9× | **holds** |

P11 (a) is one run of this container (43–50 ms against 9 ms); the test's own bar is looser (20×) so that a busy machine does not fail it.

**Measured, the opening slam** (1000 → 1400 K in 0.5 τ, no limiter):

| cooling air | hottest gas | most air, vane + blade | hottest metal over its limit | lowest LP / HP flow coefficient | 95 % of the thrust step | final steady thrust |
|---|---|---|---|---|---|---|
| none | 1695 K | — | — | 0.736 / 0.861 | 1.40 τ | 615.1 N |
| charged, re-set | 1678 K | 7.6 % (4.0 % at the end) | 0 | 0.785 / 0.895 | 1.42 τ | 610.2 N |
| charged, fixed | 1695 K | 5.7 % | 88 K | 0.736 / 0.862 | 1.40 τ | 587.8 N |
| rung 91's knobs at that design's 3.55 + 2.12 %, engine not resized | 1708 K | 5.7 % | 86 K | 0.700 / 0.851 | 1.44 τ | 546.3 N |

- **The last two rows are the same air.** On an engine sized for it (fixed), the stall distance is the uncooled engine's; on hardware sized
  without it (rung 91), both compressors move toward stall and more thrust is lost. Rung 91's "dear in surge margin" is about air
  ADDED to a finished engine, not about cooling as such.
- **Re-set repeats § 15's result on this engine:** the metal held, a cooler peak, further from stall. Thrusts are per kg/s of design airflow.

**Trap 1 holds:** the metal cap with re-set air is refused before the model is asked anything (counted: no equilibrium solve). With the air fixed the
cap works. **The air can stop a run:** poorly cooled 1950 metal, 1000 → 1750 K, needs more than 25 % for the vanes partway; the stop has its own
words. **Off is off:** 570 of the 571 earlier native replies are byte-identical; the other is the list of default settings, which gained the three new keys.

**Smoke:** 28 settings (every limiter, lever, load, governor and table) × both ways of holding the air run, and stop only where the uncooled run stops too. 720
random settings: no panic, no point that cannot be re-read, no metal over its limit under re-set. (One run stopped for an unknown cause, as did its uncooled twin.) Among those
random settings 5 stopped too rich where the uncooled twin ran on, some with the air held: the air taken leaves the burner less to burn in.
A design needing over half the compressor's air was first worded by that cap; the row's own 25 % cap now speaks first.

**Browser build** (Linux, Node and headless Chrome): all 585 replies within the page's existing bars; the re-set slam took 110 ms in the worker.

**Not built then:** *Size the blades* (the rest of D16; since: § 17), *Cool the turbine* (D28, D40; since: § 18), an afterburner with cooling in *Fly it* (since: § 19), D17 (since: § 20), and D14's
switch ON, which waits for them.

## 17. Part 8 — *Size the blades* charged (D16's second half; 2026-12-27)

### 17.1 The equations — written before the code

**The engine** is § 16's: the *Controls* rig, its throats cut to its cooled design, here with this view's own pressure ratios, design `Tt4`
and gas. What is new is a STEADY solve that a stage-by-stage compressor (rungs 55/56) can sit in; § 16 found its steady points on the transient
plant, which has no stages. At a throttle `(Tt4, f)`, with `ε₁, ε₂` the vane and blade air per kg of HP-compressor air:

```text
shares   re-set: ε = the metal's need at (Tt4, f, Tt3)     fixed: the design's
gas      G = (1 − ε₁ − ε₂)(1 + f)                           the air the turbines take skips the burner
spin-up  q = (1 − k)·U_d²·ν_H²                               the blades turn with the HP shaft
HP shaft h3 − h25 = η_m·[(G + ε₁)(h41 − h44) − ε₂·q]
LP shaft h25 − h2 = η_m·(G + ε₁ + ε₂)(h45 − h5)
mixer 2  (G + ε₁)·h44 + ε₂·(h_c(Tt3) + q) = (G + ε₁ + ε₂)·h45
face     m = A4·π_b·π·MFP4·√(Tt_face/Tt4) / ((1 + f)(1 − ε₁ − ε₂))   the vane meters burner gas; the compressor passes more
```

*Why they hold.* Two choked-throat relations and two shaft balances, each on the gas that has joined by then (rung 91), plus the rotor's bill for
its own air. The face flow is the only place the compressor sees the cooling, so rungs 39's and 55's speed searches run unchanged on it.

**The second gas.** The view offers the thermally perfect gas. Its hot section is one fixed mixture on the same enthalpy zero as the air, which
is already how the burner balances it, so both mixers hold on it as written: enthalpy conserved, no re-reaction (D9).

**Off** = today's solver. **No air at a point** (re-set, cold) = rung 39's own body on the cooled throats.

### 17.2 Predictions — written before any run

| # | claim | bar |
|---|---|---|
| Q1 | The SIZING does not move: stage counts, blade speeds and redlines, charged or not | bit for bit, both gases, all shapes |
| Q2 | The steady solve and § 16's transient plant are two routes to one engine | 1e−7 on both speeds, thrust, shares |
| Q3 | At part throttle (900 K) re-set, the HP shaft turns FASTER than the uncooled engine's: the air the design set aside goes back to the burner | sign, 5 map shapes |
| Q4 | At 900 K fixed, both shafts are within 1 point of the uncooled engine's speeds (§ 16: "the uncooled engine's" stall distance) | 5 map shapes |
| Q5 | No redline verdict on the lever chart changes with the charge at the opening settings | the opening grid, both ways |

### 17.3 Results

`rust/src/charged_steady.rs` (the solve), `rust/src/sandbox_blades.rs` (the view); gates `rust/tests/rung112_steady_rig.rs`,
`rust/tests/sandbox_blades_charged.rs`. **5 of 5.**

| # | result | |
|---|---|---|
| Q1 | bit-identical sizing, both gases, 5 shapes, both modes | holds |
| Q2 | worst gap 7.3e−12: both modes, 3 vane-law pairs, 4 maps, 5 throttles | holds |
| Q3 | HP shaft 74.6 → 78.2 % of design at 900 K; about 3.6 points on every shape, the LP shaft about 1.5 | holds |
| Q4 | within 0.3 points with the vanes at design, 0.8 with the lever moved | holds |
| Q5 | no verdict changes at the opening settings | holds |

**What the view shows** (opening engine, LP lever, 900 K):

| | uncooled | re-set | fixed |
|---|---|---|---|
| LP shaft, lever moved, % of design | 133.2 | 122.7 | 134.0 |
| vane travel | 1.683 | 1.302 | 1.693 |

The design's metal takes 3.55 % of the air for the vanes and 2.12 % for the blades. Re-set, that falls to 0.18 % at 1050 K and to nothing by
975 K, so the HP turbine gets gas the design set aside: its shaft slows less, the LP compressor sits nearer its design flow, and the
lever has less to undo. Fixed, the same share leaves at every throttle, and it cancels against a throat cut for it.

**Q5 is about the opening settings only.** On two other shapes the LP lever's verdict does change, both re-set: at 900 K on the tilted map and
1125 K on the steep one it goes from "passes it" to "under".

**The solve, and what it met.** Three things gave a false answer on designs near the 25 % a row may take (found by random designs, not the grid).
(1) Re-set, hotter cooling air asks for more of itself, which leaves the compressors less work and a cooler `Tt3`; there that answer is stronger than
one for one, so plain passes swing for ever. The step is now divided by one minus the answer. (2) Such shares magnify the inner loop's last
digits to just above the 1e−12 bar; the outer loop takes rung 110's rounding-floor stop. (3) A trial pass can
overshoot to a `Tt3` past the metal's limit, where no air is enough, although the engine itself runs: one design ran at 1471 K and 1274 K and was
refused in between, in words that sounded physical. A failed trial now only halves the step back to the last good pass. None of the three moves an
engine that already settled beyond its bar. Such words, or a solve that gives up, now fail the random test. In 2000 random designs every
throttle refused only when charged is below idle.

**Refusals only when charged** (400 random designs: 33 re-set, 30 fixed): at the design, more than 25 % for a row,
compressor air as hot as the metal's limit, or too little pressure left at the nozzle; at a throttle, only below idle.

**Cost, native, a lever throttle:** perfect gas 3 → 22–38 ms (every row's vanes 50 → 155–225 ms); thermally perfect 37–117 → 160–585 ms.

**Not built then:** *Cool the turbine* (D28, D40; since: § 18), an afterburner with cooling in *Fly it* (since: § 19), D17 (since: § 20), and D14's switch ON (since: § 21).

## 18. Part 9 — *Cool the turbine* charged (D28, D40; 2026-12-27)

### 18.1 The equations — written before the code

No new balance: § 17.1's engine, with the shares set three ways. This view always charged its cooling air (rung 93); what it left out is the
power that brings the blades' air up to the wheel's speed (D28), and it cut its throats for an engine that needed no air (D40).

```text
the sweep       ε = the metal's need at (Tt4, f, Tt3)       re-set at each burner temperature
the knob form   ε = yours, held; the hottest Tt4 at which both metals hold
the bare engine ε = 0 on the SAME throats
redesigned      § 16.1's cooled design at each Tt4: its throats are cut to itself
spin-up         q = (1 − k)·U_d²·ν_H²,   U_d² = Δh_HP/ψ
```

**Which design sets `U_d`** (nothing above said): the one the throats were cut to, because the blades are the same hardware as the vanes.
- *Sized cooled at design* (the default): the 1500 K design whose metal sits at its limit. Your own shares fly on it; they do not re-cut it.
- *Sized uncooled* (rung 93): the uncooled 1500 K design, `Δh_HP = (h3 − h25)/(η_m(1 + f))`.

*Consequence, to be said on the page:* sized cooled, the technology, the year and the life now cut the engine as well as setting its metal's limit.

**Reduce, by dispatch:** `k = 1` with rung 93's sizing calls rung 93's own functions, bit for bit; redesigned engines at `k = 1` likewise. The
new path at `k = 1` is checked against rung 93 separately, or the dispatch could hide a jump.

### 18.2 Predictions — written before any run

P5's 24 cells (§ 4.2, frozen 2026-12-08), and:

| # | claim | bar |
|---|---|---|
| S1 | On the default settings, the new sizing and the spin-up move experiment 19's hottest burner temperatures only a little | each of the 4 technologies, and no air at all, by < 25 K; the order kept |
| S2 | The spin-up RAISES the hottest burner your cooling allows: the metal is held on `Tt3` (D26), and an HP shaft that also spins up its blades' air compresses less, so its cooling air arrives cooler | sign, 4 technologies, on the uncooled sizing, `k` 0 against 1 |

### 18.3 Results

**Code:** `rust/src/charged_fixed.rs`, `rust/src/sandbox_cooling.rs`, the step in `rust/src/charged_steady.rs`. **Tests:** `rung112_fixed_rig.rs` (7),
`sandbox_cooling.rs` (16), 15 requests on the check list, 2 checks in `browser.mjs`.

**Reduce.** 574 replies (every technology, map shape, turbine law, framing) with uncooled throats and `k = 1` are the old ones byte for byte. The new path
forced there instead: 1.2e-12 from rung 93. The default engine is *Controls*' charged one to 1e-7 at both ends of its move.

**P5: 21 of 24.** (a) all 18, (c) and three of (d)'s four technologies hold. Missed: (b) convection at 1400 K (−0.156 %) and 1600 K (+0.237 %), which go the way
film goes; (d) coated crosses at 1931 K, not 1875 (+56 K). *Why:* the air gap between this engine and a fresh one follows the cooling air's temperature,
and every crossing is where the two `Tt3` are equal. A fresh design's is always 709.8 K. An engine cut with its air starts level with it at 1500 K and
heats its own coolant as it runs hotter, whatever the technology. Cut uncooled it starts far cooler, so it crosses late: the
prediction read a slope off one sizing and used it on the other. The spin-up lowers `Tt3` by ~4 K, and coated's climbs only ~6 K per 100 K there, hence 56 K.

**S1 and S2 hold.** Hottest burner at 5 % / 3 % air, rung 93 → this view: convection 1421.9 → 1399.9 K, coated 1512.0 → 1488.2, film 1637.6 → 1614.2,
transpiration 1709.5 → 1686.9, no air 991.0 → 996.3. The full spin-up alone, on uncooled throats: +1.50, +2.14, +3.16, +3.87 K.

**The solve gave up on an engine that runs** (16.2 % / 13.5 % air held on uncooled throats at 1911.9 K, found by a hunt over random knobs). `Tt3`'s own step used a response measured from two passes, in which the
shaft's speed and the efficiencies had moved too. Misread once, it crawled for all 200 passes. Rules bolted onto the scalar step fixed that
engine and lost others, so the step is now Broyden's on all four numbers together. The stop test is the old one: no other view's reply
moved by more than 1.6e-11. 14 400 random points (13 161 ran) and 450 knob forms on three fresh seeds: no give-up, every refusal is "more than a quarter for one row".

**The knob form's end.** Throats cut for a heavily cooled engine have no point for a bare one far past its design; the search now stops at the hottest burner it solves at.
Rung 93's engine is searched so too: the old search failed whenever 2400 K did not solve, so only such "no answer" replies can differ.

**Not built then:** an afterburner with cooling in *Fly it* (since: § 19), D17 (since: § 20), and D14's switch ON (since: § 21), which waits for them (§ 16).

## 19. Part 10 — the afterburner on the cooled engine, flown (2026-12-28)

### 19.1 The equations — written before the code

§ 3.5 (g)'s line, made exact. Only what stands BEHIND the turbine changes: the closure, vane 1, the rows, the taps and the shafts are §§ 9 and 13's.
Per kg of compressor face air, `f5 = f·(1 − Σε)` all the main fuel, `f7` both fuels:

```text
duct      Mach 6 from  ṁ(1 + f5)√Tt5 / (A6·pt5)                  every cooling stream has joined: the duct passes the whole gas
burner    (1+f5)·h(Tt5,f5) + η_AB·(f7 − f5)·h_PR = (1+f7)·h(Tt7,f7)       rung 102's, on the DILUTED gas: more oxygen, more fuel
nozzle    ṁ(1 + f7) = A8·ρ9·V9 behind pt7 = π_fh·π_R·pt5         one relation, choked or not (§ 13's), with station 7 in 5's place
```

- **Hardware from the COOLED design (D38):** `A6` from its station 5 at the `M6` knob, the dry throat its own `A8` over `π_fh`.
- **The arriving mixture** is the last mixer's, not the burner's (§ 14's rule).
- **The search.** The residual "passes less arrives" still falls as the turbine works harder: `pt7` falls, and a colder station 5 needs more
  fuel. A trial the duct or the oxygen refuses lies past the root (too much work), a gas already hotter than `Tt7` before it. The answer must
  close the residual, or the refusal is the answer.
- **Matched:** the dry point, continued from its own station 5; the area is an output. Nothing in the core can move.
- **Reduce, by dispatch:** a state where no row takes air is rung 102's flown engine on these throats (Part B on one shaft, Part C's on two).

**Refused, as before:** the slam, a fan, the vane law, and on two shafts the equilibrium gas and an unlit throat off its dry size.

### 19.2 Predictions — written before any run

Thermally perfect gas, the opening design, its own flight; one shaft and two; `Tt7` 1700, 1900 and 2000 K unless said.

| # | claim | cells |
|---|---|---|
| B1 | Matched, re-set air: fuel per thrust is ABOVE the free-cooled engine's (P6's sign, flown), throttle 1500, 1600, 1700 K at `Tt7` 2000 K | 6 |
| B2 | The cooled gas leaves the turbine colder, so lighting it needs a WIDER nozzle than the free-cooled engine's: matched throat ratio larger, throttle 1500 and 1700 K | 12 |
| B3 | So a nozzle HELD at its dry size hurts more: lit over unlit thrust is LOWER than the free-cooled engine's, throttle 1500 K | 6 |
| B4 | Held and lit, re-set air MOVES BACK along the turbine: vane 1 takes less (the shafts slow, so the coolant is cooler), the last row that takes air takes more (the front turned the gas by less work, so it arrives hotter), throttle 1500 K | 12 |
| B5 | With the air fixed at the design's the same shows in the metal: held and lit, vane 1 runs cooler than unlit and the last vane hotter, throttle 1500 K | 12 |

### 19.3 Results

`rust/src/cooled_afterburner.rs` behind `flown_cooling.rs` and `flown_two_cooling.rs`; page `sandbox_cooled_fly.rs`; gates `rust/tests/rung112_flown_ab.rs`.
**Predictions: 46 of 48.** B1 6/6 (+1.3 to +3.4 %), B2 12/12 (1.361–1.371 against 1.322 at 1500 K and `Tt7` 2000 K), **B3 4/6**, B4 12/12, B5 12/12.

**B3's two misses** (one shaft, `Tt7` 1900 and 2000 K: 0.782 against 0.775, 0.750 against 0.740). The nozzle does choke the cooled engine
harder: its airflow falls further than the free-cooled one's in all six cells. But I read thrust off the airflow. Thrust is the jet's push less the
drag of the air taken in. On one shaft the two engines' push falls alike (0.728 against 0.731, 0.695 against 0.694), so losing more air sheds
more drag. On two shafts the cooled engine's push itself falls further (0.726 against 0.740), and the prediction holds. 
What the re-set air does decides the two-shaft half: there it RISES (6.69 → 7.07 % at `Tt7` 2000 K), where on one shaft it falls (8.38 → 8.11 %). With the
air held fixed both engines miss the same two cells (two shafts: 0.787 against 0.785, 0.757 against 0.751). So the intake drag is the
common reason, and the extra air taken on two shafts is what outweighs it.

| the opening engine (two shafts, 1500 K, `Tt7` 2000 K) | free-cooled | charged | |
|---|---|---|---|
| unlit: thrust, kN; fuel per thrust, mg/(N·s) | 14.83; 36.8 | 14.14; 36.0 | −4.6 %; −2.2 % |
| lit, nozzle by the rule | 20.71; 51.0 | 20.48; 51.6 | −1.1 %; +1.3 % |
| lit, nozzle held at its dry size | 11.13; 54.2 | 10.55; 55.3 | −5.2 %; +1.9 % |

- **Gates.** At its design's own flight and throttle the flown engine is part 5's lit cooled design, held or matched, choked or standing with the
  nozzle unchoked: 2e-9 (equilibrium 1.3e-6). Matched, the core does not move, and that throat held gives it back. No row takes air ⇒ rung 102's engine to 1e-11.
- **Off or without an afterburner nothing moved:** 2 215 replies compared with the build before; 18 differ, all uncooled two-shaft runs that were wrong:
  16 were refused with "a non-finite entropy" (the gas reached the afterburner hotter than `Tt7`) and now run, and 2 refusals said
  a compressor must turn too SLOW where the chart asks for more than twice its design speed.
- **The solver.** Some 20 000 random engines while it was built: about nine in ten run, no panic. On two shafts a throat far from the matched
  one is reached by a walk from it that carries the state AND the shares; restarted without the shares it ran away. As a throat closes
  the speeds fall like a square root to an edge, and past it the reply says the gas cannot get out. That sentence also covers a loop that did
  not settle there, so eight such engines were followed inward one by one. The loop was stopping up to 1 % of throat early: it still
  converged, 3 % of the way per pass, when its 400 passes ran out. After 100 passes it now goes where its shrinking steps add up to, and the
  square root holds to 1e-5 of the edge (two engines followed all the way).
- **Below choke** rung 102's dry throat, the core's over `π_fh`, passes less than the core's, so a standing engine whose nozzle is unchoked leaves
  its design point unlit by about 5 % in speed, cooled or not. That is rung 102's sizing rule, left alone.

**Not built then:** D17 (since: § 20), and D14's switch ON (since: § 21), which waits for it (§ 16). Refused as before: an afterburner beside a fan or the vane law, and on two shafts the equilibrium
gas with one.

## 20. Part 11 — the *Burner* view's nozzle reading on the cooled engine (D17; 2026-12-28)

### 20.1 What the reading is of

Rung 14's bracket: the gas leaving the turbine expanded through the nozzle twice, frozen and re-reacting, and the burner's NO held against its
equilibrium at the exit. With the switch on, the engine in front of that nozzle is the *Design* view's cooled one (one shaft, or two by the
same rule), on the equilibrium gas as this view always is, before any afterburner.

**The burner itself does not change.** It sees `Tt3`, `Tt4`, `pt4` and `f`; the cooling air skips it. So the emission index, the front zone, the
quench path and the sweeps are today's, bit for bit, whatever the switch says. A cooled design that is refused takes only the readings below
with it.

### 20.2 Equations (`ε` = the turbine's air over the compressor's; per kg of compressor air)

- **Flows.** Only `1 − ε` of the air reaches the burner, at the same `f`: `fuel = f·(1 − ε)·ṁ`, `NOx = EI·fuel`. The share does not depend on the
  route the NO took.
- **The gas at the nozzle.** Fuel-air ratio `f₉ = f·(1 − ε)` (every stream is back). Its mixture is the last mixer's (D18: each mixer re-balances
  the chemistry, then freezes it), so the bracket starts from `eq(f₉, T_mix, p_mix)`, never from station 4's.
- **The NO.** It is not one of the mixers' species; rung 27 showed it does not react this side of the burner. Its MOLES are kept while the gas is
  diluted: `x₉ = x₄·(1 − ε)·n(burner gas)/n(last mixer's gas)`, each `n` the moles of products per mole of that gas's own air.
- **No row needs air** ⇒ today's reading by dispatch, bit for bit.

### 20.3 The fan (a fault in today's reading, found here)

With bypass air the reading today is of the plain turbojet of the same `π_c` and `Tt4`: the fan's work is never taken out of the gas, so its jet
is too hot and too fast. The cooled engine carries its fan, so the switch would have moved two things at once. The uncooled reading now takes the
turbofan's own core nozzle. At bypass 0 nothing moves.

### 20.4 Predictions, before any code

Engines: the opening two-shaft design and the same on one shaft, at `Tt4` 1500 and 1900 K; front zone at richness 1, diluted at once.

- **N1** `t9` and `v9` of the frozen expansion are the cooled design's own, to 1e-6 (different entropy routes).
- **N2** The NO carried in falls by the share itself, within 0.3 points: the leaner gas has almost as many moles per mole of air.
- **N3** Yet the exhaust sits FURTHER above its equilibrium: `max_a` rises. The jet is colder, and equilibrium NO falls as `exp(−10 900 K/T)`,
  much faster than the dilution. By how much: `(1 − ε)·exp(10 900·ΔT/T²)`, within a third.
- **N4** The speed gained by re-reacting falls by more than half at 1900 K, and the CO entering the nozzle by more than half: the mixers already burned most of the CO, by
  assumption (D18).
- **N5** The hotter burner widens both N3's ratio and the NOx flow's loss.

### 20.5 Results

`sandbox_cooled_design::exhaust` (one design run, no free-cooled twin), read by `sandbox_burner`'s `burner_nozzle` and the new op `burner_air`; gates
`rust/tests/rung112_burner.rs`. About 1 ms a reading.

| engine, `Tt4` | air | NO carried in, × | jet, K | NO over its equilibrium | § 20.4's size | re-reacting gain, % |
|---|---|---|---|---|---|---|
| two shafts, 1500 | 6.7 % | 0.935 | 812 → 782 | 250 → 382 (× 1.53) | × 1.56 | 0.0068 → 0.0003 |
| two shafts, 1900 | 17.4 % | 0.832 | 1063 → 949 | 20 → 51 (× 2.50) | × 2.84 | 0.091 → 0.005 |
| one shaft, 1500 | 8.4 % | 0.918 | 812 → 773 | 250 → 437 (× 1.75) | × 1.80 | 0.0068 → 0.0002 |
| one shaft, 1900 | 19.3 % | 0.814 | 1063 → 933 | 20 → 60 (× 2.94) | × 3.38 | 0.091 → 0.004 |

- **N1, N3, N4, N5 hold. N2 holds at 1500 K and misses at 1900 K**: the NO falls by 0.61 and 0.67 points less than the share, not within 0.3. I had
  waved the moles away. Burning CH2 adds half a mole of gas per carbon (`0.5·28.96/14.03` = 1.03 per unit of fuel-air ratio), so the excess is
  `1.03·f·ε(1 − ε)`; that gives 0.62 and 0.67.
- **N3's formula left a term out.** It reads high in all four cells (+2 to +15 %). Equilibrium NO is `Kp(T)·√(x_N2·x_O2)`, and I had kept only the
  temperature: the diluted gas is leaner, so it holds more oxygen and its equilibrium is higher. With that root in, the four cells come out at 1.527, 2.490,
  1.744 and 2.927 (run: 1.528, 2.502, 1.746, 2.942), and 245 random engines within 1.5 %.
- **Its sign is not a law of every engine.** 5 of those 245 end up CLOSER to equilibrium, all with pressure ratios above 35, and the full formula calls
  each. In four the cooling costs so much turbine pressure that the jet expands less and comes out no more than 2 K colder, or hotter (542 → 578 K), so the dilution
  wins. In the fifth (43 % air) the jet is 47 K colder, and the dilution and the added oxygen still win.
- **N4 is partly the assumption, not the nozzle**: D18 lets the gas react to balance at each mixer.
- **The fan's fault (§ 20.3):** at bypass 6 the uncooled core jet reads 683 m/s where it read the turbojet's.

**Not built then:** D14's switch ON (`COOLING_OPENS`; since: § 21).

---

## 21. BUILT — D14: the page opens with the cooling air charged (2026-12-28)

**What moved.** One number in the template (`COOLING_OPENS` = 1), now read by all six views: *Design*, *Engine* and *Burner* open on the
charged design, *Fly it* on that design with its air re-set (D15), *Controls* and *Size the blades* on re-set air. *Cool the turbine* already
cut its engine for its air (§ 18). **The model's own defaults stay off**: no native reply moved, and a request with no `cooling` key still means
off (§ 3.6's Trap 2).

**Shared links.** A link stores only what differs from the opening, so moving the opening would have changed what every old link means. Now a
link always names its switch, and one without it opens with the switch off. A link to a view with its own engine (*Controls*, *Size the
blades*, *Cool the turbine*) says nothing about the Design engine, which stays at the page's opening.

**A fault found on the way, older than this rung.** A shared *Design* link set the knobs and never ran them: the boxes said pressure ratio 20, the
numbers were the opening engine's at 10. The only link check used *Fly it*, which runs. The Design engine is now run as soon as the link has set it.

**The words.** Every *Try this* entry and every number in `EXPERIMENTS.md` was read again on the charged engine. The directions
hold, bar the ones below. New or changed:

- *Pay for the turbine's cooling air* had become the opening, so it is turned round: *Cool the turbine for free*, on *Design* and on *Fly it*.
- Part way back the charged engine pushes HARDER than the free-cooled one (1300 K: 11.31 against 10.73 kN), though less at the design throttle. The air a
  cooler turbine no longer needs drives the shafts, which slow less (§ 17's finding, now in thrust).
- *Thrust asked for, beside the limiter* said the thrust comes about as late as in the opening run; it comes sooner (1.22 against 1.42 τ), exactly as late as the
  same fast move without the governor. It says that now.
- Overall efficiency no longer rises all the way with flight speed: 41.7 % at Mach 2, 44.5 % at 2.2, 41.3 % at 2.5, where the air takes 23 %.

**Held by** `sandbox_experiments.rs` (its settings are the page's opening, read off the template's constant; the guide's words too) and
`browser.mjs` 17h (six views, Reset all, seven links). The older browser checks stay on the free-cooled engine, opened by an address from before the switch.
