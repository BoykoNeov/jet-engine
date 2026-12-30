# The web sandbox

`turbojet-sandbox.html` — **open it with a double-click** (or double-click `Start Jet Engine.cmd` at the repo root). One self-contained, offline file: change
the engine's design and watch it respond. Every number is computed by this repository's Rust model,
compiled for the browser and embedded in the page (no server, no network, no dependencies).

Plan and decisions: `docs/plans/sandbox-plan.md`. The standard atmosphere's derivation and anchor:
`docs/plans/sandbox-anchor-atmosphere.md`.

## Slice 1 — the design point (shipped 2026-10-06)

**Knobs:** altitude and "warmer than a standard day", linked both ways to the air temperature and
pressure (1976 US Standard Atmosphere; typing a pressure makes the altitude its pressure altitude);
flight Mach number; compressor pressure ratio; turbine-inlet temperature; air mass flow; inlet
recovery (the model applies its supersonic recovery law on top, above Mach 1); compressor and
turbine efficiency, isentropic or polytropic; combustion efficiency; burner and nozzle pressure
ratios; shaft efficiency; nozzle (fully expanded / set exit pressure / fixed convergent); gas model
(rungs 1–6, opening on equilibrium chemistry — the production cycle).

**Readouts:** thrust, specific thrust, TSFC, efficiencies, the station table, the T–s diagram (the
burner and exhaust legs as curves), and **pin & compare** (freeze a design, see every change).

**A standing engine (Mach 0) runs** on this view (2026-11-12, plan § 48): no ram, thrust from the jet alone,
propulsive and overall efficiency exactly 0. Since plan § 49 (roadmap A3) Fly it, the throttle slam, Controls and the
lit afterburner run it too: each solver has a `standing` switch, off by default (so rung 41's Mach 0 refusals stay), which
the page's own solvers turn on.

**A design that does not run** shows why, in plain words, beside the model's own message. Cheap
cases are caught before the solve (`sandbox::precheck`); the rest are the model's own assertions,
translated by `sandbox::explain` — whose seven entries are the seven messages a 13 000-design sweep
actually produced, each driven by a test.

**An efficiency split that counts the pressure push** (roadmap A6, 2026-11-15). The model splits overall
efficiency into thermal × propulsive using the jet's *speed* alone. A jet that leaves the nozzle above the outside
pressure (the fixed convergent nozzle, or a set exit pressure) also pushes with its pressure, which that split leaves
out, so with the convergent nozzle "thermal" reads low and "propulsive" above 100 %. The page adds a second split,
computed in `sandbox::equivalent_jet` (on the page only; the model's own scoring is recorded bit for bit and stays).
Derived before coding — per kg of air, `f` the jet's fuel-air ratio (all the fuel, with an afterburner), `h` the fuel's
heating value, `V0` the flight speed, `F_s` the specific thrust:

1. **The equivalent jet speed** — the speed a fully expanded jet of the same mass would need for the same thrust:
   `(1+f)·V_eq − V0 = F_s`, so `V_eq = (F_s + V0)/(1+f)`. It is above the real jet speed when the jet leaves above
   the outside pressure, below it when the jet leaves below it, and equal to it when fully expanded.
2. **Thermal efficiency** — the jet's kinetic-energy gain at that speed, per unit of fuel energy:
   `η_th = ((1+f)·V_eq² − V0²) / (2·f·h)`. It counts the pressure push at what it actually buys in thrust.
3. **Propulsive efficiency** — thrust power per that energy gain, computed on its own (not as a quotient, so the
   product check below can fail): `η_p = 2·F_s·V0 / ((1+f)·V_eq² − V0²)`.
4. **The product** is `F_s·V0/(f·h)`, the overall efficiency, whatever `V_eq` is — so the overall figure does not
   move, only how it is shared out.
5. **Where it stays at or below 100 %.** Denominator minus numerator in 3 is `(1+f)·(V_eq − V0)² − f·V0²`, so
   `η_p ≤ 1` exactly when `(1+f)·(V_eq − V0)² ≥ f·V0²`. The pressure push no longer lifts it past 100 %; near zero
   thrust (`V_eq` close to `V0`) the fuel's own mass still can, as it can in the speed-only split. Standing still,
   `V0 = 0` gives `η_p = 0`, as before.

The reply carries `V_eq`, `eta_thermal_eq` and `eta_propulsive_eq` (Design and Fly it, which share the reply);
a value that is not a finite number goes out as null and shows "–", so the new rows can never stop a design that runs.
Held by `rust/tests/sandbox.rs` (`the_equivalent_jet_split_*` and `fly_it_carries_the_equivalent_jet_split`).

## Slice 3 — fly the engine you designed (shipped 2026-10-07)

Press **Fly it**: the design's hardware is frozen (turbine and nozzle throat areas, design flow and
speed), and the throttle and the flight move instead. The engine finds its own pressure ratio,
airflow and shaft speed. One solver: rung 34's spool balance on a rung-32 compressor map, with
rung 36's stall margin read off the solved point (`sandbox::fly`, plan § 10).

**Knobs:** throttle (turbine-inlet temperature); the flight knobs (now moving the flight, not the
design); the gas (opens on the thermally perfect gas, live at ~20 ms a point; the equilibrium gas
takes ~1 s and runs when a slider is let go); the compressor map shape (three invented,
representative shapes); the stall line (a chosen number, not data).

**Readouts:** shaft speed, pressure ratio, airflow, stall margin (labelled "trend only"), the
operating point's map efficiencies and flow coefficient, the station table, the T–s diagram, and a
compressor map: speed lines, the stall line, the running line streamed one throttle at a time, and
the current point.

**Two things the sandbox does that the shipped solvers do not** (a third — the nozzle pushing against
the flight's own air pressure, which the sandbox used to set itself — moved into the model 2026-10-16:
`docs/plans/sandbox-plan.md` § 26):
- **The stall margin is read off the solved point** instead of re-solving it (rung 36's
  `surge_margin` solves twice), and its constant-flow half uses a non-crashing copy of the map read,
  held bit-equal to the original wherever that answers.
- **Its failures have their own plain words** (`sandbox::explain_fly`): below idle, overspeed, a low
  throttle in fast flight, no workable speed. Each is driven by a measured failing point, from a
  27 610-call sweep.

**Propulsive efficiency can read above 100 %** in fly mode, for two reasons the page names: the
model's efficiency split counts the jet's speed only, and a convergent nozzle high up releases the jet
well above the outside pressure; and near zero thrust (idle) the fuel's own mass, counted as
accelerated, dominates both the thrust and the jet's energy gain (135 % measured at an unchoked idle
point with the jet at outside pressure). Overall efficiency is unaffected. Since roadmap A6 the page
leads with the equivalent-jet split (slice 1 above), which removes the first reason, not the second.

