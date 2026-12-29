# Rung 113 anchor — REAL SECONDS (the rotors get a weight)

**Status: SKELETON, 2026-12-07.** The sources, the time-scale definition and the pre-registered predictions (§ 4)
are written BEFORE any code. Open design choices are listed in § 7; none is settled by measuring.
**CHECKED against rung 112's page 2026-12-28 (§ 8), still before any rung-113 code: D6's turbine rule cannot be built as written
(O26), and P5–P7 name engines the page no longer opens on (O27). Both SETTLED the same day (D47, D48; the rule is § 9,
which replaces § 3.2 and fills in §§ 3.1 and 3.3).
P1 and P1b are SCORED, both MISS (§ 8.5). PART 1 BUILT the same day: the model, `rust/src/rotor_inertia.rs`; P2, P4–P7 scored in § 10. PART 2, the page, BUILT the same day (§§ 11–13); the record is `docs/rung113-spec.md`. O28, *Controls*, SETTLED and built 2026-12-29 (§ 14).**

**Renumbered and split 2026-12-07 (D19, the user's):** this was the rung-112 anchor. The turbine cooling air it
decided to charge (D7) became **rung 112, built first** — its decisions (D8–D10, D12–D19) and items (O7–O11) moved to
`docs/plans/rung112-anchor-cooling-charged.md`, keeping their numbers. Real seconds is **rung 113**, on top of it;
"today's page" below means rung 112's page, cooling charged. In the text below, "rung-112 code" in dated findings
means this rung's code under its old number.

Roadmap direction **B2** (`docs/plans/roadmap.md` Part 3). The user's scope decisions (2026-12-07):

| decision | the user's choice |
|---|---|
| D1 turbine | **SIZE IT PROPERLY** — its blade speed from a hot-strength wall, its stage count from a loading limit (§ 3.2) |
| D2 discs | **FROM BLADE PULL** — a uniform-stress disc carrying its blades, material strength + a safety-factor knob (§ 3.3); NOT a thickness factor tuned to a published engine |
| D3 two shafts | **A SWITCH "shaft weights: equal / from the rotor sizes", OFF by default** — no current result moves |
| D4 number | **RUNG 112**; the turbofan slam (formerly "rung 112") becomes **rung 113** — SUPERSEDED by D19: real seconds is **rung 113**, the cooling charge rung 112, the turbofan slam **rung 114** |
| D5 disc sizing (O4) | **1.2 × DESIGN speed, minimum yield, safety factor 1** — delegated by the user to my recommendation, then CONFIRMED by the user over the redline option (2026-12-07), § 3.3 |
| D6 turbine size (O6) | **STAGE COUNT A KNOB, default 1**; the turbine is the SMALLEST that does its work at that count within `ψ_max` and whose blades reach the 10 000 h rupture life; the blade life is also shown as a READING (user, 2026-12-07; replaces D1's "blade speed from a hot-strength wall") |
| D7 blade temperature (O1) | **CHARGE THE COOLING AIR** — the blade is cooled to Gauntner's 1985 limit by rungs 91/93's cooled design, and the engine pays for that air (user, 2026-12-07, over my "cap, do not charge"); its reach is O7 — **the charge is now RUNG 112** (D8–D10, D12–D19, O7–O11 in `docs/plans/rung112-anchor-cooling-charged.md`); this rung reads the cooled engine it leaves |
| D47 turbine size (O26) | **BLADE LIFE A READING** (user, 2026-12-28, as recommended; replaces D6's rule) — the exit axial Mach a knob, which sets the blade length; the radius the larger of the loading wall and a hub/tip floor (a knob); life shown, never enforced (§ 9.1) |
| D48 stage count (O27) | **RUNG 112's KNOB** (user, 2026-12-28, as recommended; D6's own count lapses) — the turbine that is cooled and drawn is the one weighed; opens at 3. Bars written for one stage are scored at one, the 3-stage result beside them |
| D11 blade metal (O7.5) | **HOLLOW WHEN COOLED, SOLID WHEN NOT** (user, 2026-12-07, as recommended) — a cooled row at CR-165608's metal share (0.45 / 0.53 / 0.54 of the outline, root / mean / tip); kept HERE (it sets the blade's MASS); its O7 is in the rung-112 anchor |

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
"Today's" is rung 112's page (the cooling air charged, D14 on); with rung 112's switch off, rung 113 reads the
uncooled engine (solid blades, D11).

## 6. The page (sketch — the plan, not this anchor, settles it)

The time axis of every transient view in seconds beside `τ`; the Engine view lists each rotor's mass, inertia and
`τ` (rows, turbine, discs — the turbine is no longer "drawn": its stage count becomes computed, roadmap rule
"engine changes reach the cutaway"); the D3 switch on *Fly it*'s slam; *Controls*' `ρ` knob gains "from the rotor
sizes".

## 7. OPEN — to settle before code (none by measuring the answer)

**O7–O11 (the cooling charge) moved to `docs/plans/rung112-anchor-cooling-charged.md` on 2026-12-07 (D19); the gap in
the numbering below is theirs.**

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
    (disclosed; SUPERSEDED by D7 — the air is charged, by rung 112). **Finding (before any rung-112 code):** every pre-registered point lands at ~1172 K — P5 (`Tt4` 1500 K)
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
  walls are then LOWER bounds on the radius (**WRONG, § 8.1: at a fixed stage count the strength wall is an UPPER bound**) — the loading wall `U_m ≥ √(Δh_t/(K_t·ψ_max))`, the strength wall
  `r_m ≥ ρ_b·ω·ṁ·tan α₁/(2π·ρ·ψ·σ_allow)` — so "the SMALLEST turbine meeting both" is well-posed at a given
  stage count; the stage count is the remaining choice.
- **O5 — DONE 2026-12-07.** The renumbering edits for the turbofan slam → rung 113: `docs/plans/roadmap.md`, `docs/rung111-spec.md`,
  memory, the page's "comes with the next rung" refusal and its gate (`rust/tests/sandbox_two_slam.rs`).

## 8. CHECKED AGAINST RUNG 112's PAGE (2026-12-28) — before any rung-113 code

Script and output: `docs/plans/scratch-archive/rung113/which_engine.*`. It computes **no inertia, no `τ`, no `ρ`, no turbine share**,
so no bar of P1 or P4–P7 has had its answer seen. One disclosure on P2: a first run printed the page compressor's rpm for P2's
cycle at tip Mach 1.4 and 20 kg/s (not P2's registered 1.0 and airflow); P2's rpm bar stays as it was.

### 8.1 D6's rule is mis-posed (O26, SETTLED as D47)

D6: the smallest turbine that does its work within `ψ_max` AND whose blades last 10 000 h. O6 called both walls lower bounds on the
radius. That algebra moved the radius with `ψ` HELD. D6 fixes the stage count, so the work per stage `Δh` is what is held, and
`ψ = Δh/U²` falls as the turbine moves out:

`V_x = Δh/(U·tan α₁)` ⇒ `A = ṁ·U·tan α₁/(ρ·Δh)` ⇒ **`σ = ρ_b·ω²·A/2π` RISES with the radius.**

(No exit swirl: the whole turn `Δh/U` is the stator's; a slower axial flow needs a longer blade.) So the strength wall is an UPPER
bound. Where the smallest turbine (at `ψ` 2) fails the life, every larger one fails it by more, and D6 has no answer. Checked
numerically on every stage below: moving out ×1.5 / ×2 / ×3 always raises the stress. (My first run's "the radius must grow ×N" column used
O6's algebra; it is void and not archived.)

**Blade life of the `ψ` 2 turbine, stator angle 60° (§ 7 O1's curve, taper 0.727):**

| engine | stages | blade life, h | hub/tip |
|---|---|---|---|
| P2 as registered (tip Mach 1.0, no air), `π_c` 4 / **5** / 6 | 1 | 10^3.6 / **10^4.1** / 10^4.5 | 0.74 / 0.81 / 0.85 |
| page, one shaft (fan ratio 1) | 3 | 10^3.4, 10^2.7, 10^2.0 (front to back) | 0.58, 0.48, 0.37 |
| page's opening engine, HP turbine | 1 | 10^2.1 | 0.71 |
| page's opening engine, LP turbine | 2 | 10^1.3, 10^1.1 | **−0.45, −0.48** |

- **D6 works on P2's main cell and fails on the page.** On the opening engine's HP turbine even an exit at Mach 1 has too large an annulus:
  10 000 h is out of reach at that shaft speed, whatever the radius or the stator angle.
- **A second wall is missing: geometry.** The opening LP turbine does little work, so `ψ` 2 makes it slow (107 m/s) and small, and its blades would have to
  reach past the shaft's centre line. A hub/tip floor is a true LOWER bound on the radius (`h/r ∝ 1/U`).
- **The life rule is harsh, so it should not size anything.** It pairs the blade's hottest spot (pattern factor and Gauntner's 83 K margin) with
  its root stress. A real blade's published 325 MPa root stress (CR-165608, another alloy) read through this curve at 1172 K lasts under 100 h.
- **How it happened:** O2 fixed the stator angle at 60° and dropped the exit-Mach knob, the one freedom that lowers the stress.

**Options put to the user:** (A, recommended) the exit axial Mach a knob, which sets the annulus; the radius the larger of the loading wall
and a hub/tip floor; blade life a READING. The stator angle becomes an output. (B) keep 60°, add the floor, life a reading. (C) hold
10 000 h and refuse in words, which refuses the page's opening engine. Under A at exit Mach 0.5 and a floor of 0.5 (illustrative, NOT sourced
defaults) the opening engine gets an HP turbine at 0.82 of its compressor's tip radius with 10^1.7 h, and an LP turbine at 0.54 with 10^3.7 and 10^3.5 h.
Both defaults must be sourced before P5–P7 are scored.

### 8.2 The page already has a turbine (O27, SETTLED as D48)

D6 (2026-12-07) set a stage-count knob, default **1**. The same night D21, then D23, gave rung 112 its own stage knob, default **3**, with `ψ` 2,
one HP + `n − 1` LP stages on two shafts (D42), a blade speed from them, and the Engine view draws that count. One page cannot have two
turbines. **Recommended:** rung 113 reads rung 112's stage count and loading, and D6's default of 1 lapses. `ψ_max` and rung 112's `ψ` are then one
number: at the loading wall the two turbines are the same turbine. Where a hub/tip floor binds, rung 113's blades are faster than the
speed rung 112 charged the spin-up at. On the opening LP turbine that leaves out about 0.3 % of the LP shaft's work (hand estimate, 107 against
199 m/s); recommended: disclose it and do not re-solve, so § 5's "a reading, no cycle number moves" stays true.

### 8.3 Each prediction, against the engine it reaches now

| | what the check found | what follows |
|---|---|---|
| P1 | needs no inertia and no turbine, so 8.1 does not block it; its engine was never named | cell PINNED below, before measuring |
| P2 | runs as registered; rung 112's switch must be OFF (a 1952 engine; on, it would take 0.45 % vane air) | unchanged; its turbine waits on O26 |
| P3 | by construction | unchanged, no credit |
| P4 | **settled by construction too:** the three engines differ only in power and `τ ∝ √ṁ`, so the spread is `√(9.91/3.89)` = 1.60 whatever the inertia model says | **no credit**; the bar stays, the finding is the scaling law against the RM's 1.04 |
| P5, P6 | "the page's default engine" has one `τ` only on one shaft; the page now opens on TWO (fan ratio 1.6), its air charged, 3 turbine stages. The bars were written for one shaft and D6's 1 stage | the cell to name once O26, O27 are answered: the opening design at fan ratio 1. The 1-stage engine is the one the bars were written for |
| P7 | the two-shaft design is the opening one; its LP turbine cannot exist under D6 (8.1) | bar unchanged; waits on O26 |

**Also stale, corrected here:**
- **§ 5's "switch off ⇒ the uncooled engine (solid blades)"** cannot be the page's: at 1500 K the first blade's hot spot with no air is 1553 K, `P` = 37.3 against data
  that stop at 31.1. On the page, switch off means *cooled for free*. So O1's own reading stands: metal at the lower of its hot spot and its
  limit, hollow where the hot spot is over the limit, solid otherwise. P2's blades are solid: P2 names no limit.
- **D11 makes a step:** where a row starts to need air its blades turn hollow and lose about half their metal, so `τ` jumps there. Disclosed, not smoothed.
- **§ 3.1's per-stage states exist already:** rung 112's `CompressorStages` (rung 85's count, equal work), on both compressors of a two-shaft
  design; use them, not a second split.
- **§ 1's `P_ref` holds under cooling:** the cooled slams divide by the same design compressor powers (`flown_cooling.rs:428`, `flown_two_cooling.rs:968`),
  the full power, without the tapped air's saving. Seconds use that same number.
- **The *Controls* family** keeps rung 93's engine (one cooled HP stage, an LP turbine with no stage count), so "from the rotor sizes" there needs a stage count: part of O27.
- **Open source:** B-1900's density is not in § 2 (718's 8221 kg/m³ stood in above). It scales the turbine blades' mass; needed before P2, P5, P6 are scored.

### 8.4 P1's cell, PINNED before measuring (the bars are § 4's, untouched)

- **Engine:** P2's cycle, the engine nearest the RM's: one shaft, `π_c` 5, `Tt4` 1100 K, sea-level static, cooling off, the page's component losses, the
  page's opening chart, the thermally perfect gas, the opening nozzle.
- **P1:** from the steady design point, metered fuel stepped +1 % and held; the time for `ν` to cover `1 − 1/e` of the way to its new steady value, in
  `τ`, at a step of 0.005 τ. Bar [0.7, 1.4].
- **P1b:** the same step from the steady points at `ν` = 0.75, 0.80, … 1.00; every `τ_small·ν` within ±25 % of its value at `ν` = 1.
- **Sensitivities, no bar:** `π_c` 4 and 6; a convergent nozzle; the page's opening design at fan ratio 1, cooling off.

### 8.5 P1 SCORED (2026-12-28) — both halves MISS, and it matters for the page

`docs/plans/scratch-archive/rung113/p1.txt`, existing code only (rungs 34/35's spool as the page's one-shaft slam builds it).

| | bar | measured | |
|---|---|---|---|
| P1 | [0.7, 1.4] τ | **0.4525 τ** (0.4525 at half the step; 0.455 for −1 % fuel) | **MISS** |
| P1b | `τ_small·ν` within ±25 % over `ν` 0.75–1 | +1.7 % at 0.95, +13.4 % at 0.90, **+34.6 %** at 0.85, **+92 %** at 0.75 | **MISS** |

Sensitivities: 0.437 / 0.467 τ at `π_c` 4 / 6; the convergent nozzle identical; the page's opening design at fan ratio 1, 0.435 τ, and its `τ_small·ν`
stays within +10.4 % down to `ν` 0.75.

**Why P1 misses.** Near a steady point the time is `τ` over the difference between the two power slopes with speed, at held fuel. The model's
are 3.35 (compressor) and 1.15 (turbine), so `1/2.20` = 0.454 τ. As TORQUE slopes, 2.35 and 0.15. The RM's eq. 12, which makes its time constant equal
`τ`, needs 1 and 0. It does not derive the 1: it takes the turbine's slope as zero (pp. 5, 7) and fits `n = 1` to "the measured responses of several
engines" (p. 6). So the model agrees with the RM on the turbine and not on the compressor, whose torque climbs over twice as fast with speed
as those engines' responses implied. I had read `τ_RM = I·N/Q` as a property of any engine; it is a fit. What the real engines
have that the model lacks (heat soaking into metal, fuel-system lag, a different chart) is NOT established here.

**Why P1b misses.** On that engine the nozzle unchokes between `ν` 0.95 and 0.90; below that the turbine's slope climbs (1.18 → 2.14) and the net slope falls. The
page's cruise engine keeps its nozzle choked throughout and nearly follows the RM's rule.

**What it means for the rung.** `τ = I·ω²/P_ref` still converts `τ` into seconds exactly (§ 1). But a model engine with an RM engine's own
inertia would answer a small fuel step 1.8 to 2.8 times faster than that engine was measured to. The page must say so beside its seconds: a right
rotor weight does not make the model's response time right. P2's `τ` bar compares `I·ω²/P`, so it is not touched.

## 9. THE RULE AS BUILT, AND THE CELLS — frozen 2026-12-28, before any rung-113 code and before any `I` or `τ`

### 9.0 Three sources added (read on the page images)

- **NASA CR-168290** (GE/NASA E3 LP turbine, scaled rig; NTRS 19900019247), Table II p. 9: stage-exit AXIAL Mach at the pitch line 0.283 (stage 1), 0.272 (stage 2).
- **NASA CR-167973** (P&W E3 LP turbine; NTRS 19840020720), Tables 4.2.4-I/-II pp. 21–22: the last blade's trailing-edge hub/tip **0.684** (0.820 on the first LP stage);
  the gas behind it, Mach 0.441 at 50.1° from the wheel's plane, so axial 0.338. *From CR-165608* (§ 2) Fig. 4.2.2-9: the E3 HP blade's mean
  section leaves at relative Mach 1.217 and foil angle 16.80°, so axial **0.352** (the foil's angle taken as the gas's); its hub/tip is 34.742/41.018 = 0.847.
- **Donachie, *Selection of Superalloys for Design*** (ch. 10), Table 5 p. 302: cast **B-1900, 8.22 g/cm³**.

### 9.1 The turbine (D47, D48)

`n`, `ψ` and each stage's gas come from rung 112's design run, on each shaft. At each rotor's exit, axial flow with no swirl:
1. **Annulus** `A_j = ṁ_j/(ρ_j·V_xj)` at axial Mach `M_x`. *Continuity.* Knob, default **0.35** (0.27–0.35 in the three real turbines above).
2. **Radius**, one mean radius per shaft: `r_m = max(U₀/ω, ½(1+f)·√(A_max/(π(1−f²))))`, `U₀ = √(Δh_s/ψ)`. *The loading limit is a least speed; a blade
   cannot reach past the hub.* Knob `f`, default **0.68**. Blade height `A/(2πr_m)`.
3. **Blades:** the diagram gives `tan β₂ = U/V_x`, `ΔV_u = Δh_s/U`; Zweifel gives the axial solidity `σ_x = 2cos²β₂·(ΔV_u/V_x)/0.9`. The section is the E3 blade's
   (§ 7 O3) scaled by the axial chord `c_x = height/AR_x`: outline area over `c_x²` = 0.4529 / 0.3162 / 0.2183 (root / mean / tip), `AR_x` = 6.276/2.946 = **2.13**, a
   knob. Metal share 0.45 / 0.53 / 0.54 hollow, 1 solid (D11). Material B-1900.
4. **Life, a reading:** root pull over the root's metal area at design speed, through § 7 O1's curve at the row's metal temperature (switch off or uncooled: the
   lower of hot spot and limit, § 8.3). Outside the data (`P` 23.8–31.1) it is reported as outside, not extrapolated.

### 9.2 The compressor (§ 3.1)

Rung 85's sizing for `ω`, `K` and the front row. Row `i` enters at the stage split's total state, `V_x = Φ_d·U_m` throughout; mean radius constant (knob: tip or hub instead).
Blades: Rotor 37's (§ 7 O3), solidity 1.471 at mid-span, `t/c` 0.081 / 0.054 / 0.031 (root / mean / tip), section `⅔·c·t`, aspect ratio 1.19, Ti-6Al-4V.

### 9.3 Discs and the sum

One uniform-stress disc under each rotor row, § 3.3's closed forms, `r_h` the row's hub, the rim pull the row's own blades' at 1.2 × design speed; Ti-6Al-4V (827.4 MPa) under
the compressor, IN 718 (861.8 MPa, its 1200 °F minimum) under the turbine. Blade pull and inertia integrate the tapered section, `F = ω²∫ρ·a(r)·r dr`,
`I = ∫ρ·a(r)·r² dr` (§ 3.3's untapered forms are its special case). `I = Σ`; `τ = I·ω²/P_ref`, `P_ref = ṁ·Δh_c` of the shaft's compressor.

**What it leaves out or bends:** no shaft, drum, bore, dovetails or seals (all make `I` lower); a disc as wide at the rim as its blades' pull needs, no wider; the E3 blade is a
cooled one, too thick for an uncooled row (`I` higher), and too short-chorded or long for an LP row (real LP aspect ratios run 3.5 to 6.3, so `I` higher).

### 9.4 The cells (bars are § 4's, untouched)

- **P2, P4:** sea-level static, `π_c` 5, 1100 K, tip Mach 1.0, one turbine stage, no cooling air, solid blades, the page's losses, thermally perfect gas (as P1), `ṁ = P/Δh_c`. `π_c` 4 and 6 beside.
- **P5, P6:** the opening design at fan ratio 1, cooling charged, **one** stage scored, three beside.
- **P7:** the opening design (two shafts, cooling charged) at the page's 3 stages, 2 beside.
- **Gates:** `τ ∝ √ṁ`; the disc against a direct integration and its flat limit; hub/tip never below the floor; loading never above `ψ`; no `I` moves a
  cycle number (nothing in the model calls this module).

## 10. PART 1 BUILT (2026-12-28) — the rotors' weights, and the predictions scored

`rust/src/rotor_inertia.rs`, `rust/tests/rung113.rs` (12 tests; every score below is pinned there and printed with `-- --nocapture`). It reads a finished design; nothing in
the model calls it, so no earlier number moves. Not on the page yet.

| | bar (§ 4) | measured on § 9.4's cell | score |
|---|---|---|---|
| P2 rpm | within ±30 % | A −4.1 %, B −4.5 %, C −23.7 % | 3 of 3 |
| P2 `I/I_pub` | [0.3, 1.0] | A **1.04**, B 0.69, C **1.41** | **1 of 3** |
| P2 `τ` | [0.7, 2.2] s | 1.43 / 0.89 / 1.22 s (published 1.49 / 1.43 / 1.48) | 3 of 3 |
| P4 spread of the three `τ` | ≥ 1.2 | 1.596 | by construction, no credit |
| P5 `τ`, opening design on one shaft | [0.4, 2.0] s | **0.441 s** (3 stages: 0.334 s) | hit, near the low end |
| P6 turbine's share of `I` | 40–70 % | **76.0 %** (3 stages: 68.3 %) | **MISS** |
| P7 `ρ = τ_L/τ_H`, opening design | [1, 3] | **1.75** (0.651 / 0.372 s); 2 stages 1.80 | hit |

**P2's sensitivity is large.** From `π_c` 4 to 6, `τ` falls about 42 % (A 1.92 → 1.11 s) and `I/I_pub` more than halves. The rebuilt engines are the right size, not a test of the model to 10 %.

**Why P2's inertia misses.** I called the bar one-sided because every omission lightens the rotor. The blade does not: § 9.1 uses the E3's blade shape, thick to hold
its cooling passages, as SOLID metal on an uncooled 1952 row (disclosed in § 9.3 before the run). The turbine is 85 % of the rebuilt engine's inertia, and that one assumption decides the
score: with the E3 blade's own hollow metal the three read 0.62 / 0.40 / 0.83, all inside (a sensitivity; the score stays 1 of 3). Engine C misses on speed too: it turns nearly as fast as B on 1.85 times the power, which one scaling rule cannot give.

**Why P6 misses.** One hot row at the loading limit is large and heavy (22 kg of 30), and its blades outweigh what I had put on the compressor's five thin titanium rows, whose masses fall
fast to the rear. Three smaller stages share the work on shorter blades and land inside the bar.

**What the opening engine shows, as readings.** Its HP turbine's blades would last about **4 hours** at the design point (448 MPa at 1172 K), the LP's 512 and 330 hours. The rule is
harsh (§ 8.1), but the direction is real: this engine's HP annulus times speed squared is about 1.5 times the E3's. The hub/tip floor sets the size of both its turbines, so their blades run
faster than the speed rung 112 charged the spin-up at (§ 8.2): LP 304 m/s against 107, HP 424 against 363. **§ 8.2's 0.3 % was worked out at 199 m/s and is too low**: by hand, `½(U² − U₀²)` on
each row's blade air (1.68 %, then 0.53 and 0.42 %) leaves out 0.8 % of the LP shaft's work, 0.2 % of the HP's, 0.3 % of both. Still small, still disclosed rather than re-solved.

**Seconds are not the engine's response time** (§ 8.5): the opening one-shaft design has `τ` 0.44 s (cooled, one stage), and the same design uncooled answers a small fuel
step in 0.435 τ (§ 8.5), so roughly 0.2 s: faster than real engines are measured to.

**Sensitivities, no bar, on P5's engine.** Discs sized to 1.2 × rung 85's redline (1.373 × design here) instead of 1.2 × design (§ 3.3 (ii)): `I` 0.865 → 1.148 kg·m², `τ` 0.441 →
0.585 s. Compressor rows at a constant hub / mean / tip radius: `τ` 0.432 / 0.441 / 0.456 s. Switch off (cooled for free, § 8.3), 3 stages: 0.331 s, against 0.334 s charged.

**Checked by hand:** compressor work 303 kJ/kg from `U_m²K/(1+l)`; the first row's blades 3.41 kg against 3.40; the one-stage turbine's blades 9.45 kg against 9.77 from rounded radii. The disc is
held to a direct integration of its own equilibrium equation.

**Then part 2, the page (§ 6; built, §§ 11–13):** seconds beside `τ` on the slams; masses, `τ`, blade life on the Engine view; D3's switch (off by default) on *Fly it*; *Controls*' "from the rotor sizes".
Two things to carry in: **O28, OPEN:** *Controls* flies rung 93's engine, whose LP turbine has no stage count, so its rotors cannot be sized yet; D48 did not settle it,
ask the user there. And seconds must use the `P_ref` of the plant that is marching, on that run's gas, not the *Design* view's.

## 11. PART 2, THE PAGE — design and predictions, frozen 2026-12-28 before any slam runs at a derived `ρ`

### 11.1 The design

- **A request of its own, `rotors`,** weighs an engine and replies per shaft: mass, inertia, rpm, `τ`, turbine share, each turbine row's life, and `ρ`; or a refusal in words.
  No existing reply gains a key, and an engine that cannot be weighed still slams and is still drawn.
- **The engine weighed is the engine that marches** (*Fly it*: its gas, its convergent nozzle, the cooled design's own throats and taps), or the *Design* view's (*Engine*). The two can
  differ a little; each says which it is. Cooling off is weighed as cooled for free (§ 8.3). `P_ref` must be the marching plant's own number: a gate, on every slam gas.
- **One clock.** The march's `s` counts HP time constants on two shafts, so seconds are `τ_H·s` for BOTH shafts, never `τ_L·s` for the LP. With the shafts taken as equal (the default),
  the march gives the LP shaft `τ_H` while its rotor asks for `ρ·τ_H`: said beside the seconds.
- **D3's switch** is the slam's own setting, off by default and written only when on. On, the two-shaft slam runs at the derived `ρ`; an engine that cannot be weighed is then refused, never run at 1.
- **Knobs** (D2, D47): the turbine's exit axial Mach number, its least hub-to-tip ratio, the discs' safety factor, on the design, written only off their defaults. The compressor's radius law stays in the
  model only (±3 % on `τ`, § 10).
- **Beside every number of seconds**, § 8.5's warning: a right rotor weight does not make the model's response time right.

### 11.2 Predictions — the page's opening slam (two shafts, cooling charged and re-set, 1100 → 1500 K in 0.5 τ, 3 τ to settle, thermally perfect gas), switch on against off

Sources: rung 43 (the overshoot rises with `ρ`), rungs 44/45 (over 25× in `ρ` the peak temperature moved about 12 %, the lowest `φ` under 2 %). Here `ρ` moves 1.75×, about a sixth of that range in logarithm.

- **W1:** the marching engine's `ρ` is in **[1.70, 1.80]** (the *Design* view's is 1.751).
- **W2:** the lowest flow coefficient of each compressor moves by **under 1 %**, both throttle modes.
- **W3:** fuel metered, the peak turbine-inlet temperature RISES, by **5 to 50 K**.
- **W4:** the LP shaft's time to 90 % of its speed change, in `τ_H`, is **1.2 to 1.75×** the equal-shaft run's; the HP shaft's is longer too, by **under 1.3×**; both modes.
- **Settled by construction, no credit:** the steady ends do not move.

## 12. PART 2a BUILT (2026-12-28) — the request, the knobs and the switch, in the model; W1–W4 scored

`rust/src/sandbox_seconds.rs` (op `rotors`), `SlamSettings::weights`, three knobs on `Settings`; gates in `rust/tests/sandbox_seconds.rs`. All 642 earlier check requests reply byte for
byte as before. The weighed power is the marching plant's own to 1e−9 on four gases, cooled (both ways) and not, one shaft and two. The opening slam's unit of time is **0.372 s**.

| | bar | measured, equal → the rotors' own weights | score |
|---|---|---|---|
| W1 `ρ` | [1.70, 1.80] | **1.750** | hit |
| W2 lowest `φ` | under 1 % | temperature: LP 0.8970 → 0.8996, HP 0.9195 → 0.9198; fuel: LP 0.8912 → 0.8936, HP 0.9132 → 0.9132 | 4 of 4 |
| W3 peak temperature, fuel | +5 to +50 K | 1697.8 → 1712.9 K, **+15 K** | hit |
| W4 LP time to 90 % | 1.2 to 1.75× | 1.94 → 2.62 τ (1.35×); fuel 1.44 → 2.08 (1.44×) | 2 of 2 |
| W4 HP time to 90 % | longer, under 1.3× | 1.90 → 1.88 τ; fuel 1.46 → **1.38** | **0 of 2** |

**Why the HP half of W4 misses.** I reasoned that a shaft waiting on a slower partner waits longer. The plant says otherwise. Probed at one HP speed with the LP 3 % slower, on the UNCOOLED plant (W1–W4 ran on the cooled one): at a held temperature the HP's
rate does not move to three digits (0.0655 both ways; a colder, thinner inlet, rung 39's one-way street), and at held fuel it RISES (0.0754 → 0.0835), because a slower LP delivers less air, the same fuel burns hotter, and
the hotter gas drives the HP turbine harder. So on metered fuel a heavy LP shaft makes the HP shaft quicker and its turbine hotter: W3 and W4's miss are one effect.

## 13. PART 2b BUILT (2026-12-28) — the page

*Fly it*'s slam: seconds under the time axis, in the time to 90 %, in the stop notes and beside the move's knobs; a note with the rotor's weight, § 8.5's warning, and, with the shaft weights
equal, that the LP's own weight asks for 1.75 τ. The switch *Shaft weights* on two shafts; a pinned run keeps its own `τ` and is said to when it differs. *Engine*: the table
*The rotors, weighed*. Three knobs, *Rotor weights*, on *Design* and *Engine*. Checked in a browser against the native replies, a shared link, reset and the refusals included.

**A sentence I nearly shipped was wrong.** I would have told the reader that a higher stage loading lengthens the HP blade's 4 hours. Run first: loading 1.2 / 2 / 3 leaves it at 448–451 MPa and 4 h; the exit Mach
0.35 → 0.5 takes it to 337 MPa and 29 h. The annulus the gas needs sets the pull (`σ ∝ A·ω²`), not the blade speed (`tests/rung113.rs`, `no_radius_relieves_a_turbine_blade`, already said so).

**Left open:** O28 (*Controls*), the user's (settled in § 14). The computed turbine sizes do not reach the drawing.

## 14. O28 SETTLED — the turbine's stage count on *Controls* (user, 2026-12-29: "add stage knob in controls")

Written before any *Controls* rotor is weighed. The rule is the one § 13 / the spec proposed.

- **The knob:** `stages`, `n` = 2 to 6 turbine stages in all, default 3 (rung 112's). ONE is on the high-pressure shaft, `n − 1` on the low-pressure one. *Why:* it is rung 112's
  own split, and rung 93's engine has exactly one cooled HP stage already.
- **It moves the rotors only.** The march's LP turbine stays one block with a given efficiency, so the count cannot reach a run: it sets the LP rotor's rows, hence `τ_L`. The clock is
  `τ_H`, and one HP stage is fixed: so **the seconds cannot move with the knob either; the LP rotor's weight and `ρ = τ_L/τ_H` do.** `ρ` stays the user's knob: the rotors' own value is shown beside it.
- **The stages** (§ 9.1's rule on the rig's stations): HP rotor exit = station 44 charged, 45 uncooled, `Δh_H` across it, `U₀² = Δh_H/ψ`. LP: `Δh_L = (h45 − h5)/(n − 1)` a rotor, equal work,
  one polytropic efficiency that ends on station 5, `U₀² = Δh_L/ψ`. *Why it holds:* each shaft's balance closes on its own block, however that block is divided.
- **The metal:** each blade at the lower of its hot spot and its limit, hollow where the hot spot is above it. Uncooled and at the user's own shares the turbine is weighed as cooled for free (§ 8.3); the
  rig's LP turbine is uncooled always (rung 93), so its blades are weighed that way always.
- **The size:** the rig's march is per 1 kg/s, and `τ ∝ √ṁ` (P3), so a size must be named: **20 kg/s at the design flight** (250 K, 50 kPa, Mach 0.85), *Design*'s default airflow. Fixed and said on the page.

**Predictions** (opening *Controls* settings, uncooled and re-set): **C1** `τ_H` in [0.3, 1.2] s (thin air: a bigger face than the opening design's for the same airflow, a slower shaft).
**C2** `ρ` at `n` = 3 in [1.2, 3]. **C3** `ρ` falls from `n` = 2 to 3 (one row at the loading limit is large and heavy: § 10's P6) and rises again by 6.
**C4** (a gate) `P_ref/ṁ` is the marching plant's own on both shafts, to 1e−9; four times the airflow gives twice `τ` and the same `ρ`.

### 14.1 Built and scored (2026-12-29)

`rotor_inertia::try_rig`; the request `rotors` with `"controls"`; `stages` and `weights` on `ControlsSettings`, written only off their defaults. The switch is D3's, planned for *Controls* in § 6: without it the
count would reach no run at all. All 668 earlier check requests other than `controls_defaults` (which gains the two keys) reply byte for byte as before.

| | bar | uncooled | cooling charged | score |
|---|---|---|---|---|
| C1 `τ_H` | [0.3, 1.2] s | 0.183 s | 0.188 s | **MISS** |
| C2 `ρ`, 3 stages | [1.2, 3] | 2.18 | 2.18 | hit |
| C3 `ρ`, 2 → 3 → 6 stages | falls, then rises | 2.34 → 2.18 → 2.09 | 2.35 → 2.18 → 2.08 | first half hit, second **MISS** |
| C4 power; `√ṁ` | 1e−9 | | | gate holds |

**Why C3's second half misses.** The hub/tip floor sets the LP turbine's radius at every count, not the loading. So more stages do not shrink the wheel, as I had assumed; each row carries `1/n` of the work on a chord
`1/n` as long, and the total metal barely changes. What is left is the shorter blades of the front rows, which only ever lighten the rotor, by less each time.
