# Rung 111 anchor — the turbofan's charts, and Fly it on the one engine

> **Renumbered twice on 2026-12-07 (user):** the turbofan slam this record calls "rung 112" is now **rung 114** (first
> 113, when rung 112 became roadmap B2's real seconds; then 114, when the user split the turbine cooling air out as rung
> 112 and real seconds became rung 113). The text below is left as written.

Written before any rung-111 code. Roadmap B1's third step; rung 110's concessions "no maps" and "OPEN — the edge of
running gives a solver message".

**The user's decisions (2026-12-03, memory `rung111-decisions`):**
* **Split.** Rung 111 = the fan's and the HP compressor's charts on the flown turbofan, both stall margins, *Fly it*
  switched to this engine (steady), the edge-of-running message. **Rung 112 = the throttle slam on a turbofan.**
* **A bypass-0 design flies TWO shafts on *Fly it*** — rung 110's rule, every design: `πf > 1` splits the compressor
  at the fan ratio; `πf = 1` with no bypass is the one-shaft engine. (Not my recommendation; its bill was in the option:
  every turbojet number on *Fly it* moves, experiments 9–11 are rewritten.)
* **The slam and the afterburner on a bypass-0 two-shaft engine are wired in THIS rung** to the two-shaft versions the
  *Controls* view uses, so nothing on *Fly it* goes dark. On a turbofan the slam waits for rung 112 (refused in words),
  the afterburner stays refused (separate exhausts, rung 109's refusal).
* **The edge of running names the real reason** (answers the question of 2026-11-23, rung 110 spec § Concessions).
* **One chart shape EACH** for the fan and the HP compressor, each with its own stall line.

**My calls, stated (not asked):** the fan pressure ratio knob is shown on the Design view at bypass 0 (it decides one
shaft or two; today it hides inside the fan box); the two-shaft slam's shaft-inertia ratio `ρ = τ_L/τ_H` is fixed at
the *Controls* view's default, 1, and said on the page; § 1's D1–D3 below.

Shipped as KNOBS: every prediction below is scored HIT/MISS, and a miss is a finding.

**Staging (one rung, each commit green and pushed):** (1) this anchor → (2) the model: the fan's chart loop, both stall
readings, the edge rule, `rust/tests/rung111.rs`, a CLI panel → (3) *Fly it* steady on the one engine (the page) →
(4) *Fly it*'s slam and afterburner on two shafts at bypass 0 (the page) → (5) the experiments guide and Try-this
entries re-measured, spec, CLAUDE.md row, notes, charts-page splice, both pages republished.

---

## 0. GIVENS — read before anything was written

**G1 — no published case flies a turbofan on charts.** The user's copy of Mattingly (*Elements of Gas Turbine
Propulsion*, 1996; not committed) gives the TEXTBOOK turbofan (§ 8-5, rung 110's Example 8-8 — efficiencies held, no
chart) and the textbook two-shaft gas generator (Example 8-14, pp. 586–587). Its charts are TRENDS, read as such:
* **Fig. 8-84 (p. 588), Example 8-14's dual-spool gas generator:** *"the variations of the high-pressure spool's
  corrected quantities are much less than those of the low-pressure spool."* A textbook (chart-free) calculation — so
  on flat charts it is rung 41's finding already (the HP face is shielded); this rung scores it on SHAPED charts with a
  fan, where it is not given.
* **p. 548:** *"the throat area is increased during engine start-up and low thrust settings to reduce the turbine
  backpressure, increase the corrected mass flow rate, and thus keep the compressor from stall or surge."*
* **pp. 800–801 (Fig. 10-53):** *"At reduced engine corrected mass flow rates (normally corresponding to reduced engine
  throttle settings), the operating line of a multistage compressor moves closer to the stall or surge line."*
