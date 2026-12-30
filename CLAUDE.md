# Turbojet Cycle Simulator

A station-by-station model of a single-spool turbojet (Brayton cycle). It takes
flight + design conditions and produces the gas state at every station, the
thrust, the efficiencies, and a T–s diagram.

**The deliverable is understanding, not the tool.** The code is the medium that
forces every thermodynamic assumption into the open. Optimize the work for
teaching, not for features or polish.
**Direction (user, 2026-10-06): a SANDBOX** — the user changes components and designs and watches
the engine respond. A new effect ships as KNOBS with every result shown, not a pass/fail verdict;
the web page running the Rust model live is `docs/sandbox/` (slices 1–5 built; plan `docs/plans/sandbox-plan.md`).

> **⚠ This file is a REFERENCE / index — not a handout.** Keep it compact.
> The rung table is **one line per rung**; each rung's derivation, assumptions,
> honest concessions, reduce-to-prior contract and verification gates live in its
> **spec** (`docs/rungN-spec.md`), not here. "Deferred seams" is a **one-line-per-entry
> status map** (`BUILT BY RUNG N` | `NEGATIVE → doc` | `OPEN`), never an essay.
> A guard test (`rust/tests/claude_md_reference.rs`) fails if this file exceeds its
> size budget: **if it trips, move detail into a spec — do not raise the budget.**
> **Write each new rung row in ≤350 bytes** — name, HEADLINE, cross-rung verdict.
> No measured numbers, no mechanism, no class names (those live in the spec and § Layout).

## The rungs

The model is built in cumulative **rungs** — each adds one physical effect and is anchored to a
published case. All rungs are live; the current scope is **rung 117**.

**Families** (contiguous): 1–6 cycle · 7–24 NOx & mixing · 25–30 nozzle/turbine marches ·
31–33 off-design steady · 34–37 1-spool transient · 38–45 two-spool · 46–52 fuel limiters ·
53–56 + 61 airflow levers (steady) · 57–60, 62–63 schedules · 64–68 valve/lag/cascades ·
69–84 reference splits & rank · 85 blade-speed walls · 86–89 three levers, valve reference, slow & asymmetric valve · 90–94 customer bleed, turbine cooling, shaft offtake, metal limit, burner hold · 95–96 governor in the slam, inferred thrust (knobs) · 97 unchoked nozzle, two shafts · 98–101 corrected tables, speed axis, below choke, airflow off the line · 102 afterburner · 103 steady matchers below choke · 104 LP-turbine flow law · 105 HP-turbine vane law (a knob, off) · 106 governor beside the slow limiter · 107 governor beside the realistic release · 108 two-speed temperature limiter · 109 turbofan (design point) · 110 turbofan flown · 111 turbofan on charts · 112 cooling air charged · 113 real seconds · 114 turbofan slammed · 115 mixed exhaust · 116 flown · 117 slammed. **Read-only diagnostics: 7–30, 36, 41, 44, 45**; all else
STRUCTURAL / DYNAMIC — an operating point, via § Layout's ladders.