## Slice 2 — size the blades (shipped 2026-10-07)

Press **Blades** (size the blades): rung 85 as knobs, on its OWN two-spool engine (two compressors on two
shafts — not the *Design* engine, which has one), at 250 K / 50 kPa / Mach 0.85
(`sandbox_blades.rs`, plan § 11).

**Knobs:** the two compressor pressure ratios and the design turbine-inlet temperature; the gas
(rung 85's perfect gas, or thermally perfect); the map shape (rung 55's five, as equals); the blade
knobs — hub-to-tip ratio, airflow level (design tip Mach), material strength ÷ density (titanium
Ti-6Al-4V the one cited preset), overspeed factor, design flow coefficient, the rounding knob λ, the
droop switch — one set for both spools or one each; the stator lever (one block / every row / front
row) and its spool.

**Readouts:** per spool, which limit binds, both limits' blade speeds, stage counts (continuous and
whole), blade and tip speeds, pre-swirl, design Mach numbers, capacity, the redline; a staircase
chart (stages and redline against the airflow level at λ 0, 1 and yours); and the lever against both
redlines over a throttle grid, streamed one throttle at a time on its own Worker — which a knob move
KILLS mid-point, because one thermally-perfect point can take seconds.

**What it adds to the model:** on a table gas, rung 85's sizing now reads γ and cp at each face's
temperature (before, the gas's scalar 1.4); the perfect gas keeps its path bit for bit
(`tests/rung85.rs`). A lever throttle where the two-spool match fails (nozzle unchoked, the jet below
outside pressure, a turbine past the gas tables — all at low throttle) is refused in plain words
BEFORE the schedule runs, through the matcher's own non-crashing twin.

## Slice 4 (A) — slam the throttle (shipped 2026-10-07)

Inside **Fly it**: move the throttle from a starting setting to the fly throttle and watch the engine
take its time (`sandbox_transient.rs`, plan § 12). The shaft speed is a state that lags (rung 34).
Two ways to move the throttle, side by side: **temperature commanded** (rung 34 — the turbine-inlet
temperature follows the move by fiat) and **fuel metered** (rung 35 — the fuel follows it, the
temperature is an output and overshoots on a slam).

**Knobs:** the starting throttle, how long the move takes and how long the run continues afterwards
(in τ, the shaft's own response time; rung 113, below, says what that is in seconds), which mode(s).
The move must last a whole number of the march's 0.02 τ steps (measured: one ending between steps, or
an instant step, moves the peak temperature by 20–70 K with the step size).

**Readouts:** turbine temperature, shaft speed, thrust, fuel flow, pressure ratio and flow coefficient
against the stall line, against time, with the steady points before and after; a table (peak
temperature and overshoot, highest pressure ratio, lowest flow coefficient, time to 90 % of the speed
change, the end state); both runs' paths on the compressor map. Each run is computed on its own Worker,
killed when a knob moves. Pin & compare overlays a pinned run.

**A run that stops early is a result.** The model's marcher stops and drops its error; the sandbox
replays the failed step through the same public calls (bit-equal to the march, `tests/sandbox_transient.rs`)
and says why, by kind: the fuel-air ratio passing 0.05, the fuel-metered solver's search edge (the
overshoot outran the model); the unchoked-nozzle solve's known gap; on a fast commanded power cut, a
commanded temperature that has fallen to the compressor's own exit temperature (the burner would need
no fuel or less — a flame-out); a time step too coarse for a very fast shaft (Mach 3.3). Until
2026-10-10 a commanded cut also stopped when the airflow search's FIRST trial asked the burner to cool
the air; rung 34's march now walks that trial in (plan § 14), and the cuts it stopped run through. Since
2026-10-21 a low throttle on a hot or fast day, below about 0.6 of design speed, is solved too (plan § 42):
the endpoint search and the march step past rung 34's low-speed wall, and Fly it refuses a point with no
positive thrust below idle, in words. A crash in a steady solve names
the throttle it happened at. The equilibrium gas is refused: the model cannot meter fuel on it.

## Slice 4 (B) — Controls (shipped 2026-10-08)

Press **Controls**: a throttle slam on a SEPARATE two-shaft engine (the *Size the blades* engine at its
opening settings, perfect gas), with the fuel controls and one airflow lever as switches
(`sandbox_controls.rs`, plan § 12, what the build found § 12.10). Both shaft speeds lag; the fuel is metered
and the turbine temperature overshoots.

