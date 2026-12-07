# Rung 112 anchor — REAL SECONDS (the rotors get a weight)

**Status: SKELETON, 2026-12-07.** The sources, the time-scale definition and the pre-registered predictions (§ 4)
are written BEFORE any code. Open design choices are listed in § 7; none is settled by measuring.

Roadmap direction **B2** (`docs/plans/roadmap.md` Part 3). The user's scope decisions (2026-12-07):

| decision | the user's choice |
|---|---|
| D1 turbine | **SIZE IT PROPERLY** — its blade speed from a hot-strength wall, its stage count from a loading limit (§ 3.2) |
| D2 discs | **FROM BLADE PULL** — a uniform-stress disc carrying its blades, material strength + a safety-factor knob (§ 3.3); NOT a thickness factor tuned to a published engine |
| D3 two shafts | **A SWITCH "shaft weights: equal / from the rotor sizes", OFF by default** — no current result moves |
| D4 number | **RUNG 112**; the turbofan slam (formerly "rung 112") becomes **rung 113** |
| D5 disc sizing (O4) | **1.2 × DESIGN speed, minimum yield, safety factor 1** — delegated by the user to my recommendation, then CONFIRMED by the user over the redline option (2026-12-07), § 3.3 |
| D6 turbine size (O6) | **STAGE COUNT A KNOB, default 1**; the turbine is the SMALLEST that does its work at that count within `ψ_max` and whose blades reach the 10 000 h rupture life; the blade life is also shown as a READING (user, 2026-12-07; replaces D1's "blade speed from a hot-strength wall") |
| D7 blade temperature (O1) | **CHARGE THE COOLING AIR** — the blade is cooled to Gauntner's 1985 limit by rungs 91/93's cooled design, and the engine pays for that air (user, 2026-12-07, over my "cap, do not charge"); its reach is O7 |
| D8 where the charge shows (O7.1) | **THE PAGE'S CYCLE TOO** — thrust and fuel move on every run whose metal is over its limit (user, 2026-12-07, over my "sizing only"); § 5's bit-for-bit rule no longer holds as written — which runs move is O8 |
| D9 gas of the cooled run (O7.2) | **EXTEND THE MIXERS TO THE REAL GASES** (user, 2026-12-07, over my "perfect gas, disclosed") — rung 91's two mixers gain the thermally perfect / reacting / equilibrium gases |
| D10 rows held at their limit (O7.3) | **VANE AND BLADE BOTH** (user, 2026-12-07, as recommended) — rung 93's `try_limited_design` fixed point |
| D11 blade metal (O7.5) | **HOLLOW WHEN COOLED, SOLID WHEN NOT** (user, 2026-12-07, as recommended) — a cooled row at CR-165608's metal share (0.45 / 0.53 / 0.54 of the outline, root / mean / tip) |
| D12 where the charge enters (O8.1) | **A NEW ENTRY POINT THE PAGE CALLS** (user, 2026-12-07, as recommended): `build_turbojet(…).run` stays rung 6 bit for bit — "for now; we may consider it in the main run afterwards" (a later step, not this rung) |
| D13 which views (O8.2) | **EVERY OVER-LIMIT VIEW** (user, 2026-12-07, over my "one-shaft engine only") — the fan and afterburner designs and the two-shaft *Fly it* / slam too; their cooled code is part of this rung. Its reach (the rigs, the Burner view, the staging) is O9 |
| D14 the switch (O8.3) | **"charge the turbine cooling air", ON by default on the page** (user, 2026-12-07, as recommended); off = today's page, bit for bit |
| D15 off-design shares (O8.4) | **RE-SET AT EVERY POINT** (user, 2026-12-07, over my "frozen at design") — each steady point and each instant of a slam takes the air that holds its metal at the limit (rung 93's framing A, applied off design); zero air below the limit, so a cold point is today's uncooled point |
| D16 the rig views (O9.i) | **CHARGE THEM TOO** (user, 2026-12-07, over my "leave the rigs") — *Controls* and *Size the blades*; every fuel-limiter and airflow-lever cell that refuses cooling today (`refuse_cooling`) gains it |
| D17 the Burner view's nozzle reading (O9.ii) | **THE COOLED ENGINE** (user, 2026-12-07, as recommended) — with the switch on, rung 14's bracket reads the cooled station 9 (the diluted gas) |
| D18 mixing on the equilibrium gas (O9.iii) | **RE-EQUILIBRATE AT EACH MIXER** (user, 2026-12-07, over my "frozen blend") — the chemistry re-balances at each mixer outlet, then is frozen downstream as today; on the reacting gas the two coincide (lean complete products blend linearly in `f`) |
| D19 staging (O9.iv) | **SPLIT, COOLING FIRST** (user, 2026-12-07, as recommended) — **rung 112 = the cooling air charged on every over-limit view; rung 113 = real seconds (this anchor's §§ 0–6); the turbofan slam moves to rung 114.** The renumbering edits are O10 |

## 0. What it adds, in one paragraph

Every time on the page is in **spool time constants** `τ` (rung 34): the model has no rotor weight. This rung
estimates each rotor's polar moment of inertia `I` from the blades rung 85 already sizes, a turbine sized here for
the first time, and discs sized to hold their blades — and so turns `τ` into **seconds**. On one shaft that is a pure
relabel of the time axis (§ 1). On two shafts it also gives each shaft its OWN time constant, so the ratio
`ρ = τ_L/τ_H` (fixed at 1 on *Fly it*, a knob on *Controls*) becomes an OUTPUT — used only when the D3 switch is on.

## 1. The time scale — pinned in the CODE (not the spec)

The march integrates `dν/ds = P_net / (P_ref · ν)`, `s = t/τ`, `ν = N/N_d`:
- `rust/src/spool.rs:978` — `phi_dot = (mdot_air * p_net_spec) / (self.p_ref * nu)`;
- `P_ref` = the **design COMPRESSOR power at the design flight**, fixed when the transient is built
  (`spool.rs:518`, `p_ref = mdot_air_design * (h_c(Tt3) − h_c(Tt2))`); two shafts: one per spool, the LP and HP
  compressor powers (`two_spool_transient.rs:1355–1356`).

From `I·ω·dω/dt = P_net` (no ½ — the energy balance, not a kinetic-energy ratio):
`dν/dt = P_net / (I·ω_d²·ν)` ⇒ **`τ = I·ω_d² / P_ref`**, the definition rung 34 states. So:

- **seconds `t = τ·s`, with ONE `τ` per engine (per shaft)**, at every flight: `P_ref` is never re-read at the run's
  flight, so a slam at altitude keeps the design flight's `τ` (sandbox README "time stays in the design flight's
  spool time constant") and the seconds factor is the same number.
- `I·ω² = Σ mᵢ·Uᵢ²` (each rotating mass at its own blade/disc speed), so **`τ = Σ mᵢ·Uᵢ² / P_ref`** — the rotor's
  mass weighted by speed², over the air's power. No radius or rpm appears on its own.
- **Geometric similarity** (every sizing rule here is a Mach / stress / ratio rule, scale-free): `r ∝ √ṁ`,
  `m ∝ r³`, `U` fixed, `P ∝ ṁ` ⇒ **`τ ∝ √ṁ`** — bigger engines spool slower (P3).

## 2. SOURCES — read first-hand, with what each does and does NOT supply

- **NACA RM E51K21** (Gold & Rosenzweig, *A Method for Estimating Speed Response of Gas-Turbine Engines*, Lewis,
  Jan 1952; NTRS 19930087901), read first-hand (page images). **p. 9 table**, three turbojets, unnamed:

  | engine | `I` (lb-ft sec²) | max `N` (rpm) | `Q` at max (lb-ft) | `IN/Q` | measured τ (s) | computed τ (s) |
  |---|---|---|---|---|---|---|
  | A | 16.30 | 7 794 | 8 955 | 14.16 | 1.9 | 1.4 |
  | B | 2.40 | 12 500 | 2 192 | 13.68 | 1.5 | 1.6 |
  | C | 5.42 | 11 500 | 4 410 | 14.15 | 1.2 | 1.5 |

  Its method: `τ = I / (K_q·N_f)` with `Q = K_q·N²` (eq. 12, `n = 1` "consistent with all available data", p. 6),
  i.e. **`τ = I·N/Q` — exactly this project's `τ = I·ω²/P`** (`P = Q·ω`). p. 8: measured data spread "approximately
  ±20 percent"; computed-vs-measured "between 25 and 30 percent" at worst; p. 8–9: the three time constants are
  "nearly equal at maximum engine speed … in the face of substantial differences in the inertia, the torque, and the
  speed range". Summary/p. 3: the time constant "varies inversely with the equilibrium speed". Symbols (p. 11): `I`
  "polar moment of inertia of **entire engine (related to engine speed)**, lb-ft sec²"; `c_p` 0.243 Btu/lb °F.
  *Supplies:* `I`, `N`, `Q` ⇒ `P` and `τ` for three real engines; measured small-step time constants.
  *Does NOT supply:* airflow, pressure ratio, compressor type, stage counts, radii, the engines' names.
- **The unit reading, CHECKED (2026-12-07, arithmetic only):** `I` is a true moment in slug·ft² (= lb-ft sec²) and
  `N` in rpm, so `τ = I·(N·π/30)/Q`: A **1.486 s**, B **1.433 s**, C **1.480 s** — reproducing the "computed τ"
  column (1.4 / 1.6 / 1.5; B's 1.6 was read off the report's fitted curve, not `IN/Q`). The `IN/Q` column itself
  reproduces to 0.03. The OTHER reading (`I` already per rpm, `τ = IN/Q`) gives ~14 s against a measured
  1.2–1.9 s: **REFUTED**. In SI: `I` = 22.10 / 3.25 / 7.35 kg·m², compressor power `P = Q·ω` = **9.91 / 3.89 /
  7.20 MW**.
- **NACA Report 1011** (Otto & Taylor 1951) and **NASA TN D-6610** (Seldner, Mihaloew & Blaha 1972, the J85-13
  simulation) — read first-hand where checked (TN D-6610 pp. 2, 24–25, 54–60): the rotor equation is the same
  (`dN/dt = (30/π)²·(J/NI)·ΣẆΔh`, eq. 47), but **no inertia VALUE was found**. Report 1011 adds: altitude raises
  the time constant by `√θ₂/δ₂` (eq. 11) — the same statement as § 1's fixed design-flight `τ`. Not a source of
  numbers here.
- **Special Metals, INCONEL alloy 718**, Publication SMC-045 (Sept 2007), read first-hand: density **0.297 lb/in³**
  annealed and aged (Table 2) = 8221 kg/m³; **AMS 5662 and 5663 (bars, forgings & rings), 1700–1850 °F anneal and
  age, specified MINIMA**: 0.2 % yield **150 ksi** room temperature, **125 ksi at 1200 °F**; tensile 185/180 ksi RT,
  145/140 ksi at 1200 °F; stress rupture **100 ksi, 23 h, at 1200 °F**. *Supplies:* the turbine DISC material.
  *Does NOT supply:* a blade alloy (blades run hotter than 718's 1300 °F service limit), a long-life creep limit.
- **NASA TP-1781** (Whittenberger, *Creep and Residual Mechanical Properties of Cast Superalloys and Oxide Dispersion
  Strengthened Alloys*, Lewis, Feb 1981; NTRS 19810010746), read first-hand: **cast B-1900**, a commercial TRW heat,
  heat-treated (4 h 1350 K + 10 h 1170 K, p. 2); p. 5: its rupture strength at 1255 K "equivalent to the typical
  strength levels" (ref. 11). **Table III(b), p. 30: 35 raw stress-rupture rows** at 1144/1255/1366/1477 K, life
  6–959 h. Appendix C, p. 24, eq. C-1: `ln t_r = A + n·ln s`, `t_r` HOURS, `s` MPa (Table IX, p. 57, per-temperature
  constants; checked against the raw rows: 117.2 MPa at 1255 K → 601 h fitted vs 624.1 h measured). *Supplies:* the
  turbine BLADE rupture curve (§ 7 O1). *Does NOT supply:* a minimum (design) curve, lives past ~1000 h.
- **NASA TN D-6015** (Dreshfield & Ashbrook, *Further Observations on the Formation of Sigma Phase in a Nickel-Base
  Superalloy (IN-100)*, Lewis, Sept 1970; NTRS 19700029018), read first-hand: **fine-grained investment-cast IN-100**,
  Table III p. 14, raw rupture lives 1360–1800 °F at 95/40/20 ksi. Used: the LOW-`N_v` (sigma-free) AS-CAST rows only
  (15 tests). *Supplies:* an INDEPENDENT second alloy for the same curve. *Caveat:* that heat's Al+Ti is 9.05–9.25
  (Table I p. 3), below AMS 5397's minimum of 10.0 — a deliberately varied composition, not a spec heat.
- **Ti-6Al-4V** (rung 85's source, Rolled Alloys 1052USe): 827.4 MPa min yield, 4429 kg/m³ — the compressor's blades
  AND discs.
- **NASA SP-290 Vol. 1** (Glassman ed., *Turbine Design and Application*, 1972; NTRS 19720019035), read first-hand
  pp. 44–48: speed-work parameter `λ = U²/(gJΔh′)` (2-66), loading coefficient `ψ = 1/λ = gJΔh′/U²` (2-67), axial
  stage `Δh′ = UΔVu/gJ` (2-68). *Supplies:* the definitions. *Still to read:* Ch. 3 (Whitney & Stewart,
  velocity diagrams, p. 69 ff.) for the stage-loading values a designer uses — the default of the `ψ` knob (§ 7 O2).
- **NASA TP 1659** (rung 85's): Rotor 37 — the compressor's constant-mean-line parent design (§ 3.1) and blade
  aspect ratio 1.19; still to read first-hand for solidity and thickness/chord (§ 7 O3).
- **NASA CR-165608** (Pratt & Whitney, *Energy Efficient Engine High-Pressure Turbine Detailed Design Report*, 1984;
  NTRS 19840020719), read first-hand from the PAGE IMAGES (the text layer is a bad OCR; no number below is taken from
  it). A ONE-STAGE, AIR-COOLED HP turbine, 54 blades, single-crystal PWA 1480 / SC 2000 (p. 63).
  - **Appendix A pp. 143–145:** blade section coordinates (X, suction Y, pressure Y; 53 stations) at root / mean / tip,
    radius 34.742 / 37.879 / 41.018 cm. **Transcription check:** the axial chord read off each table reproduces the
    published one (Figs. 4.2.2-7/-9/-11: 3.424 / 2.946 / 2.545 cm) to 0.004 cm.
  - **Figs. 4.2.2-7/-9/-11 (pp. 16–18):** chord 4.242 / 4.956 / 5.385 cm, 54 foils. **Table 4.1-I (p. 9):** 13 232 rpm
    at the design point, `U_rim` 481 m/s, `AN²` 4.06e10 in²·rpm², NASA work factor `Δh/U²` 1.62, reaction 43 %.
  - **Table 7.2.2-I (p. 63):** calculated force/area stress at sea-level takeoff, **14 045 rpm**: root **325.4 MPa**,
    quarter-root 287.5, mean **230.3**, extended neck 310.3.
  - **Fig. 7.2.2-4 (p. 66):** the blade is a HOLLOW SHELL — nominal walls (cm) LE / suction / pressure: root 0.216 /
    0.091 / 0.122, mean 0.178 / 0.071 / 0.117, tip 0.086 / 0.081 / 0.084; trailing-edge walls 0.0445; internal ribs.
  - *Derived* (`docs/plans/scratch-archive/rung112/e3_blade.py`, `e3_shell.py`, output `e3_shell_output.txt`):
    see § 7 O3. *Supplies:* a real turbine blade's `t/c`, its section-area factor, its metal share, a published root
    stress. *Does NOT supply:* an UNCOOLED blade's thickness (a cooled blade is thicker to hold its passages), the
    alloy's density, the blade's mass. *Not borrowed:* its solidity (`c/s` ≈ 1.05–1.13) — a 43 %-reaction, work-factor
    1.62 design, not § 7 O2's `ψ = 2` impulse diagram; solidity stays Zweifel's at the model's own diagram.

## 3. The physics to build (derivations; each line says why it holds)

### 3.1 The compressor rotor — every row, not the front row K times

Rung 85 sizes the FRONT row only (`U_m`, `U_tip`, `h`, `K`); the Engine view adds the front row's tip radius by
continuity (`sandbox_cutaway::tip_radius`). **Build trap (registered):** `I` needs EVERY row's radii. Each row `i`
of the `K` gets its annulus from continuity at that row, `Aᵢ = ṁ / (ρᵢ·Vx)`, `ρᵢ` the row-inlet static density from
the stage stack's own per-row split (rungs 55/56), `Vx = Φ_d·U_m` held constant through the machine (disclosed).
The radius law is a knob — **constant mean radius (default: NASA TP 1659's parent design, "constant meanline
diameter")**, constant tip, constant hub — because it moves `I` (rear rows at a constant tip carry more metal far
out).

### 3.2 The turbine — sized for the first time (D1)

On the SAME shaft the turbine turns at the compressor's `ω`. Its free choice is its radius:
- **Strength wall.** An untapered blade's root stress `σ = ρ_b·U_tip²(1 − h²)/2` (rung 85's formula) is
  `ρ_b·ω²·A/(2π)` since `U_tip²(1−h²) = ω²(r_t² − r_h²) = ω²A/π` — **the turbine designer's `AN²` limit IS this
  formula**. With `ω` fixed and the exit annulus `A` fixed by continuity (exit axial Mach, a knob), the wall sets
  how far out the blades may sit; a taper factor (knob, disclosed) relieves it.
- **Continuity** at the turbine EXIT (its largest annulus): `A = ṁ₄·√Tt/(pt·MFP(M_x))`.
- **Stage count** from the loading limit: `K_t = ceil(Δh_t / (ψ_max·U_m²))`, `ψ_max` from SP-290 Ch. 3 (§ 7 O2).
- **The design rule (disclosed):** the turbine sits AT its strength wall (largest mean speed ⇒ fewest stages) — the
  same "the wall sizes the design" role rung 85 gives the compressor's airflow level.
- **Blade material:** a hot-strength allowable at the blade's metal temperature — a knob; its sourced default is
  § 7 O1's open question (718 stops at 1300 °F).

### 3.3 Discs from blade pull (D2) — the uniform-stress disc

A disc at uniform radial = hoop stress `σ_d` (Stodola's constant-strength disc) has the thickness profile
`t(r) = t_h·exp(a·(r_h² − r²))`, `a = ρ_d·ω²/(2σ_d)`, from the equilibrium of an element with `σ_r = σ_θ = σ_d`:
`d(t·r·σ_d)/dr − t·σ_d + ρ_d·ω²·r²·t = 0` ⇒ `dt/dr = −2a·r·t`. **The rim carries the blades:**
`σ_d·t_h·2π·r_h = F_blades`, the total centrifugal pull of the row's blades (untapered:
`F = ρ_b·A_b·ω²·(r_t² − r_h²)/2`, `A_b` the row's total blade cross-section). Closed forms (verified by the limit
`a → 0`, where `I_d → π·ρ_d·t·r_h⁴/2`, the flat disc):
- `I_d = 2π·ρ_d·t_h·e^{a r_h²} · [1 − e^{−a r_h²}(1 + a r_h²)] / (2a²)`;
- the blades: `I_b = ρ_b·A_b·(r_t³ − r_h³)/3`.
`σ_d = σ_y/SF` — the D2 safety-factor knob, at the disc's material temperature (Ti-6Al-4V compressor; IN 718 turbine,
its 1200 °F minimum). **Sizing speed (D5, settled 2026-12-07 before any number):** the disc body AND the blade pull on
its rim at the SAME `ω_s = k·ω_d`, `k` = rung 85's `overspeed` knob (1.2), with `σ_y` the specified MINIMUM and SF = 1.
14 CFR 33.27(b)(1) (read 2026-12-07 via the Cornell LII mirror of the eCFR, Amdt. 33-31, 76 FR 42023; eCFR itself refused
the fetch): no burst for 5 min at **120 % of the maximum permissible rotor speed** for any rating but a sub-2½-min OEI one;
(b)(3)'s 105 % of a failure-case speed needs a failure analysis the model has not got. Three disclosures: (i) 33.27 is a
BURST and growth rule; minimum YIELD at the overspeed is my conservative reading of it. (ii) The "maximum permissible
speed" is taken as the DESIGN speed `N_d`, not rung 85's redline `R`: `R` is the front blade's strength CAPABILITY
(1.395 at the default LP cell, rung 85 anchor § 6.2, because the airflow wall binds), not a declared operating limit, and
a real certified limit sits a few percent above full-power speed; sizing to `R` would load a disc ×(1.2·R)² ≈ 2.8 vs
1.44. The `R` variant is run once and reported as a SENSITIVITY, never a bar; a disc's margin at a physical speed `ν > 1`
(another flight) is `k/ν` and is reported where it is read. (iii) Equivalence: the sizing speed enters only through
`ω²`, so `k` at SF 1 ≡ design speed at SF `k²` — the knob is one number either way. Blades and discs fail DIFFERENTLY
and are kept apart: a turbine BLADE by creep at design speed (§ 3.2, O1), a disc by burst at the overspeed. `τ` still
uses `ω_d`. A solid disc (no bore), no rim
dovetail mass, no shaft, no stators (they do not turn) — every omission makes `I` LOWER (P2's one-sided bar).

### 3.4 Two shafts

Each spool's own rows and turbine; `τ_L`, `τ_H` from its own `I`, `ω` and `P_ref`; `ρ = τ_L/τ_H` an output. With the
D3 switch on, the two-shaft slam reads that `ρ`; off, `ρ = 1` (*Fly it*) / the knob (*Controls*), bit for bit
today's runs.

## 4. PREDICTIONS — registered before any code; bars FROZEN

A miss is a finding and ships as one; no bar moves after its number is seen.

- **P1 — the dynamics already in the model (no inertia model needed).** The model's small fuel-step time constant at
  design — fuel metered (rung 35's mode, as the RM stepped fuel), a +1 % fuel step, the 63 % time of `ν` — divided
  by `τ`. The RM's measured/`τ` ratios are 1.28 / 1.05 / 0.81. **Bar: in [0.7, 1.4].** P1b: the RM's "inversely
  with equilibrium speed" — `τ_small(ν)·ν` constant within **±25 %** over `ν` ∈ [0.75, 1] on the same engine.
- **P2 — rebuilding the RM's engines A, B, C.** Inputs DISCLOSED NOW, before running: each engine's `P_ref` from the
  table (9.91 / 3.89 / 7.20 MW); era cycle **`π_c` 5, `Tt4` 1100 K, sea-level static**, an era airflow level
  **`M_rel,lim` 1.0** (subsonic tips), ṁ from `P/Δh_c`. The model then predicts the max rpm and `I`; NO engine is
  sorted by a guessed identity (the RM names none and no compressor type). **Bars:** rpm within **±30 %** of the
  table's; **`I_model/I_pub` ∈ [0.3, 1.0]** — one-sided above, because the published `I` is the "entire engine
  (related to engine speed)", accessories and gearing included, and § 3.3's omissions all lighten the model; τ within
  **[0.7, 2.2] s**. Also run at `π_c` 4 and 6 and report how far the answers move (a sensitivity, not a bar).
- **P3 — `τ ∝ √ṁ`** (§ 1): **settled by construction, no credit**; gated (`τ(4ṁ)/τ(ṁ) = 2` to round-off).
- **P4 — the RM's "nearly equal" (spread 1.04).** Predicted: the model's three rebuilt `τ` spread (max/min) is
  **≥ 1.2**, because its engines differ in power by 2.5× and it scales as `√ṁ`. If it lands near the RM's, that is
  a finding about what the scaling hides.
- **P5 — the page's default engine** (`π_c` 10, `Tt4` 1500 K, ṁ 20 kg/s, the panels' flight): **`τ` in
  [0.4, 2.0] s.**
- **P6 — the turbine's share.** At the default engine the turbine (blades + disc) carries **40–70 %** of the
  rotor's `I`.
- **P7 — two shafts.** On *Fly it*'s default two-shaft design, the derived **`ρ = τ_L/τ_H` ∈ [1, 3]** (the LP spool
  is larger and slower-bladed for its power).

## 5. Reduce

The rung adds a READING (seconds) and, behind the D3 switch, an input. With the switch off, every march is today's,
bit for bit, at every knob; the seconds axis is `τ·s`, a multiplication after the march (gate: every shipped
trajectory's `s` column unchanged). With the switch on and the derived `ρ` forced to 1, the slam is today's.

## 6. The page (sketch — the plan, not this anchor, settles it)

The time axis of every transient view in seconds beside `τ`; the Engine view lists each rotor's mass, inertia and
`τ` (rows, turbine, discs — the turbine is no longer "drawn": its stage count becomes computed, roadmap rule
"engine changes reach the cutaway"); the D3 switch on *Fly it*'s slam; *Controls*' `ρ` knob gains "from the rotor
sizes".

## 7. OPEN — to settle before code (none by measuring the answer)

- **O1 — SOURCED 2026-12-07; its USE waits on O6.** The turbine BLADE allowable is a **Larson–Miller rupture curve**
  `ln σ = a + b·P + c·P²`, `P = T_metal·(20 + log₁₀ t_life)` (K, h), least squares on RAW rows only:
  - **Default: cast B-1900** (TP-1781 Table III(b) p. 30, the 31 rows at 1144–1366 K; 1477 K is beyond any blade use
    and dropped): `a = 6.2432, b = 0.25688, c = −0.01088` (`P` in thousands), rms scatter in `ln σ` **0.065**. Data
    span `P` = 23 778–31 140.
  - **Check: cast IN-100** (TN D-6015 Table III p. 14, 15 low-`N_v` as-cast rows): rms 0.057, span 22 552–28 100.
    **The two independent alloys agree within 8 % over the whole overlap** (at `P` = 26 000: 262 vs 286 MPa; 28 000:
    135 vs 144; 30 000: 64 vs 62).
  - **`C = 20` CHECKED, not assumed:** IN-100's 40 ksi rows at FOUR temperatures (1550–1675 °F) collapse to `P` =
    26 026–26 247 (±0.4 %). The best-fit constant is 25 for B-1900 (rms 0.051) and 21.5 for IN-100 (0.055); 20 costs
    B-1900 0.014 in rms — kept, the standard constant, at that recorded cost.
  - **Life: 10 000 h**, Gauntner's default (rung 93) — reached through `P`, inside the data's `P` span (below).
  - **The metal temperature:** rung 93's blade hot spot, `0.92·Tt41 + 150 °R + 0.13·(… − Tt3)`, **capped at Gauntner's
    1985 blade limit 1172.2 K** (rung 93's `MetalLimit::gauntner_1985`) — i.e. a blade whose hot spot exceeds the limit
    is taken as COOLED to it (rung 93's framing A); the cooling air's cycle cost is rungs 91/93's knob, not charged here
    (disclosed). **Finding (before any rung-112 code):** every pre-registered point lands at ~1172 K — P5 (`Tt4` 1500 K)
    by the cap, P2 (`Tt4` 1100 K, uncooled, hot spot 1171–1179 K over `π_c` 4–6) by itself — so `P` ≈ 28 130 and
    **σ_allow ≈ 129 MPa (B-1900; IN-100 137)** at all of them, INSIDE both data spans: no extrapolation. The skeleton's
    "one allowable cannot serve P2 and P5" is DISSOLVED by the cap.
  - **Disclosures:** (i) these are MEAN curves; § 3.3 sizes the discs on specified MINIMA — an asymmetry, stated, not
    patched with an invented factor; (ii) pairing the hot-spot temperature with the ROOT stress is conservative (the
    root runs cooler); (iii) **P2's anachronism:** B-1900/IN-100 are 1960s cast alloys, stronger than a 1952 engine's
    blades; P2 uses the SAME curve, registered now — which way it pushes `I` depends on O6's sizing rule and is
    stated there before any run.
  - Tried and refused: Nickel Institute pubs 337/393 (HTTP 403), TMS "Typical Cast Superalloys" (a bibliography).
    Gauntner (TM-81453 p. 4) states a temperature, NO stress. MAR-M 247 (NTRS 19790015950) not needed.
- **O2 — SOURCED 2026-12-07 (SP-290 Vol. 1 Ch. 3, Whitney & Stewart, read first-hand, pp. 70–80).** Ch. 3 uses the
  SAME parameter as § 2's eq. 2-66: `λ = U²/(gJΔh′) = U/ΔV_u` (eq. 3-3, p. 70), so `ψ = 1/λ`.
  - **`ψ_max = 2` (stage `λ ≥ 0.5`)**: p. 76 (fig. 3-4), "high total efficiencies … are achievable with any of these
    diagram types for `λ` values greater than about 0.5 … Between `λ` = 1 and 0.5 the efficiency curves are rather
    flat. As `λ` is reduced below 0.5, efficiency decreases more rapidly." p. 81: a second stage "about doubl[es] the
    average stage `λ`" — the stage count `K_t` follows from the OVERALL `λ` (p. 56, eqs. 2-110/2-111, equal stage work).
  - **At `λ = 0.5` the impulse and zero-exit-swirl diagrams COINCIDE** (p. 74): `ΔV_u = 2U`, no exit swirl, so the
    stator-exit swirl `V_u1 = 2U`.
  - **Stator exit angle `α₁`: 60° for maximum TOTAL efficiency, ~75° for maximum STATIC** (p. 78, fig. 3-5, drawn AT
    `λ = 0.5`); default **60°** (the cycle scores total-to-total), a knob. Then **`V_x = 2U/tan α₁` = 1.155·U** — the
    axial velocity, hence the exit annulus, FOLLOWS FROM THE DIAGRAM: **no separate exit-Mach knob is needed** (it
    was the skeleton's). The book states no exit Mach in Vol. 1 (searched).
  - p. 56: "Often, a reasonable value of blade speed can be selected on the basis of stress considerations" — the
    book's own sizing order; which stress, see O6.
- **O3 — COMPRESSOR AND TURBINE SOURCED (2026-12-07); the turbine's solid-or-hollow rule is a USER choice (O7).**
  - **Compressor: Rotor 37, TP 1659 Table III(a) p. 22, read first-hand** (36 blades, aspect ratio 1.19, p. 2):
    aerodynamic chord 5.59–5.63 cm (constant along the span); maximum thickness 0.175 cm (tip) / 0.303 (50 % span) /
    0.458 (hub) ⇒ **`t/c` 0.031 / 0.054 / 0.081**; solidity **1.288 (tip) / 1.471 (50 %) / 1.766 (hub)**. The section
    area of a biconvex (circular-arc) blade is `(2/3)·c·t` (disclosed: Rotor 37's are multiple-circular-arc).
  - **Consequence, CHECKED by algebra (the advisor's question):** with `N_b·c = σ_s·2πr` and `c = h/AR`, a row's total
    blade cross-section is `A_b = (2/3)·σ_s·(t/c)·A/AR` — proportional to the ANNULUS, radius-independent at a given
    annulus. So the rim pull is no radius wall either; on the turbine `A` falls as `1/U` (O2), so `A_b` does too.
  - **Turbine solidity: SP-290 Vol. 2 Ch. 4 (NTRS 19740025363), read first-hand:** Zweifel's coefficient,
    `σ_x·ψ_z = 2·cos²α₂·(tan α₁ − tan α₂)` (eq. 4-14; the book's example rotor hub 54°/−54° gives 1.90, reproduced);
    "minimum loss occurs when the Zweifel loading coefficient `ψ_z` is equal to 0.8" (ref. 1), and "current design
    practice is to use values of 0.9 to 1.0". Default **0.9**, a knob. At O2's impulse mean section
    (`V_x = 1.155·U`, relative angles ±40.9°) the solidity parameter `σ_x·ψ_z` is **1.98**, so the axial solidity
    is **2.20** at `ψ_z` 0.9 (2.47 at 0.8) — impulse blading needs the most (fig. 4-5's impulse locus).
  - **Turbine `t/c`: SOURCED from CR-165608** (§ 2; Vol. 2 gives only trailing-edge thickness). From its Appendix A
    coordinates (largest inscribed thickness; outline area by the shoelace rule):

    | section | chord (cm) | max thickness (cm) | `t/c` | outline area (cm²) | `A/(c·t)` | metal share of outline |
    |---|---|---|---|---|---|---|
    | root | 4.242 | 1.517 (at 48 % axial chord) | **0.358** | 3.931 | **0.61** | 0.45 |
    | mean | 4.956 | 1.100 (38 %) | **0.222** | 2.744 | **0.50** | 0.53 |
    | tip | 5.385 | 0.587 (37 %) | **0.109** | 1.895 | **0.60** | 0.54 |

    The turbine's section-area factor is the MEASURED `A/(c·t)` (0.50–0.61), not the compressor's biconvex 2/3. The
    metal share is Fig. 7.2.2-4's walls laid inside the outline, plus the ribs counted from the drawing (4 / 4 / 2,
    each as thick as the mean side wall) — a reading of a drawing, disclosed; the walls alone give 0.33 / 0.41 / 0.50.
    **The `t/c` above is a COOLED blade's** — thick to hold its passages; an uncooled blade would be thinner.
  - **The stress check, and what it CANNOT decide.** The root stress from the outline areas alone (quadratic area
    law over the span, 14 045 rpm, density 8 700 kg/m³ ASSUMED for PWA 1480 — not from the report; the stress scales
    with it): **315.5 MPa vs the published 325.4 (−3 %)**, mean 194.1 vs 230.3 (−16 %). The untapered formula of § 3.2
    gives 447.4 at the root, so the blade's own taper factor is **0.727**. With the shell (+ ribs) areas: root +18 %
    (+10 %), mean −7 % (−13 %). **If the metal share were the same all along the span it would CANCEL from force over
    area** — the stress tests the taper, not the hollowness, and the tip's unmodelled mass (squealer, cap), the
    blade's tilt and the assumed density move it as much as the shell does. So the stress table does NOT settle
    solid vs hollow; the wall drawing's ~½ metal share does, for THIS cooled blade.
- **O4 — SETTLED 2026-12-07 (D5, § 3.3), user-confirmed:** 1.2 × design speed, minimum yield, SF 1; the redline variant a sensitivity.
  (First chosen as 1.2 × the redline; changed the same day, before any number, once the redline was read at 1.395.)
  **O4b (disclosed, not open):** the compressor discs use Ti-6Al-4V's ROOM-temperature minimum (rung 85's), though rear
  discs run near `Tt3`; a hotter, weaker disc would be heavier, so this omission too makes `I` LOWER (P2's one-sided bar).
- **O6 — SETTLED 2026-12-07 as D6 (stage-count knob, default 1). Found while sourcing O1: § 3.2's design rule was MIS-POSED.** § 3.2's own algebra gives the
  root stress `σ = ρ_b·ω²·A/(2π)`: on the shared shaft `ω` is fixed and continuity at the exit-Mach knob fixes `A`, so
  the blade stress is set BEFORE any radius is chosen — the blade allowable cannot be "the wall that sets how far out
  the blades may sit". It can only cap `A` (a minimum exit Mach) or be a pass/fail check, and "at the strength wall ⇒
  fewest stages" then has no radius limit (fewer stages want a larger radius without bound, the disc's mass growing
  as `exp(ρ_d·U²/2σ_d)`). Also to CHECK with numbers: if chord comes from aspect ratio and blade count from solidity
  (O3), the rim pull `F` is radius-independent too. D1's wording ("blade speed from a hot-strength wall") is the
  user's; its replacement goes to the user, with options and a recommendation, before § 3.2 is rewritten. Moves P5/P6.
  **O2 changes the algebra (2026-12-07):** with `V_x = ψ·U/tan α₁` (zero exit swirl) the annulus is
  `A = ṁ·tan α₁/(ρ·ψ·U)`, so the root stress `σ = ρ_b·ω·ṁ·tan α₁/(2π·ρ·ψ·r_m)` FALLS as the turbine moves out. Both
  walls are then LOWER bounds on the radius — the loading wall `U_m ≥ √(Δh_t/(K_t·ψ_max))`, the strength wall
  `r_m ≥ ρ_b·ω·ṁ·tan α₁/(2π·ρ·ψ·σ_allow)` — so "the SMALLEST turbine meeting both" is well-posed at a given
  stage count; the stage count is the remaining choice.
- **O10 — OPEN (2026-12-07, from D19):** the renumbering, as O5 did it: `docs/plans/roadmap.md`, `docs/rung111-spec.md`,
  memory, the page's "the turbofan slam waits for rung 113" refusal (`sandbox_transient::slam_precheck`,
  `sandbox_two_slam.rs` header) and its gate (`rust/tests/sandbox_two_slam.rs`) → 114; this anchor's real-seconds part
  → a rung-113 anchor, and a rung-112 cooling anchor holding D7–D18 and O7–O9 (with its own predictions and reduce
  contract, written before code). A page string changes ⇒ `build.ps1` + commit + republish.
- **O9 — SETTLED 2026-12-07 as D16–D19 except (v)** (the per-instant cost, still to measure on the first march built).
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
- **O5 — DONE 2026-12-07.** The renumbering edits for the turbofan slam → rung 113: `docs/plans/roadmap.md`, `docs/rung111-spec.md`,
  memory, the page's "comes with the next rung" refusal and its gate (`rust/tests/sandbox_two_slam.rs`).