| Rung | Adds (one-line hook) | Spec |
|------|----------------------|------|
| 1  | The **ideal** Brayton cycle: frozen, calorically-perfect, lossless. | `SPEC.md` |
| 2  | **Real components** — isentropic `η_c/η_t`, pressure losses `π_d/π_b/π_n`, `η_b`, `η_m`; dual cold/hot gas. | `docs/rung2-spec.md` |
| 2b | **Polytropic** `e_c/e_t` as a first-class knob beside the isentropic one (the `η_c < e < η_t` asymmetry). | `docs/rung2b-polytropic.md` |
| 3  | **Thermally-perfect** gas — `cp = cp(T)` via NASA gas tables (CPG kept as the closed-form branch). | `docs/rung3-variable-cp.md` |
| 4  | **Reacting products** — composition tracks `f`; the burner becomes an implicit `f = g(f)` solve. | `docs/rung4-reacting-products.md` |
| 5  | **Fork B** — NASA `a6` restored ⇒ the burner heat release (LHV) is **derived**, not assumed. Provably ≡ rung 4. | `docs/rung5-fork-b.md` |
| 6  | **Chemical equilibrium** — dissociation (`CO/H₂/OH/O/H`), `Kp = exp(−ΔG°/RuT)`. Cycle barely moves; AFT drops ~115 K into the real band. | `docs/rung6-spec.md` |
| 7  | **Thermal NOx** — extended Zeldovich as a kinetic trace diagnostic. **Inverts rung 6**: NO does *not* equilibrate. | `docs/rung7-spec.md` |
| 8  | **Combustor zoning** — two zones (near-stoich **primary** → **dilution**). EI_NO lifts from the mixed-out ~zero into the **ICAO band**. | `docs/rung8-spec.md` |
| 9  | **Rich primary / RQL** — primary allowed rich (`φ_p ≤ 2`); the NO-vs-φ **bell** peaks near stoich and collapses rich. | `docs/rung9-spec.md` |
| 10 | **Finite-rate quench** — a `τ_q` knob resolves the dilution in time: a rich primary's T rises through the stoich peak and **re-makes** NO. | `docs/rung10-spec.md` |
| 11 | **Physical mixing** — `JetMixing(J,…)` **derives** `τ_q` from the jet momentum-flux ratio. EI_NO falls **monotonically** in `J` — **mean-field ⇒ no mixing optimum**. | `docs/rung11-spec.md` |
| 12 | **Spatial unmixedness** — `Unmixedness(S,…)` splits the quench into bulk + under-mixed core. EI_NO **turns back up**, min pinned **AT `C_opt`** — the recovered **Holdeman optimum**. | `docs/rung12-spec.md` |
| 13 | **Resolved mixing PDF** — `MixingPDF(S,…)`: a mean-preserving **β-PDF** over the ideal bell. **Mechanism separation** — variance pins the *location*; the *climb* was rung-12's dwell. | `docs/rung13-spec.md` |
| 14 | **Equilibrium-vs-frozen nozzle** — `Gas.nozzle_flow(…)` brackets the frozen production nozzle against a shifting-equilibrium expansion. **Dormant** lean, **earns its keep hot**. | `docs/rung14-spec.md` |
| 15 | **PDF through the finite quench** — `QuenchPDF(S,…)` carries rung-13's β-PDF through the dwell chain; both mixing mechanisms **combine**: a **finite floor**, far flank **climbs** again. | `docs/rung15-spec.md` |
| 16 | **PDF through the quench, PER POCKET** — `PocketQuenchPDF(S,…)`: each pocket through its OWN quench. A lingering pocket **cools** ⇒ **sublinear** dwell, **erodes** rung-15's far flank. | `docs/rung16-spec.md` |
| 17 | **Exhaust-NO clamp ladder** — `Gas.exhaust_no_clamp(…)`: three mixing-fidelity models through the rung-14 nozzle. Mixed-out **HIDES** super-eq NO; bulk fires **IN-BAND**, per-pocket everywhere. Ordering certified. | `docs/rung17-spec.md` |
| 18 | **Transported-variance closure** — `TransportedPDF(S,…)`: a variance-decay ODE. **NEGATIVE**: a 0-D transport **cannot derive** `C_opt` — the optimum needs the spatial spacing `S`. | `docs/rung18-spec.md` |
| 19 | **Super-equilibrium O & prompt NO** — lifts the eq-O lower bound every NO number since rung 7 carried. Both refute "rich primary explodes": super-eq O is **T-driven**; prompt survives where thermal dies. | `docs/rung19-spec.md` |
| 20 | **Super-eq O *through the quench*** — threads the rung-19 lift into `_quench_no`. **Inverts** intuition: the lift is **modest & peak-concentrated**. Clamp still dormant at station 4. | `docs/rung20-spec.md` |
| 21 | **Super-eq O through the IDEAL-BELL PDF integrals** — discharges the last eq-O seam; rung-20's hybrid dissolves. A **shape-preserving consistency lift** (location/shift/sign unmoved). | `docs/rung21-spec.md` |
| 22 | **Resolved cross-plane / spatial PDF** — `SpatialPDF(S,k_p,…)`: the **INVERSION of rung 18**. Resolving the y-z cross-plane makes `C_opt` **EMERGE as an OUTPUT**. Uniformity, not emissions, is the headline. | `docs/rung22-spec.md` |
| 23 | **Derived dwell spectrum** — `SpatialDwellPDF(S,k_p,…)`: develops the cross-plane in **TIME**, each pocket its OWN `τ(ξ)`. The **ξ–τ correlation** (rich-pockets-dwell-longest) **ADDS NO**. | `docs/rung23-spec.md` |
| 24 | **Locally-resolved mixing time** — `SpatialLocalPDF(S,k_p,…)`: each cell its OWN rate `ω`. `τ_mix` cancels. **SPLIT**: `F(C)` U-shaped (min AT `C_opt`, derived) but `⟨EI⟩` stays monotone — localizes the RATE, not the SCALE. | `docs/rung24-spec.md` |
| 25 | **Finite-rate nozzle chemistry** — `FiniteRate(Da,…)` / `finite_rate_nozzle`: Damköhler flow between rung-14's bounds. **THREE-state** picture (F frozen / I irreversible-fast ceiling / R unreachable reversible); reduces to FROZEN, not equilibrium. | `docs/rung25-spec.md` |
| 26 | **Freeze-out** — `FreezeOut(L,…)` / `freeze_out_nozzle`: a local **anchored** `Da(T,p)` clock (GRI-Mech, zero new constants). The freeze point **MOVES with `Tt4`**; density-driven (refutes rung-25's own framing). | `docs/rung26-spec.md` |
| 27 | **NO freeze-out** — `NOFreezeOut(L,…)` / `no_freeze_out_nozzle`: the frozen-NO assumption every NO number carried since rung 7 is **EARNED** (`Da_NO≪1` from entry). Kill test **INVERTS** rung 26 (both terms agree). | `docs/rung27-spec.md` |
| 28 | **The rung-26-coupled NO march** — `CoupledNOFreezeOut(L,…)`: rung-27's clock on rung-26's relaxing pool. Verdict **CONFIRMED**, both reasons **CORRECTED** (heat-release channel + the β<1 repair). | `docs/rung28-spec.md` |
| 29 | **The shifting turbine** — `shifting_turbine(…)` / `_work_limited_expand`: is FREEZING the turbine earned? **EARNED at design**, bites hot — rate-independently. The **RATIO ≠ ENERGY** cross-rung correction. | `docs/rung29-spec.md` |
| 30 | **The choked convergent nozzle** — `Nozzle(convergent=True)` / `_sonic_throat`: is FULL EXPANSION earned? **Not at design** for a convergent engine; the **pressure term rescues 87%** of the momentum deficit. | `docs/rung30-spec.md` |
| 31 | **Off-design matching** — `OffDesignMatcher`: the **first STRUCTURAL rung** — `π_c` becomes an **OUTPUT** on a fixed-hardware running line (no compressor map). `τ_t` **drifts** on the real gas, const on CPG. | `docs/rung31-spec.md` |
| 32 | **Component-map matching** — `MapMatcher` + `ComponentMap`: CORRECTS rung 31's "hardware IS the map" — the work is map-free but `π_c`/`ṁ`/`N` need the map; `N` enters via speed lines. | `docs/rung32-spec.md` |
| 33 | **Subsonic-nozzle matching branch** — `OffDesignMatcher._match_subsonic`: the second matching mode below unchoke. **INVERTS rung 31** — `τ_t` **varies even on CPG** (structural coupling through `π_c`). | `docs/rung33-spec.md` |
| 34 | **The spool transient** — `SpoolTransient`: the **first DYNAMIC rung** — `N` a **STATE** under the shaft-inertia ODE. The finding is the ratio `r=τ_fuel/τ_spool`, not the tautological "`I`-independent shape". | `docs/rung34-spec.md` |
| 35 | **Fuel metering — `Tt4` an OUTPUT** — `SpoolTransient.equilibrium_fuel/integrate_fuel`: meters **fuel**, `Tt4` floats. CORRECTS rung 34 — a fuel step → **TIT overshoot** and an **enlarged** surge excursion (the two limits coupled). | `docs/rung35-spec.md` |
| 36 | **The surge line** — surge methods on `SpoolTransient` + `ComponentMap.with_phi_surge`: pure diagnostic. `φ_surge` **imposed** but the **sign survives** — surge margin **thin at LOW power**; confirms + sharpens rung 34. | `docs/rung36-spec.md` |
| 37 | **The two internal clocks** — `CombustorTransient`: plenum (volume-filling) **CONFIRMS** rung 34's concession; metal (heat-soak) **CORRECTS** it (history-dependent, surge-protected, accel-lag). | `docs/rung37-spec.md` |
| 38 | **Two-spool matching** — `build_two_spool_turbojet` / `TwoSpoolMatcher`: the **first TWO-SHAFT** rung. A **THIRD choked throat** (`A45`) chains rung-31 `(★)` twice; compressor-η is a **terminal leaf** (no 2×2 solve) — a no-map artifact. | `docs/rung38-spec.md` |
| 39 | **Two-spool + component maps** — `TwoSpoolMapMatcher`: **refutes** rung 38's prediction, **confirms** its verdict — the map opens **ONE arrow HP→LP** (`π_LPC` cancels). Two speeds ⇒ **slip `N_L/N_H`**, inverting rung 32. | `docs/rung39-spec.md` |
| 40 | **The two-shaft transient** — `TwoSpoolTransient`: both speeds **STATES**, one parameter `ρ=τ_L/τ_H`. `ρ`'s power **SPLITS** — powerless over stability, decisive over a **MAP-created complex** inter-spool mode. | `docs/rung40-spec.md` |
| 41 | **The two-spool surge line** — surge methods on `TwoSpoolMapMatcher`: the exposure **SPLITS onto the LP spool**. A **LIVE** zero-new-constant `π*=γc^(γc/(γc−1))`; corrects rung 36's mechanism, its verdict survives. | `docs/rung41-spec.md` |
| 42 | **Interstage bleed** — `TwoSpoolBleedMatcher`: the project's **first STEADY mass extraction**. Bleed is a **new DoF on the LP spool and NOT the HP**; the "penalises HP" hypothesis is **refuted**. | `docs/rung42-spec.md` |
| 43 | **Two-shaft fuel metering** — `TwoSpoolFuelTransient`: rung-35 control on rung-40's plant. The two spools sit at **DIFFERENT points in ONE overshoot loop**, so **NEITHER clock governs it**; the **currency-circularity** trap. | `docs/rung43-spec.md` |
| 44 | **The transient two-spool surge line** — the accel drives BOTH spools toward surge, the **LP eats ~1.6–2.2×** (rung 41 survives dynamically), but the excursion is **SCHEDULE-slaved**: `ρ`-invariant, ramp-rate-driven, **mode-independent**. | `docs/rung44-spec.md` |
| 45 | **The transient surge line on the FUEL path** — rung 43's `Tt4`-overshoot is `ρ`-MONOTONE yet **never reaches the reference-free surge object** (raw min `φ` `ρ`-invariant <2%): a **currency trap on the surge axis**. Fuel ENLARGES the approach, compresses the LP-eats-more ratio. | `docs/rung45-spec.md` |
| 46 | **The TIT topping governor** — the **first fuel-side FEEDBACK**. Holding `Tt4≤Tt4_max` rebates surge on the **LATE non-binding HP** spool but is **MACHINE-ZERO on the EARLY binding LP** one: a relief **SPLIT**, the debit paid upstream of the governor's window. INVERTS rung 35. | `docs/rung46-spec.md` |
| 47 | **The lagged topping governor** (`τ_gov`; clip AMOUNT a 3rd state) — a first-order lag is a **TRAILING-edge** tool, so it cannot reach the EARLY LP min: `relief_lp=0` EXACTLY at moderate `r`, ERODED at fast `r`. **Cost of realism**: it breaks the redline hold (~55→190 K). | `docs/rung47-spec.md` |
| 48 | **The `Wf/pt3` acceleration schedule** — the **FEEDFORWARD** min-select leg. **UNIFIES 46/47**: a fuel-side limiter rebates a spool **IFF it engages UPSTREAM of THAT spool's OWN surge minimum**; `m` is an ENGAGEMENT-TIME dial, NOT rung 44's ramp-rate lever. | `docs/rung48-spec.md` |
| 49 | **The φ / surge-margin FEEDBACK limiter** — watches the **PROTECTED variable**; first window with BOTH edges inside the ramp. **HEADLINE: a limiter acts on a spool through BOTH edges, on DIFFERENT clocks** — engagement credits, release **DEBITS**, so an LP floor debits the HP. Inverts 41/44/45. | `docs/rung49-spec.md` |
| 50 | **The release edge, ISOLATED** (`s_off` — forced, stateless) — the closing edge **RELOCATES BOTH SPOOLS' MINIMA TO ITSELF**, under a two-branch `min` law. **THE SEAM CLOSES**: rung 48's immunity is **TIMING, not clip SHAPE**. | `docs/rung50-spec.md` |
| 51 | **The release RATE** (`τ_rel`, a stateless fade) — **the debit is NOT a functional of the applied-fuel trajectory**: the two HARD releases at a fade's own ends bracket it pointwise, yet the faded run lands **OUTSIDE** both. It answers to the **RATE**. | `docs/rung51-spec.md` |
| 52 | **The asymmetric fast-attack / slow-release LAG** — the **realisable** limiter 50/51 forced; `τ_rel` is never *read* pre-crossing, so the leg **PINS ITS OWN TRIGGER**. **HEADLINE: a self-releasing limiter CANNOT DEBIT THE SPOOL IT WATCHES** ⇒ rung 50's watched-side debit is an **ARTIFACT OF FORCING**. | `docs/rung52-spec.md` |
| 53 | **The VARIABLE STATOR** — the **first lever that moves the surge FLOOR**; both channels DERIVED, **zero new constants**. **HEADLINE: a margin is a DISTANCE, so a floor-moving lever makes it COORDINATE-DEPENDENT** — which **BOUNDS** rungs 36–52's `φ`-currency. Thrust-neutral, paid in **SHAFT SPEED**. | `docs/rung53-spec.md` |
| 54 | **The stator-row THROAT** — rung 53's refused half; shape DERIVED, LEVEL disclosed, every verdict a **threshold ON** it. **HEADLINE: so is a CONSTRAINT'S SEVERITY** — an upstream throat can **BIND, NEVER RELIEVE**, so capacity cannot buy back rung 53's overspeed. **CORRECTS** its turning-point concession. | `docs/rung54-spec.md` |
| 55 | **The STAGE STACK** — the compressor stops being ONE block; kinematics DERIVED (rungs 36–53 read the FRONT stage all along — **BOUNDED**), `K` a resolution. **HEADLINE: a POSITIONAL lever buys relief from the part it does not move**; and the row count has an **INTERIOR optimum**. Discharges rung 54's seam. | `docs/rung55-spec.md` |
| 56 | **PER-ROW CAPACITY** — rung 54's throat per ROW; the profile FIGHTS the loading ⇒ the binding row **MIGRATES** with power. **HEADLINE: a resolved machine's two binding rows are DIFFERENT rows — different END *and* SPOOL — and the one lever reaches only the wrong one.** **CORRECTS rung 54's** pure-LP exposure. | `docs/rung56-spec.md` |
| 57 | **The STATOR SCHEDULE on the TRANSIENT plant** — rung 53's lever inside an accel. **HEADLINE: a wall-moving lever has NO CLOCK** — its design-point law still predicts it off design, so rungs 46–52's engagement-timing law is a **POINT**-mover property: their CLOCK **BOUNDED**. **CORRECTS rung 53's P5.** | `docs/rung57-spec.md` |
| 58 | **The COMPOSITE min-select** — the stator schedule BESIDE a fuel-side leg. **HEADLINE: two levers DO NOT SUPERPOSE**, and a pair composes only in coordinates neither moves — a `φ`-referenced leg **cannot compose at all**. **CONFIRMS rung 57** on the delivered credit; **EXTENDS rung 53** to composability. | `docs/rung58-spec.md` |
| 59 | **The MATCHED schedule** — the fuel leg re-derived on the plant it runs on. **HEADLINE: a schedule's ORDINATE cannot see a stator, only its INDEX can**, so matching is **pure RE-INDEXING** — a no-op when the lever leaves the abscissa alone. **Discharges rung 58's concession as VACUOUS.** | `docs/rung59-spec.md` |
| 60 | **The MATCHED `φ` FLOOR** — rung 58's refused repair. **HEADLINE: a floor PINS its own coordinate**, so re-referencing to the wall a stator cannot move buys ADMISSIBILITY but leaves a TAUTOLOGY (`=v` / `=0`, exact). A leg that SETS a minimum cannot compose, in ANY coordinate. **CORRECTS rung 58's diagnosis.** | `docs/rung60-spec.md` |
| 61 | **Stator + BLEED together** — rungs 36/41's concession, both halves. **HEADLINE: a compensating lever buys back the COORDINATE, not the BILL** — the `φ`-debit goes exactly, 73–102% of the overspeed stays (it was a loading REBATE). "Takeover" **REFUTED**; **CORRECTS rung 53's** per-spool cleanliness. | `docs/rung61-spec.md` |
| 62 | **The BLEED SCHEDULE beside the stator schedule** — rung 61's seam. **HEADLINE: a state-fed schedule's LOOP has a SIGN** (`dn/d·`), so the bleed **AMPLIFIES** where rung 57's stator self-cancels; two loops through ONE state don't compose (**ONE-WAY**). **CORRECTS rung 61's** superposition. | `docs/rung62-spec.md` |
| 63 | **FUEL + BLEED on one plant** — rung 62's seam. **HEADLINE: a fuel schedule's TABLE has exactly two guards, and only a MASS-extracting lever reaches them** — so rung 59's invariance is about the core-mass identity, not about schedules. **BOUNDS 58/59; EXTENDS 60.** | `docs/rung63-spec.md` |
| 64 | **The φ-REFERENCED BLEED LIMITER** — rung 63's seam; the first CLOSED loop on an airflow lever. **HEADLINE: a limiter's LAW cannot buy PROTECTION, only its PRICE** — the ceiling is the lever's AUTHORITY, so feedback's whole content is the BILL. **INVERTS 61; BOUNDS 46–52's CEILING** as 53 did their currency. | `docs/rung64-spec.md` |
| 65 | **The LAGGED VALVE** — rung 64's seam; the position a THIRD STATE. **HEADLINE: a lag repairs the SOLVE without removing the DEGENERACY** — two loops on one variable stay redundant, the mode just moves into the STATE. Bandwidth is a 2nd hardware axis and PURE LOSS. **SHARPENS 64 §3; LOCALISES its §4 bound.** | `docs/rung65-spec.md` |
| 66 | **The TWO-LAG CASCADE** — rung 65's seam. **HEADLINE: two loops on one variable are ONE loop with the RATES ADDED** — `R_q·C_g ≡ 1` is an IDENTITY, so `det J ≡ 0`: a 2nd limiter buys BANDWIDTH, not AUTHORITY (38x credit erosion). **CORRECTS 65** — the freeze was the MANIFOLD; **EXTENDS 64**. | `docs/rung66-spec.md` |
| 67 | **CASCADE A — two loops on TWO variables** — rung 66's seam. **HEADLINE: ONE SCALAR sets both faces** — it ends the degeneracy (so the pair buys AUTHORITY) and opens a ringing window, then damps it: **admissible, unobservable**. **SPLITS rung 66 § 8.** | `docs/rung67-spec.md` |
| 68 | **THREE loops on ONE variable** — rung 66's seam; a φ STATOR limiter beside the valve and the fuel leg. **HEADLINE: `n` loops on one variable are ONE loop with ALL `n` RATES ADDED** — rank ONE at every `n`, so only the CYCLIC product tests it. **EXTENDS rung 64**: authority is inert in company, binding alone. | `docs/rung68-spec.md` |
| 69 | **THE REFERENCE SPLIT** — rung 68's stator, referenced to **INCIDENCE**. **HEADLINE: a loop's COORDINATE decides whether it adds a ZERO or a RANK** — `zeros = n − m`, `m` = CONSTRAINT count. `det J` is BLIND to it; `c1` is not. Freed pair RINGS iff the lever fights itself. **CORRECTS rung 68's** reading. | `docs/rung69-spec.md` |
| 70 | **THE GENERIC SPLIT** — rung 47's `Tt4` GOVERNOR as the odd loop; rungs 68/69's seam from BOTH sides. **HEADLINE: the split buys the RANK, but the RING needs the odd constraint to be a SECOND WALL ON THE SAME LEVER** — the floor is rung 67's `ζ`. **RETIRES rung 68's** cyclic summary. | `docs/rung70-spec.md` |
| 71 | **THE FULL SPLIT** — rung 69's INCIDENCE stator beside the governor: `n`=`m`=3, **ZERO zeros**, the last cell. **HEADLINE: a constraint can be INDEPENDENT in RANK and REDUNDANT on the BAND**, so `zeros`=`n−m` counts GRADIENTS, not LIVE loops; `det J` finally ≠0 and FACTORS. **CORRECTS rung 70's** erosion law. | `docs/rung71-spec.md` |
| 73 | **THE APPLIED REFERENCE** — rung 72's sharpest seam: a leg reads the fuel actually burnt. **HEADLINE: `F_r≠0` HOLDS yet the BLOCK SURVIVES — triangularity is MIN-SELECT's, not the reference's**; the masked pole hits the ORIGIN, so `zeros` gains `n_masked` and `det J` DIES. **CORRECTS rung 72's** ledger 110×. | `docs/rung73-spec.md` |
| 72 | **TWO LOOPS ON ONE ACTUATOR** — rung 52's fuel leg beside the governor; `n`=4, rungs 70/71's seam. **HEADLINE: a shared actuator adds a SWITCH BETWEEN PLANTS, not a loop** — min-select MASKS a leg, so ONE plant IS rung 68/69/70/71 by AUTHORITY and `zeros`=`n_live`−`m_live`. **CLOSES `n`=4 by REFUTING it.** | `docs/rung72-spec.md` |
| 74 | **THE DEMAND COORDINATE** — rung 73's sharpest seam: a leg lags the fuel it ALLOWS. **HEADLINE: a STATE's coordinate is PURE BILL — no rank, and the cut moves by the SCHEDULE'S SLOPE**; the redline break is the COORDINATE. **CORRECTS 47 and 73 §0.2.** | `docs/rung74-spec.md` |
| 75 | **THE ANTI-WINDUP DEVICE, DECLARED** — rung 74's accident given a RATE. **HEADLINE: a device is decisive on the SPECTRUM and inert on the RANK** — the masked pole leaves the ORIGIN and `det J` REVIVES, yet the term is in the masked ROW, so `n_live`≤3 a FOURTH time. **CORRECTS rung 74's** residual. | `docs/rung75-spec.md` |
| 76 | **THE FUEL-DEPENDENT CAP** — rung 73 § 11's seam, deferred by 73/74/75; zero new constants. **HEADLINE: a device in a leg's LAW reaches only the MASKED leg, one in the PLANT THE LEGS READ only the AUTHORITATIVE one** — so the obstruction is the COMPOSITION. **BOUNDS rung 48.** | `docs/rung76-spec.md` |
| 77 | **THE STIFFNESS LEDGER** — rung 76 § 8's seam, REFUTED; no knob, constant or plant code. **HEADLINE: a solve's sensitivity is a FORCING OVER A SLOPE, so `1/(1−c)` is the SLOPE HALF of ONE leg** — the others' set points are CONSTANTS: a stiffness, never a gain. | `docs/rung77-spec.md` |
| 78 | **THE RESIDUAL GAUGE** — rung 77 § 9's seam, CLOSED by REFUTING it; one swept knob, zero constants. **HEADLINE: a residual's SLOPE is a GAUGE, its root's UNIQUENESS is not** — `1/(1−c)` reaches ∞ without moving `dw*/dq`, but a SECOND root COLLIDES at `k·c`=1. **CORRECTS rung 77 § 3; BOUNDS rung 76 § 3.** | `docs/rung78-spec.md` |
| 79 | **THE STATE COORDINATE** — rung 78 § 9's 4th seam: rung 60's incidence for rung 49's `φ`, zero constants (`T_c`/`v` CANCEL). **HEADLINE: a coordinate is a GAUGE the PLANT cannot REACH** — the branch making a leg AUTHORITATIVE restores the original one, so the two sets are DISJOINT. **BOUNDS rung 78.** | `docs/rung79-spec.md` |
| 80 | **THE SPLIT WALL** — rung 74's arrest seam: the airflow legs get their OWN margin `sm_air`, zero constants. **HEADLINE: a LEVEL split separates loops on the CONSTRAINT, never the two on one ACTUATOR** — the four-loop cell OPENS, `n_live`≤3 a SIXTH time. **CORRECTS 74: the arrest is the walls' COINCIDENCE.** | `docs/rung80-spec.md` |
| 81 | **THE AUTHORITY CLOCK** — rung 80's seam: the MIRROR cell, fuel leg holding. **HEADLINE: a leg that never holds the ACTUATOR has no CLOCK** — a masked `τ` moves the march by NOTHING, bit-for-bit, yet decides where it holds. Authority is the LAG's, not the SET POINT's. **BOUNDS 80; CORRECTS 74's "pure bill".** | `docs/rung81-spec.md` |
| 82 | **THE THRESHOLD'S OWN LAW** — 81's seam, answered **NO**. **HEADLINE: a criterion read FORWARD inherits the SIGN of its own reference** — it reports where the reader STARTED, so only the FIXED POINT lands. **BOUNDS 81 to the trajectory it labels.** | `docs/rung82-spec.md` |
| 83 | **THE CORRECTOR'S OWN BAR** — 82's seam, answered **NO**. **HEADLINE: a bracketing solve locates a SIGN CHANGE, a corrector needs a ROOT** — on a `min`-built residual those differ, and 1 of 5 ramps has NONE. **CORRECTS 82 § 6 — the SIDE is free.** | `docs/rung83-spec.md` |
| 84 | **THE MARCHED MINIMUM'S STAIRCASE** — 83's map seam. **HEADLINE: a minimum over a MARCHED set is a reading on a MOVING GRID BOUNDARY, so the residual carries the march's own SAWTOOTH** — a missing root is a crossing landing on a step. **CORRECTS 83's reason, CONFIRMS its verdict; SCALES 82's step control.** | `docs/rung84-spec.md` |
| 85 | **THE BLADE-SPEED WALLS** — a physical blade speed; `K`, `C`, a REDLINE become OUTPUTS; the first rung shipped as KNOBS (+ the user's rounding knob `λ`). **HEADLINE: holding design incidence CANCELS the map slope** (lumped), so `λ` reaches a schedule only via the droop. **BOUNDS 55's resolution.** | `docs/rung85-spec.md` |
| 86 | **FUEL + BLEED + STATOR on one plant** — an eight-cell cube, every fuel limiter, shipped as KNOBS. **HEADLINE: a third lever adds no coupling, only a CLOCK** — the limiter re-reads the stator–bleed pair at a moved minimum, or pins it; a `φ` floor STARVES the statored run. **EXTENDS 58; CLOSES 63's seam.** | `docs/rung86-spec.md` |
| 87 | **THE CONTROLLED VALVE beside the stator schedule** — rung 64's valve watching `φ` or INCIDENCE, as KNOBS. **HEADLINE: beside a wall-moving lever a loop must watch the WALL, or it pays to undo the lever**; valve and fuel floor on different walls STARVE the run. **BOUNDS 64's ceiling.** | `docs/rung87-spec.md` |
| 88 | **THE SLOW VALVE on a moving target** — rung 87's incidence valve given rung 65's lag, as KNOBS. **HEADLINE: an exact law has no slack for a slow actuator** — re-tuned to one margin, the `φ` valve is dearer instant, cheaper slow enough. **BOUNDS 87's price; BOUNDS 65's "pure loss" to its own coordinate.** | `docs/rung88-spec.md` |
| 89 | **THE ASYMMETRIC VALVE** — rung 88's slow valve opening at one speed, closing at another, as KNOBS. **HEADLINE: each valve is priced by ONE edge** — incidence by its opening, `φ` by its closing — so the closing speed moves the verdict BOTH ways. **SPLITS 88's crossover; CONFIRMS 52 on airflow.** | `docs/rung89-spec.md` |
| 90 | **THE CUSTOMER BLEED** — air the aircraft takes off the HP delivery, as KNOBS. **HEADLINE: a different arrow** — the HP gains its own freedom (away from surge, no `π*`); the LP is pushed toward surge at high power, so the LP valve bleeds MORE. **BOUNDS 42; lowers 64's ceiling by a load.** | `docs/rung90-spec.md` |
| 91 | **TURBINE COOLING AIR** — HPC air rejoining before (vane) or after (blade) the HP rotor, as KNOBS. **HEADLINE: air that comes back is cheap in thrust, dear in surge margin** — it back-pressures A45, so the HP arrow REVERSES at high power and the LP loses its relief. **BOUNDS 90; BOUNDS 31's pin.** | `docs/rung91-spec.md` |
| 92 | **SHAFT-POWER OFFTAKE** — a generator load on the HP or LP shaft, as KNOBS. **HEADLINE: a bleed is a power offtake plus air thrown away** (exact): on the HP shaft both spools go toward surge at every power; the LP shaft is nearly free. **CORRECTS 90's HP mechanism; EXPLAINS 42.** | `docs/rung92-spec.md` |
| 93 | **METAL TEMPERATURE** — Gauntner's NASA correlation on 91's vane and blade air, as KNOBS. **HEADLINE: cooling never stops the engine, and on fixed hardware it cools its own coolant** — so fixed and fresh engines trade places, at a crossing that rises as cooling worsens. **DISCHARGES 91's concession.** | `docs/rung93-spec.md` |
| 94 | **A BURNER THAT CARRIES THE LOAD** — each throttle holds thrust or HP speed, the burner floating, as KNOBS. **HEADLINE: carrying the generator relieves the compressors** — an LP-shaft one becomes a stall-margin GAIN; holding HP speed is not holding thrust. **CORRECTS 92's concession.** | `docs/rung94-spec.md` |
| 95 | **A GOVERNOR IN THE SLAM** — the throttle holds thrust, HP speed or `Tt4` all along the move, the limiters cutting, as KNOBS. **HEADLINE: holding thrust makes a fast slam HOTTER** — more fuel than the ramp at every point. **CORRECTS 94's seam; 40 a special case.** | `docs/rung95-spec.md` |
| 96 | **A GOVERNOR THAT INFERS THRUST** — read from the pressure ratio or the fan speed via a steady table, as KNOBS. **HEADLINE: an accelerating engine is a loaded engine** — at a given pressure ratio both pass less air, so thrust beats the belief; fan speed misses far more. **DISCHARGES 95's concession.** | `docs/rung96-spec.md` |
| 97 | **THE UNCHOKED NOZZLE ON TWO SHAFTS** — the LP turbine expands only as far as the nozzle can push the gas out. **HEADLINE: the back-pressure slows the LP shaft** (alone only on the pin: 104), and the jet gives more thrust. **DISCHARGES 38/40's concession.** | `docs/rung97-spec.md` |
| 98 | **THE CORRECTED TABLES** — three control tables made once at the design flight, read elsewhere via `δ`/`θ`, as KNOBS. **HEADLINE: a correction undoes only what changes the engine's inside** — pressure exact, temperature nearly; a Mach change moves only the thrust. **DISCHARGES 96's concession.** | `docs/rung98-spec.md` |
| 99 | **THE SPEED AXIS** — the three tables at eight flight speeds, blended, or the thrust recomputed, as KNOBS. **HEADLINE: a grid leaves the BEND of thrust against speed** — short where it bends up, over where the nozzle bends it down; the formula, the airflow guess (choked). **DISCHARGES 98's concession.** | `docs/rung99-spec.md` |
| 100 | **BELOW CHOKE** — the jet's push from the reading, the LP shaft rebalanced for the fan speed, two slow speed tables, as KNOBS. **HEADLINE: an unchoked engine leaves the table's one line** — the push is exact, the fan formula overshoots; a second number (flight speed) brings it back. **DISCHARGES 99's seam.** | `docs/rung100-spec.md` |
| 101 | **THE AIRFLOW OFF THE LINE** — the formula's air from the speed tables or an exhaust sensor (lag knob), as KNOBS. **HEADLINE: a steady table cannot see an accelerating engine; a nozzle sensor can, until it is slow** — exact if instant, worse than the tables when slow. **DISCHARGES 100's seam.** | `docs/rung101-spec.md` |
| 102 | **THE AFTERBURNER** — a second burner behind the turbine: design, Fly it, lit in the slam, as KNOBS. **HEADLINE: what the throttle holds decides the sign** — a held nozzle costs thrust holding `Tt4`, adds it on metered fuel; by the rule no shaft moves. | `docs/rung102-spec.md` |
| 103 | **THE STEADY MATCHERS BELOW CHOKE** — all six re-solve with the LP turbine free. **HEADLINE: below choke the HP spool hears the LP compressor** — rung 39's one-way street opens through the nozzle (its sign: 104). **DISCHARGES 97's steady seam.** | `docs/rung103-spec.md` |
| 104 | **THE LP TURBINE'S THROAT WAS NEVER CHOKED** — a flow law (ellipse default; two rows, one row, the old pin) replaces A45's pin, as KNOBS. **HEADLINE: below choke the back-pressure slows BOTH shafts.** **CORRECTS 97, 102 (HP overspeed), 103 (a sign).** | `docs/rung104-spec.md` |
| 105 | **THE HP VANE IS NOT CHOKED AT A NORMAL REACTION** — a reaction law beside A4's pin, a KNOB off by default (the user's, once its cost was measured). **HEADLINE: the premise was wrong, the consequences nearly right**; below choke the vane hands back a little of 104's HP slowdown. **CONFIRMS 104.** | `docs/rung105-spec.md` |
| 106 | **THE GOVERNOR BESIDE THE SLOW LIMITER** — rung 95's governor as the demand of rung 47's lagged cut, as KNOBS. **HEADLINE: a stateless governor beside a lagged limiter WINDS UP** — the cut stored on the climb is paid back after it: hotter, then the thrust SAGS. **BOUNDS 95; 47's LP miss: timing.** | `docs/rung106-spec.md` |
| 107 | **THE GOVERNOR BESIDE THE REALISTIC RELEASE** — rung 52's fast-cut, slow-release lag off rung 95's governor, as KNOBS. **HEADLINE: holding thrust, at the page's slowest cut the sag is the CUT's** — the engine runs ahead, then sags; a fast cut leaves the release's. **BOUNDS 106's seam and 52's rate verdict.** | `docs/rung107-spec.md` |
| 108 | **THE TWO-SPEED TEMPERATURE LIMITER** — rung 52's fast-cut, slow-give-back lag on the redline, governed and open, as KNOBS. **HEADLINE: a fast cut ends most of the overshoot but STORES more**, so beside the governor the slow give-back is paid in thrust TIME. **BOUNDS 106; CONFIRMS 107.** | `docs/rung108-spec.md` |
| 109 | **THE TURBOFAN** — a fan on the same turbine blows a second stream around the core, on the design point, as KNOBS. **HEADLINE: the best fan does NOT make the two jets equally fast** — the fan jet leaves near the turbine and fan efficiencies times the core's. Bypass 0 IS 6, bit for bit. | `docs/rung109-spec.md` |
| 110 | **THE TURBOFAN FLOWN** — rung 109's fixed turbofan off design on the two-shaft engine; bypass ratio an OUTPUT. **HEADLINE: a fan closes rung 38's triangle and opens the core nozzle** — the LP shaft hears the HP compressor; below choke 104's law slows the HP. Bypass 0 IS 38, bit for bit. | `docs/rung110-spec.md` |
| 111 | **THE TURBOFAN ON CHARTS** — a fan chart and an HP-compressor chart on rung 110's engine, both stall margins; *Fly it* flies it, two shafts at bypass 0. **HEADLINE: a fan opens the street rung 39 kept one-way** — a weaker fan lowers the HP compressor's pressure ratio; the edge of running names its reason. | `docs/rung111-spec.md` |
| 112 | **THE COOLING AIR CHARGED** — every sandbox engine pays for the air its metal needs, as KNOBS; the page opens charged. **HEADLINE: an engine cut for its cooling air is not one that has it added** — the stall bill goes and part throttle gains; lit, the fuel saving turns to a cost. **BOUNDS 91, 93.** | `docs/rung112-spec.md` |
| 113 | **REAL SECONDS** — the rotors get a weight (blades, discs), so `τ` reads in seconds, as KNOBS. **HEADLINE: one rotor's weight sets the UNIT, only the ratio of two moves the answer** — a heavy LP shaft makes the HP quicker; real engines are slower. **DISCHARGES 34; CONFIRMS 44, 45.** | `docs/rung113-spec.md` |
| 114 | **THE TURBOFAN SLAMMED** — rung 111's engine in rungs 40/43's march, cooled or not, its fan weighed, as KNOBS. **HEADLINE: a fan is slammed by its slow shaft** — the push comes late, while the fan's own stall danger shrinks and in cruise turns round. **BOUNDS 44; CONFIRMS 45.** | `docs/rung114-spec.md` |
| 115 | **THE MIXED EXHAUST** — the fan's air joins the core's gas before one nozzle, cooled or not, an afterburner behind, as KNOBS. **HEADLINE: a mixer wants its two streams level, so a weaker fan** — it saves fuel flying, can cost it standing. Design point only. **EXTENDS 109; LIFTS its afterburner refusal.** | `docs/rung115-spec.md` |
| 116 | **THE MIXED EXHAUST FLOWN** — rung 115's engine throttled on its frozen pipe, cooled or lit, as KNOBS. **HEADLINE: throttled back, the bypass air takes the room the core leaves** — in cruise the stall danger moves from the fan to the HP compressor; the saving fades. **DISCHARGES 115; BOUNDS 31's pin.** | `docs/rung116-spec.md` |
| 117 | **THE MIXED EXHAUST SLAMMED** — rung 116's engine in rung 114's march, cooled or not, as KNOBS. **HEADLINE: the bypass air takes the room the lagging core has not filled** — in cruise the fan is spared, the core's compressor pays; it overshoots hotter. **DISCHARGES 116; CONFIRMS 104.** | `docs/rung117-spec.md` |

## Working contract (from SPEC.md — these override convenience)
- **Derive before you code.** For each station, write the governing equation and
  a one-line physical justification (why it holds) *before* implementing it.
- **Show the work.** Every run prints the full station table (Tt, pt, …) so the
  numbers can be watched propagating.
- **Pure components.** Each component is `apply(state, gas) -> state` with no
  hidden state (Turbine and Nozzle diverge their signatures by design).
- **Conservation checks are assertions**, run on every execution (not as
  separate tests). See SPEC.md / docs/rung2-spec.md § Conservation checks.
- **Stop and explain surprises.** If a number looks off, reason about the
  physics rather than silently moving on.
- **Every new rung reduces to its predecessor**, exactly and by test (`X=None` ⇒
  the prior code path). This is the project's spine — see any `docs/rungN-spec.md`.

**Current scope (rung 117).** The **cycle solve** is a thermally-perfect, reacting,
dissociation-equilibrium gas (`Gas.reacting_equilibrium()`) through ideal + real components
(rungs 2/2b's knobs, mutually exclusive; specified exit pressure). The burner root-finds `f` over the scale-B
absolute balance, then freezes the station-4 mixture through turbine + nozzle; Fork A/B and
frozen-products gases are kept alongside. **Everything from rung 7 up is a diagnostic *beside*
the cycle**, reached through **separate entry points** that leave the default
`build_turbojet(…).run(…)` design run **bit-for-bit rung 6**.

## Deferred seams — status map
One line per seam — `BUILT` (detail in its spec) · `NEGATIVE → doc` · `OPEN`.

**BUILT — every seam numbered 25–83 was closed by the SAME-NUMBERED rung.**
Never re-open one, and never re-enumerate them here.

**Investigated, NEGATIVE — not shipped, not a rung (facts live here + the doc):**
- Resolved `τ_res` from the nozzle area-schedule (26's seam a) — `docs/tau-res-negative.md`.
- Finite-rate turbine march (29's seam a) — `docs/turbine-march-negative.md` (`I_turb ≡ S`).
- Locally-resolved mixing **SCALE** — `docs/mixing-scale-negative.md` (unanchored exponent `p`).
- Anchored `δ(J)` law via a JICF trajectory — `docs/mixing-jicf-anchor-negative.md` (a SECOND unanchored exponent).
- Lagged/filtered `pt3` sensor on 48's leg — `docs/pt3-sensor-lag-negative.md` (CONFIRMS 48, corrects its SIGN).
- A limiter with BOTH edges inside the ramp — `docs/both-edges-limiter-negative.md`. Closes the WHOLE `pt3`-filter family; **UPGRADES 48's law**.
- **PER-ROW BLADING** (56's seam) — `docs/per-row-blading-negative.md`. **OVER-DETERMINED** ⇒ capacity inert. **CORRECTS 55.** Its § 5 anchor: BUILT BY 85.
- The **φ-RATE limiter** (60's seam) — `docs/phi-rate-limiter-negative.md`. **Fuel's authority over `φ` INVERTS between LEVEL and DERIVATIVE**. BOUNDS 49; the one negative with a gate.

**Checked, CONFIRMATION / CORRECTION — not a rung:**
- 72–77's **marches** + 74's **arrest** — `docs/rungs72-77-march-audit.md`, `docs/rung74-arrest-interval.md`. The arrest is an **INTERVAL**; no shipped march arrests. **CORRECTS 78/79; CLOSES 79's window seam.**
- Rung 79 § 9's **gap** — `docs/rung79-gap-margin.md`. Its § 5 march **STANDS STILL**; residual = rung 77's `1/(1−c)`. **CORRECTS 79.**
- "Earned at design" over `π_c` (`docs/rung29-pi-c-margin.md`, NOT protective) and `M0` (`docs/rung29-M0-margin.md`, monotone-protective).
- `β<1` over `π_c` — `docs/rung28-beta-margin.md` (β pressure-invariant; higher `π_c` protective).
- Solver repairs (sandbox plan §§ 14/26/36–40/42): march, turbine + HP map walls (RULE); `below_ceiling` ON (CORRECTS 65 § 3); back-pressure per FLIGHT; a below-idle rule; lean wall per run; 33's double root; 34's low-speed wall (10-10 … 10-21).

**Still OPEN — the live to-build list:**
- **The real spatial / transported-CFD PDF** — the standing mixing ceiling (22–24 are a Gaussian-plume cartoon; needs an anchored SCALE + spread law).
- **A per-pocket clamp that fires AT THE BURNER** (`max_a>1` at station 4) — a slow-enough freeze on a cooling pocket (20/21).
- **Detailed Fenimore** (`CH+N₂→HCN`) and **super-eq-O radical decay** — need new species / a relaxing pocket.
- **Reacting-gas fuel control** (35/43 defer — the forward burner asserts against an equilibrium gas).
- **Rungs 69–117's seams — in each rung's spec, not here.** `n`=4 needs a 4th non-fuel lever or a non-`min` composition; every route TRIED (72–76, 80) is CLOSED.
- **Rung 37's internal clocks on two shafts** + the combined 3-state.
- A **real hardware/CFD map + surge line** (32's concession, doubled on two spools).
- **Feeding a shifted/marched state into the production cycle** — a re-foundation, not a rung.

## Conventions
- **SI units throughout** (K, Pa, kg/s, m/s, J/kg). Convert kPa → Pa internally.
- The cycle runs in **total (stagnation)** quantities `Tt, pt`; convert to
  static only at the nozzle exit (station 9) for exhaust velocity.

## Layout
The code is the Rust crate `rust/`. The deleted Python lives at tag **`python-final`**; every `engine.py:N` / `test_rungN.py` citation means that tag.
- `rust/src/gas.rs` — **the core.** `FlowState`; the dual-section `Gas` (cold/hot; CPG closed form / TPG NASA
  integrals), its factories and the equilibrium Newton. `components.rs` — the five pure
  components (`Inlet … Nozzle`, rung 30's choke, rung 31's `choked_mfp`, the burner's `f = g(f)` /
  equilibrium solve). `engine.rs` — chains them, solves the shaft balance, scores performance.
- **Beside the cycle:** `nox.rs` (rungs 7–24 — NOx, zoning, the mixing closures, the nozzle
  bracket, the clamp ladder) and `march.rs` (25–30).
- **The matcher / transient ladders**, one module per family, then per rung: `matcher.rs` (31, 33)
  → `map.rs` (32) → `spool.rs` (34–36) → `combustor.rs` (37) → `two_spool.rs` (38, 39, 41) →
  `two_spool_transient.rs` (40, 44) → `bleed.rs` (42) → `fuel_transient.rs` (43, 45, and the
  fuel-side limiters 46–52) → `stator.rs` (53–54) → `stage.rs` (55–56) → `stator_transient.rs`
  (57–60) → `stator_bleed.rs` (61) → `bleed_transient.rs` (62–63) → `limited_bleed.rs` (64) →
  `lagged_bleed.rs` (65) → **exactly ONE module per rung, 66→110** (`two_lag.rs` … `flown_turbofan.rs`); 112–117 are several, listed in their specs.
  A rung = a core + a `const` fn-pointer table, reducing to its predecessor; **each module's
  header names its rung, its spec what it adds**, so this entry never grows.
- `rust/src/main.rs` + `panels/` + `pyfmt.rs` — the CLI: the design-point tables and **one panel per
  rung**, held byte-equal to the last Python run's output by `tests/cli_golden.rs`. It writes
  `ts_diagram.json`; `plot_ts_diagram.py` (matplotlib, the one Python file — it draws, no physics)
  turns that into `ts_diagram.png`.
- `rust/tests/` — per-rung `rungN.rs`; the `*_oracle.rs` gates, Rust ≡ PyPy bit for bit against the
  Python's committed outputs in `rust/oracle/` (one licensed divergence, the equilibrium
  floor fix: `tests/common/eq_floor.rs`); `fingerprint.rs`, the only **ABSOLUTE-value** gate
  (its CPython anchor is kept as the audit record); `phi_rate_limiter_negative.rs`, the only
  NEGATIVE with a gate; `coverage_ledger.tsv` — where every Python test went.
- `docs/visuals/` — the **BUILT** charts page: `cargo run --release -- visuals` writes
  `data.json` and splices it (`-- splice` only splices). Cycle, rung or notes change ⇒
  rebuild **and republish**; `tests/visuals.rs` gates the joints.
- `docs/sandbox/` — the SANDBOX page (not a rung): `src/sandbox.rs` + one `src/sandbox_*.rs` per view + `src/atmosphere.rs`, browser shell
  `rust/sandbox-wasm/`. Cycle/template change ⇒ `rust/sandbox-wasm/build.ps1` + commit (gated) + republish. See its README.
- `docs/rungN-spec.md` (contents: see the banner); `docs/plans/rungN-anchor-*.md` — that rung's
  verified anchor data. `docs/plans/` holds the plan/tasks.

## Commands
From the repo root; every `cargo` command takes `--manifest-path rust/Cargo.toml` (or run in `rust/`).
- Run the model: `cargo run --release` (writes `ts_diagram.json` HERE) · chart: `python plot_ts_diagram.py`.
  Chart data alone: `-- ts-diagram`; the pages: `-- visuals` / `-- splice`; one panel:
  `-- panel NAME` (`--write` captures a Rust-owned panel's golden, `rust/oracle/rust_owned/`).
- **The gate: `powershell -File rust\test-all.ps1`** — **EVERYTHING** (~3 870 tests, 281 programs incl. the sandbox
  browser check), 8 at a time, below-normal; `-Only 'rung8* lib'` builds and runs only those. GitHub runs it on every push
  (10 Windows shards, ~11 min). Built with `--profile gate` (`docs/plans/todo-test-runtime.md` § 8).
- **Iterate: `cargo test --profile gate --test rungN`** — one binary. Run what a change can reach.
- **WHEN to run the gate:** at session end (unless run shortly before), and after a code change.
  NOT at session start, NOT on a docs-only change, NOT "just to be sure", and **NEVER to refresh
  a timing** — take that from a run already happening, or leave it stale.

## Stack
**Rust**, stable, **no dependencies** (by decision). Python survives only as `plot_ts_diagram.py`
(`requirements.txt`: matplotlib). The Python model, its pytest suite and the PyPy venv live at tag
`python-final`; the port's record is `docs/plans/todo-rust-port.md`.