**Knobs:** map shape (four), the LP shaft's response time against the HP's, the two throttles, how long the
fuel move takes and the run continues. **Switches**, each with its number: turbine temperature limiter and its
lag (rungs 46/47), acceleration schedule (48), stall floor on either compressor, watching the flow coefficient
or — with the stators moving — blade incidence (49/60), realistic fast-in slow-out release (52); the airflow
levers: stators, bleed valve, or both together, scheduled on speed (57/62; "both" since rung 86, plan § 15);
the bleed valve can instead open on its own to hold an LP flow coefficient, watching the flow coefficient or
blade incidence (rungs 64/87, plan § 16), instantly or slowly with its own time constant (rungs 65/88, plan
§ 17). The aircraft can take air off the HP compressor's delivery — a share, or a fixed amount that is a larger
share at low power (rung 90, plan § 19) — and the turbines can be cooled with HP-compressor air that comes back,
in front of the HP rotor (vane air) or behind it (blade air) (rung 91, plan § 20). A generator can load
either shaft — a share of that turbine's work, or a fixed power that is a larger share at low power
(rung 92, plan § 21). The turbine's metal can be read along the run (rung 93, plan § 22): both
metal temperatures at every point against their limits, from a cooling technology, a material year and a part life —
off by default, since uncooled the metal is over its limit at every opening throttle (while the cooling air is charged, as the page opens, the readings come with it). With the generator on, each end of the move can hold
the thrust or the HP speed the engine gives there with the generator off, the burner temperature floating to carry the
load, and the metal limit can stop it (rung 94, plan § 23). And the move itself can be **governed** (rung 95, plan § 24):
the throttle's quantity — burner temperature, thrust or HP speed (by a commanded rate or a proportional gain) — follows a
straight line from the start's value to the end's, a governor sets the fuel to give it, and the limiters (and the metal
cap) cut what it asks for; where it asks for more than the engine can burn, or less than it can run on, it is held at
that edge and marked. A governed thrust can be **read** the way a real control reads it (rung 96, plan § 25): from the
pressure ratio across the engine or from the fan speed, turned into thrust by a table of steady points (made on the
engine with the generator off, or on this one). The thrust chart then shows the thrust the control believes beside the
thrust the engine gives. Since rung 106 (plan § 43) the governor also runs beside the temperature limiter's **lag**
(rung 47): the limiter's slow cut is measured off what the governor asks, so it overshoots the limit further than on the
plain ramp and stores a cut that it pays back after the move — the governed thrust climbs, then sags. The lag starts at
0.1 τ with the governor on, and each speed governor has a tighter edge beside it (HP speed: time constant 0.1 or gain 10;
fan speed: 0.15 or 7 — faster settings are worked out too roughly there; switching the lag on moves a knob past its edge
to it, and says so); and a run that starts above the limiter's temperature is refused (a working limiter would
not let the engine settle there), as is one whose governor already asks for more than the limiter allows at the start; where the leftover cut would take the fuel below what the engine burns, it is held
at that edge and marked as the minimum-fuel stop. Since rung 107 (2026-11-10) the governor also runs beside the
**realistic release** (rung 52: the acceleration schedule's and the stall floor's cut comes in fast and lets go slowly;
the temperature limiter stays instant on top): the cut is measured off what the governor asks, so it cuts more than
twice as deep as on the plain ramp. Holding thrust, the slow cutting-in lets fuel through first, the engine runs ahead
and the thrust then sags, a slower letting-go deepening the sag a little; on the plain ramp or with the instant limiter
it never falls (under the other holds the governor sags without any lag). Since plan § 45 (2026-11-11) the cutting-in time
can be as fast as a real limiter's, down to the page's 0.02 τ: faster than 0.2 τ the run is worked out on a step four
times finer (0.005 τ) and every one of those points is drawn, because part of a fast cut's sag is shorter than 0.02 τ.
There the sag is about a third as deep and grows with the letting-go time (holding thrust on the schedule, a 0.02 τ
cut: about 0.5 % of the thrust step letting go over 0.1 τ, 1.5 % over 0.4 τ, 3 % over 1.6 τ, against 4.1 % for a
0.2 τ cut); such a run takes about four times as long. Beside the governor the letting-go time must be at least 0.1 τ,
each speed governor keeps rung 106's edge (switching the governor or the release on moves a knob past its edge to it,
and says so), and a run whose governor already asks for
more fuel than the schedule or the floor allows at the start is refused, as is the release beside rung 106's lag, the
slow valve or the slow exhaust sensor (two lags at once). Since rung 108 (2026-11-11) the temperature limiter's lag can
work at **two speeds** — *"…cuts fast, gives back slowly"*, ticked by default once the lag is on: it cuts in at its own
time (from 0.02 τ, the page's default) and gives the fuel back at the lag knob's time, then labelled *Giving back*;
untick it for rung 47's single lag. A fast cut ends most of the overshoot (holding thrust, about 60 K over the redline
at 0.02 τ against about 270 K for the single lag at 0.2 τ; about 24 K without the governor), but it stores a deeper
cut, so beside the governor the slow give-back is paid in thrust time: the thrust still sags after the move (2–4 % of
the step) and reaches 95 % at about 2.2 τ for a 0.2 τ give-back — not within the run for 0.4 τ or slower. Without the
governor it never sags. Beside the governor such a run is always worked out on the 0.005 τ step, so it takes about
five times as long as rung 106's did (about 3 s on the page). Since plan § 47 (2026-11-11) rung 106's single lag beside
the governor runs on that same 0.005 τ step too: at the page's 0.02 τ step, runs beside the stall floor or the schedule
came out slightly different from a finer step's. It now takes about four times as long (about 1.6 s for the default
slam, up to ~9 s for the slowest requests tried, which carry the HP-shaft generator), and at equal times the two-speed box ticked or unticked gives the same run.

**Flight (plan § 27, 2026-10-16):** the *Flight* fieldset's altitude and "warmer than a standard day" (linked to the
air temperature and pressure, as on *Fly it*) also fly this engine, and since plan § 29 (2026-10-18) so does the
flight Mach number. The hardware stays as designed at 250 K / 50 kPa / Mach 0.85; every steady point and the march run
in the new air at the new speed, and time stays in the design flight's spool time constant, so the same move reads
slower — and runs hotter — up high or slow. The speed governor's two step-checked limits scale with the density of the
air the engine takes in (the ram included: a smaller gain in denser air, a longer time constant in thinner). Where the
nozzle is unchoked (rung 97: low throttles in warm or dense air, or flown slowly) the chart draws those stretches thin
and dashed and the table counts them; the model solves them on rung 97's branch, where the low-pressure turbine expands
only as far as the nozzle can push the gas out.
Since rung 98 (plan § 30) the control's tables — the thrust the governor reads, the acceleration schedule, the speed
governor's fuel — are made once at the design flight by default and read here through two switchable corrections, for
the air's pressure and its temperature (or made at this flight, as before). Neither correction sees a change of
flight speed, so since rung 99 (plan § 31) the tables are made at several speeds — ten since rung 100 (plan § 32: Mach
0.05 and 0.15 added before 0.3–3.0, in the design flight's air) — and the two around the speed flown are blended: the
miss falls from several per cent to a few tenths, and the slow tables keep it under 1 % at a low throttle flown slowly,
where the nozzle stops choking and the engine leaves the line a choked table describes. Or the thrust is recomputed
for the speed flown (since rung 100 the jet's push is worked out from the pressure ratio, exact choked or not, leaving
the table's guess of the air swallowed; read from the fan speed, the low-pressure turbine is re-solved against the
flight's air), or left uncorrected (rung 98). The table names the tables used.

**Readouts:** turbine temperature against the redline, both shaft speeds, burnt vs scheduled fuel, each
compressor's flow coefficient against its (moving) stall line and the floor, thrust (the bleed's dumped air
pays its ram drag), the lever's setting; a strip showing which control holds the fuel at each moment; tiles
and a table, with pin & compare. Each run on its own Worker, killed by a knob move.

**A run that stops early is a result**, by kind, re-run step for step through the model's public calls: the
floor could no longer be held; the mixture left the fuel solver's range, lean or rich; the aircraft's fixed
amount of air grew past half the HP compressor's as the engine slowed. Until 2026-10-10 a run
also stopped when the model's every-step check at the full scheduled fuel had no answer while a limiter held
the fuel below it; the view now switches on the model's `below_ceiling`, which decides the limiters from the
most fuel that solves (plan § 14), and those runs go on. Since 2026-10-14 that is the model's own default
(plan § 14.6).
With the temperature limiter's lag on, the march does not record its state, and the stop is said without a
cause.

## Slice 5 — the burner (shipped 2026-10-10)

Press **Burner**: the burner of the *Design* engine opened up — the NOx models of rungs 7–24 as knobs
(`sandbox_burner.rs`, plan § 13, what the build found § 13.9). The burner is always read off the design run
on the equilibrium gas (the NOx models need its chemistry), whatever gas the Design view shows. Nothing here
changes the engine's thrust or fuel: NO is a trace.

**Knobs:** the front zone's richness (from the burner's own up to 2, the soot limit) and residence time; fast
oxygen atoms (rungs 19–21) and prompt NO (rung 19, its size imposed); how the dilution air mixes in —
instantly (rungs 8/9), over a set time (10), or through dilution jets (11: jet strength, duct height,
crossflow speed, entrainment, schedule shape) with none or ONE of eight mixing models (12, 13, 15, 16, 18,
22, 23, 24), each with its own few knobs. Guessed constants are marked "read the trend, not the size".