* **Fig. 9-39 (p. 674):** typical fan-stage charts with operating and stall lines (curves only).
So the external anchor is: the reduce gates onto rungs 110 / 39 / today's *Fly it*, rung 110's Example 8-8 gate
carried through flat charts, an independent bare-math re-derivation (rung 39's method), and the trends above as
scored predictions. **Every chart is a representative shape (rung 32's method): claims are tested across all nine
fan × HP shape pairs, magnitudes disclaimed.**

**G2 — what exists (read in the code, 2026-12-03):**
* Rung 110 flies the turbofan inside rung 39's loop (`two_spool.rs` `try_cascade_map_at` → `try_fan_split`) and ASSERTS
  a flat LP chart with a fan (`r39_body`: "the fan's chart is rung 111's").
* **The fan's efficiency is NOT a terminal leaf.** With a fan, `Tt25` comes out of the split through the fan ROOT's
  efficiency, and the HP loop reads `Tt25`; rung 39's LP efficiency never reaches `Tt25` (the LP turbine fixes the
  work). So the fan's chart loop must close BEFORE `Tt25` and the HP loop — not where rung 39's LP loop sits.
* Rung 41's `try_surge_margin` reads any solved point, and the flown turbofan sets rung 103's below-choke switch
  (`flown_turbofan.rs`), so both stall margins exist below choke — unlike *Fly it*'s one-shaft "choked-branch only".
* *Fly it* today (`sandbox.rs` `fly_solver`): rung 34's one-shaft `SpoolTransient` on one of three chart shapes
  (`surge_flow` / `surge_pressure` / `surge_tilted`, each with `a_t` 0.02), stall line 0.65 (`PHI_SURGE_DEFAULT`).
* The Design view's opening design is bypass 0 with `πf` **1.6** (`Fan::default()`): under the user's decision the
  opening *Fly it* engine becomes the two-shaft one.
* Two-shaft slam: `TwoSpoolTransient` / the fuel-metered march take any `TwoSpoolEngine` (the *Controls* view builds
  its own from the Blades design). Two-shaft afterburner: `TwoShaftFit` / `TwoShaftAb` — hardware on the engine, lit by
  a fraction `w`, throat `Held(s)` or `Match` (*Fly it*'s two knobs). A steady lit point is the equilibrium at `w = 1`.
* Rung 110 at bypass 0, `πf` 1 dispatches to rung 31's matcher (NO chart); *Fly it*'s one-shaft path is rung 34's
  (charted). The one-shaft end of *Fly it* keeps the latter.

**G3 — the bill (counted, 2026-12-03):** *Fly it*'s 13 browser checks (`rust/sandbox-wasm/browser.mjs`, rung 110 G7 —
recounted at the page commit), `rust/tests/sandbox_fly.rs`, experiments 9–11 and their Try-this entries. Controls,
Cooling, Blades, Burner run their own engines: untouched. The Engine view keeps drawing the design point (roadmap A11).

---

## 1. THE DEVICE

Stations as rung 110. The fan's chart is rung 39's LP chart; the HP compressor's is rung 39's HP chart, unchanged.

* **D1 — the fan's chart is read at the FAN FACE, for ALL the air (my call).** Corrected flow
  `m_fan = (1+α)·ṁ_core·√θ2/δ2`, over its design value; the speed line's work is the MASS-AVERAGED rise,
  `h_fan = (h25 + α·h13)/(1+α)`, `τ_fan = T(h_fan)/Tt2` — the work the blade speed sets (Euler), whichever stream
  it goes to. Both design references are re-captured at the fan face, so the design point sits at `n = φ = 1`.
* **D2 — one island, two streams (my call).** The chart's efficiency drop off its design island,
  `δη = η_base − η_chart(φ, n)` (rung 32's additive island), is taken by BOTH the root (core air) and the tip (bypass
  air): `η_root = η_root,d − δη`, `ηf = ηf,d − δη`. On a flat chart `δη ≡ 0`.
* **D3 — the solve: the fan's loop closes FIRST (G2).** In each pass of rung 39's cascade, after the turbines:
  `δη → rung 110's split (πf, α, Tt25, Tt13) → (m_fan, τ_fan) → n_fan (the speed line) → φ_fan → δη'`, a secant on
  `δη` with rung 39's check-first (a flat chart returns on the first pass, having done no secant arithmetic — so a flat
  chart IS rung 110). The core flow inside it is rung 110's (off the outer loop's `pt4`), so the loop needs no HP result.
  Then the HP loop exactly as rung 39. **With a fan the LP hook does not run** (its `(‡)` closure would overwrite the
  fan's `η, π, m, n`). At bypass 0 no fan loop is entered: rung 39's code path.
* **D4 — the turbines** on their charts' `a_t` (rung 39), the fan's on the LP turbine.
* **D5 — the stall readings:** rung 41's constant-speed margin on each chart, the fan's at its own speed line through
  the fan's efficiency `η_avg`, `1/η_avg = (1/η_root + α/ηf)/(1+α)` (the efficiency that maps `τ_fan` onto `πf`), `α`
  held at the operating point. At the operating `(n, φ)` it must reproduce `πf` (rung 41's gate 2, § 2 gate 6). A point
  at or past a stall line is read as PAST it (no margin), never a panic.
* **D6 — *Fly it*, one engine for every design:** `α > 0` or `πf > 1` → the design split onto two shafts (rung 110's
  `split_rung109`) flown on the two charts (this rung); `α = 0, πf = 1` → today's one-shaft path, untouched. The fan
  chart and the HP chart each take one of the three shapes and their own stall line (default 0.65).
* **D7 — the edge of running (the user's "real reason"):** where the flown turbofan refuses with "did not settle", step
  the throttle DOWN in 1 K steps (at most 50) to the first refusal that names a physical reason (below idle; the nozzle
  cannot pass the flow; rung 97/103's words) and report THAT, saying where it was found. If every step down runs, the
  solver's own words stand with the plain explanation (§ 2 gate 9 counts that case).
* **D8 — slam and afterburner at bypass 0, two shafts (the user's decision):** the slam is the two-shaft march the
  *Controls* view runs (temperature-commanded and fuel-metered, rungs 40/43), `ρ` = 1, time in HP-spool τ; the
  afterburner is `TwoShaftAb` held lit (`w` = 1) for a steady point, with *Fly it*'s throat knobs. On a turbofan the
  slam is refused in words until rung 112.
* **D9 — refused in words:** a slam on a turbofan (rung 112); the afterburner with a fan (rung 109's, kept); the
  polytropic efficiency knobs on *Fly it* (kept).

## 2. GATES (`rust/tests/rung111.rs`, the sandbox tests, the browser check)

1. **Flat charts ARE rung 110:** every station, thrust, `α`, `πf`, `πcH`, `f`, `ṁ` bit for bit, on rung 110's gate grid.
   The shaft SPEEDS are replaced (rung 110 D8 promised it); their gap is P5, measured.
2. **Bypass 0 with charts IS rung 39's map matcher,** bit for bit (no fan loop entered).
3. ***Fly it* at `α = 0, πf = 1` IS today's *Fly it*,** byte for byte: fly, running line, stall, slam, afterburner.
4. **The design reduce:** the charted engine flown at its design flight and `Tt4` returns its design — both charts at
   `n = φ = 1`, `δη` 0 — to rung 110's bar (1e−9 relative).
5. **Two code paths, one engine:** an independent bare-math CPG re-derivation (closed-form gas, its own speed-line and
   split bisections, damped substitution instead of the secant) reproduces `πf, α, πcH, n_fan, n_HP, φ_fan, φ_HP` to
   1e−8 at ≥ 6 points over two shape pairs, choked and below choke.
6. **One `π` per chart:** the stall reading at the operating `(n, φ)` reproduces `πf` and `πcH` to 1e−12 relative.
7. **Continuity:** `α` 1e−9 within 1e−6 of `α` 0, shaped charts, flying and standing.
8. **Example 8-8** (rung 110's gate 5) unchanged and green.
9. **The edge is named:** on rung 110's `probe_dry` census, every throttle line whose last 0.1 K said "did not settle"
   now names a physical reason (D7); the count left unnamed is asserted (expected 0; a non-zero count is a finding).
10. **Refusals in words** (D9), each driven by a real request.
11. **The page:** *Fly it* opens on the Design run's point (thrust, TSFC, every station) to **1e−6 relative** (the page
    shows ≤ 5 significant digits; the split's own error is ~1e−10, rung 110 gate 3a); the native ⇄ page replies equal.

## 3. PREDICTIONS (scored HIT/MISS; written before the model)

**Grid:** gases {thermally perfect, equilibrium} × designs `(α, πf)` {(0, 1.6), (2, 3.46), (6, 1.81), (10, 1.48),
(6, 1.6)} (rung 110's, built at cruise) × flights {cruise 250 K / 50 kPa / Mach 0.85 (design); standing 288.15 K /
101 325 Pa; climb 268.65 K / 70 108 Pa / Mach 0.5} × `Tt4` {1500, 1400, …, 900} K × the nine (fan, HP) shape pairs,
stall lines 0.65; the page's loss set; rung 104's LP law. 1 890 points. A refused point is recorded and scores as a
MISS of every claim that needed it. Thresholds are fixed here; a count is frozen at the first run, never re-thresholded.

| | claim | cells |
|---|---|---|
| P1 | **The second arrow.** At fixed `(Tt2, pt2, Tt4, f, pt4)` (rung 39's isolation), lowering BOTH fan design efficiencies by 0.01 LOWERS `πcH`, by ≥ 1e−4 relative, at every fan point; at bypass 0, lowering `ηLPC` by 0.01 leaves `πcH` bit for bit unchanged (rung 39's finding A, kept) | 1 512 + 378 |
| P2 | **A fan's own nozzle decides its stall exposure.** (a) Cruise: for each 100 K step down where the fan nozzle is choked at both ends, `φ_fan` does not fall (`≥ φ_before − 1e−9`); (b) standing: `φ_fan` strictly falls for each 100 K step down | the pairs |
| P3 | **Which compressor is nearest stall at part throttle (`Tt4 ≤ 1200`).** For (6, 1.81), (10, 1.48), (6, 1.6): in cruise the HP compressor's margin is the smaller; standing, the fan's. At (0, 1.6), every flight: the LP's (rung 41) | 432 + 216 |
| P4 | **Fig. 8-84 on charts with a fan.** From 1500 to 900 K the fan's corrected speed AND corrected flow fall more than the HP compressor's (`1−n_fan > 1−n_HP`, `1−m_fan > 1−m_HP`), every fan design | 216 × 2 |
| P5 | **The textbook's speeds are the flat chart's.** On flat charts, the chart speeds of the fan and the HP compressor lie within 0.005 of rung 110's similarity speeds at every fan point | 168 × 2 |
| P6 | **A chart only costs fuel.** At every off-design point, TSFC on the shaped charts ≥ TSFC on flat charts at the same design, gas, flight and `Tt4` | 1 800 |

**Vacuity guards (asserted):** P2(a) and P2(b) each score ≥ 1 cell; P3's two flights each ≥ 1. A claim with no cell is
VACUOUS, asserted as such, never re-thresholded (rung 110's P8).

*Reasoning, so a miss can be read:*
* **P1** — with a fan the LP turbine's FIXED work is shared: a weaker fan gives a lower `πf` for the same work, so the
  fan nozzle passes less air (`α` falls), each kilogram of core air through the root takes more of the work, `Tt25`
  rises, and with the HP turbine's work fixed `τcH` (hence `πcH`) falls. Estimated at α 6 in cruise: `dα/α ≈ −0.5 %`,
  `dTt25/Tt25 ≈ +6e−4`, `dπcH/πcH ≈ −1e−3` — so the bar 1e−4 is ~10× under the estimate. At bypass 0 the LP turbine's
  work goes to the core alone and `Tt25` cannot move (rung 39). **The candidate headline: a fan turns rung 39's one-way
  street into a two-way one** (rung 110 measured the HP→LP arrow, `dπf/dηcH`; this is the LP→HP one).
* **P2** — a choked fan nozzle fixes the bypass air's corrected flow at its throat, so at the fan face
  `m ∝ πf/√τf`, which falls more slowly than the speed `n ∝ √(τf−1)`: `φ = m/n` RISES as the throttle comes back
  (estimated 1.6 → 1.3 in `πf`: `m` ×0.76, `n` ×0.63, `φ` ×1.2). Unchoked (standing), the nozzle's flow collapses
  as `πf → 1` (`MFP` falls with it): `m` ×0.47, `n` ×0.61, `φ` ×0.77. Mattingly p. 548 / pp. 800–801 are the second
  case; the first is the fan's own.
* **P3** — follows from P2 with rung 41's "the HP face is shielded" (its `φ` barely moves): in cruise the fan walks
  AWAY from stall and the HP compressor binds; standing the fan walks toward it. At bypass 0 the booster's nozzle is
  the core's, and rung 41's LP-binds holds. Risk: rung 41 measured it on other shapes and a 0.55 stall line.
* **P4** — Fig. 8-84's trend, rung 110's P6 (the fan slows faster) carried onto the charts' speeds. Risk: (2, 3.46),
  whose fan behaves like a booster (rung 110's P6 misses there), and the fan's flow in cruise (`α` rises, P2).
* **P5** — on a flat chart `n² = (τ−1)/(τ_d−1)` against the textbook's `Δhs/Δhs,d`: they differ only by the gas's
  `cp(T)` drift and, for the fan, by `η_avg` moving with `α` (root and tip efficiencies differ by D1's split). Both small.
* **P6** — every island has its maximum at the design (`c² < 4ab` for the tilted shape), so a chart only lowers the
  component efficiencies. Risk: a lower efficiency moves the operating point, and fuel per thrust at a fixed `Tt4` is
  not guaranteed monotone in it.

## 4. WHAT SHIPS

The model and its gates; a CLI panel (born in Rust, held to `rust/oracle/rust_owned/`): the default turbofan on a
shaped pair, flown over the throttle in cruise and standing, with both stall margins. *Fly it* on the one engine
(D6–D8): two speeds, two stall margins, both charts drawn with their running lines, the fan ratio shown at bypass 0.
The experiments guide (9–11) and its Try-this entries re-measured on the new engine.

## 5. CONCESSIONS (named now)

* **Representative charts only** — no measured map (roadmap B4). Each stall line is a knob.
* **D1–D2 are conventions:** one island for both fan streams; the speed line on the mass-averaged work.
* **No turbofan slam** (rung 112); no afterburner with a fan; separate exhausts only.
* `ρ` fixed at 1 on *Fly it*'s two-shaft slam (the *Controls* view has the knob).