**Readouts:** NO made (thermal, prompt, total) per kg of fuel and as a flow; the front zone's flame
temperature, air share and how near its NO came to equilibrium; on a finite dilution the hottest point on the
way and the quench time; with jets the mixing numbers against the model's best; rung 7's "if perfectly mixed"
number beside them; charts of NO against richness and (with jets) against jet strength — the jet sweep always
includes the model's best jet, where some models drop to a sharp notch — and the temperature along the
dilution; the nozzle readout (rung 14: does the exhaust NO survive the nozzle). Pin & compare as everywhere.

**Speed:** the instant and set-time routes follow a slider; the curve models (13, 15, 18, 22) run when a slider
is let go and their sweeps stream; the three per-pocket models (16, 23, 24) take seconds a point — up to about
20 s on some designs — and their sweeps wait for a button. Any knob move stops a run in progress.

**A burner that does not run** says why: a front zone leaner than the burner is refused before the model runs;
the model's own failures (NO no longer a trace, a flame outside the model's range, a mixing spread too wide, …)
each have plain words, found by a crash map and driven by a test.

## Cool the turbine — rung 93 (shipped 2026-10-16)

Press **Cooling** (cool the turbine): the *Controls* engine's turbine given a metal limit — vanes and rotor blades, each cooled
by its own stream of HP-compressor air (rung 91's; its spin-up charged since rung 112, below) — sized by Gauntner's 1980 NASA correlation
(`sandbox_cooling.rs`, plan § 22).

**Knobs:** *this engine, run hotter* (the hardware fixed) or *redesigned at each temperature* (a fresh cooled
design); the cooling technology (convection, coated, film, transpiration); the material year and the part life,
which set both limits by Gauntner's relation; the map shape (this engine only); and *your cooling*, the vane and
blade shares on this engine.

**Readouts:** a sweep of the burner temperature, 1300 → 2200 K, streamed one point at a time: the cooling air that
holds both metals exactly at their limits, the thrust and fuel per unit thrust there against the same engine
uncooled, the cooling air's own temperature, and (this engine) the shaft speeds; tiles for the knob form — the
hottest burner temperature your cooling allows, which row sets it, and the same with no cooling. Pin & compare.

**A request that does not run** says why: a year outside Gauntner's trend, a share past a quarter, a metal limit
below the cooling air's own temperature, a burner temperature that needs more than a quarter of the air in one
stream.

## Try this — the experiments in the page (roadmap A1, shipped 2026-11-12)

Under the view buttons, a **Try this** menu lists that view's experiments from `EXPERIMENTS.md` (Size the blades
has none: the guide measured none there). Choosing one returns the view to the page's opening settings (Fly it and
the burner on the opening design too), runs it, **pins** that run, then sets the experiment's knobs, so every tile
and table shows the change against the opening. Two or three sentences under the menu say what was set, what to
look at and why. **Back to the opening settings** returns the view and clears the pin. The texts name directions
only ("thrust falls"); the page shows the numbers, so the texts cannot go stale when the model moves them.

The experiments are one strict-JSON table in the script (`EXPERIMENTS`): view, title, the knobs to set (the keys
of that view's settings; Fly it's `slam` holds the slam's knobs), text. A multi-step experiment in the guide is
several entries, each one change from the pinned opening; a sweep in the guide is one representative point, its
text saying which slider to move next.

## The Engine view (roadmap A9, 2026-11-25)

**Engine** draws the animated cutaway of the engine the Design knobs describe (the same knobs, shown beside it): air
parcels coloured by temperature through the inlet, the compressor, the burner and its flame, the turbine and the
nozzle. Change a knob and the drawing is the new design's. Each number it draws is either read from the model or
listed on the view under **Drawn, not computed**:

- *Computed* (the `cutaway` / `cutaway_flame` requests, `rust/src/sandbox_cutaway.rs`): the six station readouts and
  the speeds at the flight and the jet (the Design run); the front-zone flame (the Burner view's zoned burner at its
  opening richness, rungs 8–9); the compressor's stage count, blade tip speed and the speed of the air entering it
  (rung 85's blade sizing at its default blade choices); the shaft speed (the airflow must pass the compressor face,
  which sets its radius; tip speed over radius — new arithmetic, checked against NASA's Rotor 37); the nozzle throat's
  temperature (the model's sonic throat, on the run's own station 9 and gas).
- *Drawn:* the geometry, the turbine's two stages, the blades per row, the parcel speeds between the three computed
  ones, the colours between stations, the pace (the shaft turns 600 times slower than computed), the colour ramp.

**A fan and a lit afterburner** (roadmap A11, 2026-12-03, `docs/plans/a11-cutaway-fan-afterburner-plan.md`) are drawn
too. The fan is sized as the compressor is, on its own work (rung 85, the compressor's default blade settings): its
stage count, its size (its face passes all the air; the engine is drawn at that proportion, shrinking to fit) and its
speed, on a second shaft (usually slower than the compressor's; faster on some low-pressure-ratio cores at a small
bypass ratio, and the table says which); the share of parcels around the core is the bypass share, and stations 13 and 19 add
their tiles. Lit, the afterburner's exit temperature colours its burning zone and the nozzle throat opens by the
model's area ratio (the dry throat dashed). The flame holders, the duct and which turbine stage turns the fan are drawn.

**Every loss at ideal** sets every efficiency and pressure-recovery knob to 1 on the same gas (the fan's and the
afterburner's too). A fan with the afterburner is the Design run's own refusal. Like Design, it draws a design point,
not a throttled engine. It replaced the stand-alone cutaway page (`docs/visuals/turbojet-cutaway.html`, one
baked design with a drawn 2150 K flame and drawn stage count), deleted 2026-11-25. Plan:
`docs/plans/a9-cutaway-view-plan.md`.

## Save and share a setup (roadmap A7, 2026-11-19)

The address keeps the open view and every knob that differs from that view's opening settings, after `#`, as JSON:
`{"view":"fly","design":{"pi_c":12},"fly":{"Tt4":1300},"slam":{"ramp":0.2}}` (percent-encoded). `design` is the
Design engine (also the engine Fly it froze and the burner's); `fly` and `slam` are measured from the opening of THAT
frozen engine; `blades`, `controls`, `cooling`, `burner` are their views' own. **Copy link** copies it; where the
browser refuses the clipboard (headless Chrome did), the link is shown selected, to copy by hand. Opening the page at
such an address sets the engine up as a person would — the Design engine, then the view, then its knobs — and runs it
once. Pins are not saved. Keys the opening settings do not have are dropped, and an unreadable address opens the
page as usual. The address is rewritten with `history.replaceState` (works from a double-clicked file; no history
entry), a moment after the knobs stop.

## How it is built

| Piece | What it is |
|---|---|
| `rust/src/sandbox.rs` | The whole bridge, ordinary Rust: settings JSON in → `build_turbojet(…).run(…)` → full-precision JSON out. Tested natively (`tests/sandbox.rs`). |
| `rust/src/sandbox_blades.rs` | Slice 2's ops (`blade_*`), reached through `sandbox::call` (`tests/sandbox_blades.rs`). |
| `rust/src/sandbox_transient.rs` | Slice 4's ops (`slam_defaults`, `slam`), reached through `sandbox::call` (`tests/sandbox_transient.rs`). |
| `rust/src/sandbox_controls.rs` | Slice 4 (B)'s ops (`controls_defaults`, `controls`), reached through `sandbox::call` (`tests/sandbox_controls.rs`). |
| `rust/src/sandbox_burner.rs` | Slice 5's ops (`burner_*`), reached through `sandbox::call` (`tests/sandbox_burner.rs`). |
| `rust/src/sandbox_cooling.rs` | Rung 93's view (`cooling_defaults`, `cooling_point`, `cooling_knob`), reached through `sandbox::call` (`tests/sandbox_cooling.rs`). |
| `rust/src/sandbox_cutaway.rs` | The Engine view's ops (`cutaway`, `cutaway_flame`), reached through `sandbox::call` (`tests/sandbox_cutaway.rs`). |
| `rust/src/atmosphere.rs` | The 1976 standard atmosphere (`tests/atmosphere.rs`, held to the published table). |
| `rust/sandbox-wasm/` | A tiny separate crate: only the browser exports around `sandbox::call`, and the panic hook that keeps a crash's message readable. Not built by `cargo test`. |
| `template.html` | The page; `/*__SANDBOX_WASM_B64__*/` receives the build as base64. |
| `turbojet-sandbox.html` | The built page — committed, like the charts page. |

**Rebuild after any change that can reach the cycle (`rust/src/`) or the template:**

```
powershell -File rust\sandbox-wasm\build.ps1
```

then commit the page. The gate fails while it is stale. Then **republish it**: since 2026-11-25 the page is also
published at https://claude.ai/artifact/Qa5z3vGwo3E8GxuMThDrWD (the user's choice, so that the old cutaway link and
the charts page can point readers without the repository at the Engine view). Rebuilding the file does not update
the published page.

**Expected red, not a broken model:** the "page is current" check compares the browser build's
BYTES, and those carry the compiler version and the source files' absolute paths (in the model's
crash messages). After a `rustup update`, or with the repo checked out somewhere else, the gate goes
red until the page is rebuilt and committed — the numbers have not changed.

## What binds the page to the model

- `tests/sandbox.rs` — the sandbox reproduces the CLI's design runs **bit for bit**; its T–s points
  reduce to `visuals::cycle_points` where that function is right; ideal components make no entropy
  on every gas (on the perfect gas, exactly the leftover its rounded rung-1 constants predict).
- `tests/sandbox_fly.rs` — slice 3: flown at its own design point the engine lands on its design
  (every gas); at the design pressure the fly point IS rung 34's equilibrium, bit for bit; the
  back-pressure follows the flight (a pressure-homogeneity check, and the model's own solver flies
  12.5 kPa); the stall reading IS rung 36's margin; each fly pre-check and plain-words branch is
  driven by its case.
- `tests/sandbox_blades.rs` — slice 2: at its defaults the view IS rung 85's default cell, and each
  lever request IS `Machine::schedule`, bit for bit, against a rig built in the test (never the
  module's own copy) and against rung 85's published rows; each refusal driven by its case.
- `tests/sandbox_transient.rs` — slice 4: the slam IS rung 34's `integrate` and rung 35's
  `integrate_fuel`, bit for bit; both steady ends are slice 3's fly points; a held throttle holds and
  a settling run approaches its end (measured bars); the stop replay reproduces the march step for step;
  every kind of early stop the crash map found is driven by a request that raises it.
- `tests/sandbox_controls.rs` — slice 4 (B): every run IS rung 43's `integrate_fuel` on rung 62's machine,
  built in the test from literal numbers; every switch is checked where it binds and the holder names it; a
  dormant redline is the bare run; the acceleration table is `accel_schedule`'s, bit for bit; the re-read and
  the stop re-run reproduce the march point for point; each stop kind, refusal and precheck driven by its case.
- `tests/sandbox_burner.rs` — slice 5: every dilution route and every mixing model IS `zoned_nox`, bit for
  bit, on a burner built in the test from literal numbers; the inlet is slice 1's equilibrium design run; the
  page's fixed grids stay within 1 % of the model's own and keep its best jet; the sweeps hold the notch; the
  nozzle readout and dilution path are rungs 14's and 10's calls; each refusal and plain-words entry driven by
  its case.
- `tests/sandbox_cooling.rs` — rung 93: every sweep point and the knob form IS `FixedEngine` / `try_limited_design` /
  `try_max_tt4`, bit for bit, on a rig built in the test; the slam's metal readout reads rung 93's correlation at the
  march's own instants and moves nothing else in the run; each refusal in words.
- `tests/sandbox_altitude.rs` — the Controls view's altitude knob (plan § 27): missing knobs are the earlier page; the
  ends scale with the air pressure (same corrected point, airflow and thrust ∝ p0); the hardware stays captured at the
  design flight (the 1500 K point leaves design speed at sea level and 11 km); the march runs in the new air on the
  design clock (accelerations ∝ p0; a march with time ÷ k retraces the design run); the governor's limits scale with
  the density; each new refusal in words.
- `tests/sandbox_cutaway.rs` — the Engine view: on a grid of designs every number the reply carries IS the model's
  own call (`zoned_nox`, rung 85's `size`, the sonic throat, the face radius by its written-out formula); the three
  browser-check designs move every computed number; ideal is every loss knob at 1; each refusal in words.
  `tests/sandbox_page.rs` holds the view's script free of the old page's drawn constants and its "Drawn, not
  computed" list complete.
- `tests/sandbox_page.rs` — the joints (that the committed page is its template + its build is `tests/sandbox_committed_page.rs`); every element the
  script looks up exists; every knob (design and fly) is a setting and back; the dropdowns offer the
  model's choices; every export and op the page uses exists.
- `tests/sandbox_experiments.rs` — `EXPERIMENTS.md` held to the model (roadmap A2): its tables are read from the
  guide (headers and row labels choose the runs) and its quoted sentences are templates whose numbers come from
  the guide; each is asked through `sandbox::call` with the page's own readings and must agree within one unit of
  the last digit the guide shows (half a unit, the rounding itself, was brittle: one number sat on its edge). A census fails on any number in the guide that is neither checked nor exempt with a reason.
- `rust/sandbox-wasm/check.ps1`, **in the gate** (`rust/test-all.ps1`) — rebuilds the page and
  compares it with the committed one (`sandbox-page-current`, GitHub's job `committed-page`: red alone, the page is only
  stale — commit the `fresh.html` in its logs); and, as `sandbox-browser`, on the page just BUILT, runs its build against the native model over a grid
  (`check.mjs`, design and fly requests); and drives the real page in a headless Chrome
  (`browser.mjs`: Worker, panels, linked knobs, pin & compare, and fly it — the design point, the
  running line, below idle, the flight knobs moving the flight, the slow gas running on release; and size
  the blades — the default cell, the streamed lever, unreached and unmodelled throttles, blades that cannot
  be built, a slow sweep stopped by a knob move; and the slam — the opening run against native, the
  fuel overshoot, an early stop in words, a below-idle start naming its throttle, a run stopped by a knob
  move, the refusal on the equilibrium gas; and Controls — the opening run against native, the temperature
  limiter switched on, pin & compare, a refused combination, an early stop in words, the incidence floor, a run
  stopped by a knob move; and the burner — the opening burner against native, the richness sweep, the jet
  sweep's notch, the lean refusal, a model failure in words, a per-pocket point and its sweep stopped by a
  knob move, pin & compare; and Cool the turbine — the opening knob form and sweep against native, pin & compare, the
  redesigned framing, a refused year, a sweep stopped by a knob move, and the slam's metal readout; and the Engine view — on three designs what the drawing USED (rows, turn rate, flame, throat, the three speeds) is the reply's, and every one moves between them; every loss at ideal; a flame the model cannot make; two turbofans and two lit afterburners drawn as the model computes them (the fan's rows, shaft speed, size, share of air, bypass temperatures and speeds; the afterburner's exit temperature and nozzle size), each moving between its pair; a fan with the afterburner, the model's own refusal; and a failure whose message is not ASCII getting its words;
  and Try this — on each view one experiment chosen through the menu moves the way its words say against the
  pinned opening, and Back to the opening settings brings the opening run back exactly; and a shared setup — three
  knobs on three levels, Copy link, the page reopened at that address shows the same results bit for bit; and an
  emptied number box shows the value in use again when the cursor leaves it, with no run).
  `tests/sandbox_page.rs` holds the Try this table itself: every key of every experiment is a setting of its view,
  every experiment runs on the native model, and a sea-level entry sets the atmosphere's own sea level.
  Needs Node ≥ 22 and Chrome. Each page call has a 300 s ceiling, so a page that never answers fails
  the check (and its Chrome is closed) instead of hanging. `SANDBOX_SHOTS=<folder>` also saves light, dark
  and phone screenshots of each view — look at them: a layout bug passes every behaviour check.

**The model reads ASCII JSON only.** The page's worker escapes every request (`\uXXXX`); the model's failure
messages carry β, Σ, — and, unescaped, the request for their plain words failed inside the failure handler
and the page waited forever (latent from slice 1, found in slice 5).

**Browser vs native numbers.** Not bit-identical, by measurement: the browser uses Rust's bundled
maths library, Windows its own. On the perfect gas they agree to ~1e-14; on every table gas the
temperature solver (`gas::SOLVE_TOL` = 1e-11) stops at a different iterate inside its tolerance, so
they agree to ~1e-10 (worst at the constant-flow stall margin, a ratio minus 1). `check.mjs` holds them to 1e-13 / 1e-9 (entropy absolutely: 1e-10 / 1e-6 J/(kg·K)).
The user accepted this difference (plan § 9.4); bit-exactness stays the CLI's job. The Controls runs, though on
the perfect gas, come out of iterated solves (stopping at 1e-12), so they get their own bar: 1e-11 (worst 2.1e-13).

## Next slices

Slices 1–5 cover plan § 5's list. What comes next — ready-to-build tasks, and the larger directions awaiting the
user's choice — is `docs/plans/roadmap.md`. Experiments to try on the page, with the numbers it shows:
`EXPERIMENTS.md` (beside this file).

## Rung 102 — the afterburner (Parts A, B and C shipped 2026-10-19)

On the **Design** view, under *Nozzle and gas*: **Light an afterburner behind the turbine**, then its knobs — the
afterburner exit temperature, its combustion efficiency, the flame holders' pressure ratio, and the burning zone's entry
Mach (the faster the gas enters, the more pressure heating it costs; too fast and the heated gas chokes the duct). The
results gain a row: the same engine's thrust and fuel per thrust with the afterburner fitted but unlit, how much the
nozzle throat must open, and the duct's pressure ratio; station 7 joins the table and the T–s chart gets a third curve.
Asking for more heat than the oxygen left can give is refused, naming the hottest reachable temperature (about 2 250 K
on the equilibrium gas, where the hot gas splits apart).

On **Fly it**, the *Afterburner* panel fits one to the engine you fly: not fitted, fitted but not lit, or lit to a
temperature you choose, with the nozzle throat on a slider (its dry size up to twice it) or opened **by the rule** (the
size that keeps the engine core running exactly as it does unlit). Lit behind a throat held at its dry size, the engine
makes LESS thrust than unlit and its stall margin collapses; open the throat and both come back. The four tiles compare
with the same engine unlit at the same throttle and flight; the stall tile shows the unlit margin beneath. The throttle
slam flies the engine without an afterburner (the Controls view lights one during a slam).

On **Controls**, the *Afterburner* box at the foot of the panel fits one to the two-shaft engine: not fitted, fitted but
not lit, or lit at a moment of the run you choose (it takes 0.1 τ to light), with its temperature and the same nozzle
slider and rule. Here the throttle meters fuel, so a light-off behind a held nozzle gives MORE thrust than unlit — but
both shafts slow (the LP by about a tenth, the HP by about 5 %), the burner runs some 170–200 K hotter and both
compressors end nearer stall; with the LP turbine's inlet vanes on "Choked" (the old assumption) the LP slows by about a third
and the HP spins past its design speed instead (`docs/rung102-spec.md` § Part C, re-scored 2026-10-21); opened by the
rule, no shaft notices. The *Afterburner* chart shows its exit temperature, a row sums it up, and a stop the
afterburner causes says so. "Holds thrust" is refused while it is lit: lit, more main fuel lowers thrust at that moment
(`docs/rung102-spec.md`, plan § 34).

## Rung 117 — the mixed exhaust slammed (2026-12-30)

*Fly it*'s throttle slam and its rotor weights run for a mixed design, cooled or not. No new knobs. The `slam` reply gains `mixer` (`pressure_ratio`, `M6`, `M16`: a column each, and in `start` and `end`) and a stop kind,
`mixer`. The chart gains *Fan air against core gas*, the table two rows. Still refused in words, as with two nozzles: a slam with an afterburner fitted, and on the equilibrium gas.
**Code:** `src/mixed_slam.rs`, met in `src/sandbox_two_slam.rs` and `src/sandbox_cooled_slam.rs`. **Cost (native):** about 3.5 s temperature commanded and 4.3 s fuel metered for 300 steps uncooled; cooled 5 to 6 s for 150 steps (35 ms a step).
The browser is slower than either.

## Rung 116 — the mixed exhaust flown (2026-12-30)

*Fly it* takes a mixed design, cooled or not, dry or lit, on every gas. No new knobs. The `fly` reply gains `mixer`: the flown pipe (`alpha`, `pressure_ratio`, `M6`, `M16`, `p_meet`, …), its `design`, and
`two_nozzles`, the same engine and fan with two nozzles at the same throttle, unlit (`null` where that one does not run). Tiles and rows compare them. The slam runs since rung 117, below.
**Code:** `src/sandbox_mixed_fly.rs`. **Cost (native):** uncooled 0.2–0.3 s a point, cooled 0.05 s; on the equilibrium gas up to about 1 s, cooled and lit behind the dry throat.

## Rung 115 — the mixed exhaust (2026-12-29)

**Knobs**, on **Design** under *Fan (turbofan)*, once the bypass ratio is above 0: *Mix the bypass air into the core's jet* (`mixed`), the core's Mach number at the mixer (`mix_mach`),
the bypass duct's and the mixer friction's pressure ratios (`pi_bd`, `pi_mf`), and a button that sets the fan so the two streams match (op `mixer_fan`; it also answers for a fan that does
not run). The reply has a `mixer` object in place of `fan`; stations 16 and 6A. The first tile compares each exhaust at its own best fan. With the cooling air charged, the best fans and the
chart arrive after the run (`cooled_fan_point`, as for two nozzles). The afterburner runs behind the mixer. **Engine** draws the lip at the model's area ratio (`drawn().mix`).
Refused in words, with the fan ratios that do run: a fan too weak or too strong to meet the core's gas; (its flight: rung 116, its slam: rung 117).
**Code:** `src/sandbox_mixed.rs`. **Cost (native):** 18 ms a run, up to 190 ms on the equilibrium gas.

## Rung 109 — the turbofan (shipped 2026-11-19)

On the **Design** view, under *Fan (turbofan)*: the **bypass ratio** (0 to 15; 0 is the turbojet, number for number),
then the fan pressure ratio (1 to 4), the fan's efficiency (isentropic or polytropic, following the compressor's switch)
and the bypass duct and fan nozzle's pressure ratio. The air mass flow knob stays the core's (a line under it gives the whole engine's intake, core plus bypass). A row of tiles gives the
best fan pressure ratio for this bypass ratio (or says it lies above the knob's top, or against the turbine's limit), the
fan jet's speed over the core jet's, the fan's share of the thrust, and the thrust per kilogram of core air. A chart
plots fuel per thrust and thrust per kilogram of core air against bypass ratio 0–12 on the same core, at your fan
pressure ratio and at each one's best. Stations 13 (fan exit) and 19 (fan nozzle exit) join the table and the T–s chart,
and the performance table gains the fan's rows; the efficiency split counts both jets (`sandbox::equivalent_jets`).

**Cost, measured 2026-11-19 (native release, the opening design on the equilibrium gas):** a turbojet run 1.0 ms; a
turbofan run with its best-fan search and the whole chart 6.6 ms (10 ms with the convergent nozzle, whose cold sonic
throat is a bisection on the tables). The best-fan search alone is 0.4–0.8 ms, inside the anchor's bar of ten design
runs, so it runs on every change at its full resolution; the chart's twelve searches are most of the rest.

Refused in words: a turbine that cannot pay for the fan, a fan too weak to cover the inlet and duct losses standing
still, an afterburner beside a fan, and a knob out of range. (*Fly it* with a fan was refused here until rung 111.)

## Rung 111 — *Fly it* on two shafts (shipped 2026-12-07)

*Fly it* flies rung 110's two-shaft engine, now on charts (`docs/rung111-spec.md`), for every design whose fan pressure
ratio is above 1 — the opening design included (1.6, no bypass air). A fan pressure ratio of 1 with no bypass air still
flies the one-shaft engine of slices 3–4, and the browser check keeps it checked (`check_one_shaft_copies`).

**Readouts:** both shaft speeds, both stall margins (the low-pressure compressor's or fan's, and the HP compressor's; a
point past a stall line says so in words), the overall pressure ratio split in two, the core airflow (and the bypass air),
and a map for each compressor, chosen by a toggle. **Knobs added:** the fan's chart shape and stall line.

With no bypass air the **throttle slam** runs on two shafts (the Controls view's rung 40 and 43 marches on the engine you
fly, both shafts given the same response time; `src/sandbox_two_slam.rs`) and so does the **afterburner** (rung 102
Part C's plant held lit or fitted unlit). A turbofan slams too (rung 114, `src/fan_transient.rs`: a
bypass-ratio chart, the fan weighed for the seconds). Refused in words: the afterburner on a turbofan or
on the equilibrium gas, and fitted-unlit with the throat opened.

**Cost (native):** 20–170 ms a point with no bypass air, 0.1–0.7 s with a fan; a refusal at the very edge of running
~1.7 s (a real search for a root that is not there). A page-only solver switch (`fast_joint`) makes this possible; off,
every other caller stays bit for bit.

## Rung 112 — the turbine's cooling air charged on *Fly it* (2026-12-24)

**Knob:** *Turbine cooling air*, as the design has it (the page opens charged; the model's own default is off): off (the turbine is cooled for free), **re-set at every throttle**
(each row takes the air that holds its metal at its limit) or **fixed at the design's** (a hotter throttle then overheats the
metal). The engine flown is the cooled design, sized with its air. A table shows every turbine row's air, where in the
compressor it comes from, its metal and its limit (`sandbox_cooled_fly.rs`; anchor
`docs/plans/rung112-anchor-cooling-charged.md` §§ 10 and 13).

**Two shafts and the turbofan** fly with it too: the HP shaft has the first turbine stage, the LP shaft the others, and the taps
are on the HP compressor. Both charts and both stall margins are rung 111's.

**The running line on the equilibrium gas, one shaft.** A cooled point there takes about 4 s in the browser, so the page works out your
point only and says so. *Running line on this gas* draws the whole line instead (17 points, measured at 47 s), on its own
worker, so the throttle stays usable meanwhile. Every other gas always draws the line, and so do two shafts, where a
point took 0.5 s.

**The throttle slam** (part 6, 2026-12-26, `sandbox_cooled_slam.rs`, anchor § 15) runs on the cooled engine too, one shaft and two,
both ways of moving the throttle. The chart gains *Cooling air* and *Metal vs its limit*, the table three rows, and the
reply a `cooling` object (`air`, `over`, `switched` columns, and both steady ends).

**With an afterburner** (part 10, 2026-12-28, `cooled_afterburner.rs`, anchor § 19) it runs as well, unlit or lit, one shaft and two:
the duct and the dry throat are sized on the cooled engine, and the afterburner burns the oxygen its diluted gas has left. At a
throat the engine cannot run behind, the reply says which way the hot gas blocks it.

Refused in words so far: an afterburner with a fan, and the slam on the equilibrium gas, as without the cooling air. So is a slam
with an afterburner fitted.

### …and on *Controls* (part 7, 2026-12-27)

**Knobs:** *Charge the engine for its turbine's cooling air* (the page opens on *re-set at every moment*; or fixed at the design's, or off, the model's own default), the HP turbine's stage loading
and the pre-swirl of the blades' air. The material and cooling technology are the turbine metal's knobs, which are then always shown. The
engine is sized with its air. Your own vane and blade shares are greyed while it is charged. With re-set air the metal cap on the burner is
switched off: the metal never passes its limit. The chart gains *Cooling air*, the table a row. Works beside every limiter, lever, load and governor;
a slam whose metal needs more than 25 % of the air for one row stops and says so. Settings `cooling`, `cool_loading`, `cool_pre_swirl`,
written only off their defaults; `rust/src/charged_rig.rs`, `rust/tests/sandbox_controls_charged.rs`, anchor § 16.

### …and on *Size the blades* (part 8, 2026-12-27)

**Knobs:** the same switch (the page opens on *re-set at every throttle*; off is the model's own default; or fixed at the design's), loading and pre-swirl, and the turbine metal's
technology, year and life. The sized blades do not move: a compressor's blades follow from its own pressure ratio and air. The lever
chart does: re-set, the LP lever's overspeed at 900 K falls from 133.2 to 122.7 %; fixed, it stays at 134.0 %. The lever table gains *Cooling air*
and *Turbine metal vs limit*. Settings `cooling`, `cool_loading`, `cool_pre_swirl`, `metal_tech`, `metal_year`, `metal_life`, written only off
their defaults; `rust/src/charged_steady.rs`, `rust/tests/sandbox_blades_charged.rs`, anchor § 17.

### …and on *Cool the turbine* (part 9, 2026-12-27)

No switch: this view always took its cooling air from the compressor. New: the rotor also spends power spinning the blades' air up to its own speed.
**Knobs:** *This engine's throats are cut for* its 1500 K design with its cooling air (default: the engine *Controls* flies when charged) or with none
(rung 93's), on *this engine, run hotter* only; the HP turbine's stage loading and the pre-swirl, on both framings. A line names the design's air and
blade speed; cut cooled, the technology, the year and the life re-cut the engine too. Uncooled throats with full pre-swirl give rung 93's
replies byte for byte (but a hottest burner that search could not find may now be found). Settings `sizing`, `loading`, `pre_swirl`, written only off their defaults; `rust/src/charged_fixed.rs`,
`rust/tests/rung112_fixed_rig.rs`, `rust/tests/sandbox_cooling.rs`, anchor § 18.

### …and on *Design* and *Engine* (part 5, 2026-12-24)

**Knobs:** a *Turbine cooling air* switch (on as the page opens: the page constant `COOLING_OPENS`, one number for every view; the model's own default is off), the turbine's stages, their loading, and the
pre-swirl of the blades' air. *Fly it* takes all four along. The card compares the design with the same one cooled for free and
lists every row. *Engine* draws the design's own stages, both compressors on two shafts, and a stream per cooled row.
Ops: `run` and `cutaway` with `cooling: 1`, and `cooled_fan_point` (one bypass ratio of the turbofan chart, asked for after
the run). Anchor § 14.

### The page opens with it charged (2026-12-28)

Every view that can charge the cooling air opens doing so. Only the page changed: a request with no `cooling` key still means off, so native
replies and saved runs keep their meaning. A shared link always names its switch; one without it was made when the page opened with the switch
off, and opens so. *Try this* and Reset all return to the charged opening; `EXPERIMENTS.md` quotes its numbers. Anchor § 21.

### …and in the *Burner* view (part 11, 2026-12-28)

The cooling air skips the burner, so its grams of NO per kilogram of fuel, its quench path and its sweeps do not move. Less air reaches it, so its
fuel and NOx flows fall by the turbine's share (op `burner_air`), and *Through the nozzle* reads the cooled engine's jet, before any
afterburner. If the cooled design does not run, the burner's own numbers stand and those two say why. With bypass air the reading is now of the
turbofan's own core nozzle, cooled or not (it was the plain turbojet's). Anchor § 20.

## Rung 113 — real seconds: the rotors get a weight (2026-12-28)

**On *Engine*:** a table *The rotors, weighed*, one column per shaft: blades and discs in kg, inertia, response time τ in seconds, and each
turbine stage's blade stress and life. It needs the cooling air charged, because only then has the turbine stages. **On *Fly it*'s slam:** the
time axis reads in τ and in seconds, and so do the times to 90 % and a stop; the engine weighed is the one that marches. **Knobs:** the gas speed
leaving the turbine, its least hub-to-tip ratio, the discs' safety factor (*Design* and *Engine*), and on two shafts *Shaft weights*: equal (the
default, and every earlier result) or each its own. A pinned run keeps its own τ.

One request, `rotors`, with `"settings"` or `"fly"` (`rust/src/sandbox_seconds.rs`, `rust/tests/sandbox_seconds.rs`); no other reply
gained a key. Refused in words: a turbofan (until rung 114 weighed its fan), an uncooled design on *Engine*, and with each its own a ratio outside 0.2
to 5. 

**On *Controls*** (O28, 2026-12-29): a **Turbine stages** knob, 2 to 6, one on the high-pressure shaft and the rest on the low-pressure one, so its
rotors can be weighed (`"rotors"` with `"controls"`), for 20 kg/s of air at the design flight. Seconds stand beside τ on the chart, in the table and the
stop note. The count reaches a run only with **Shaft weights** set to each its own; the ratio knob is then off. It never moves the seconds, which are the
high-pressure shaft's.

**The seconds are the rotors' share
only:** engines measured in the 1950s answered 1.8 to 2.8 times slower than this model does with their own rotor weight.
