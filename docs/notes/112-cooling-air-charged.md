# Rung 112 — The cooling air is paid for

*Plain-language notes. The formal derivation, tests and every number's source are in `docs/rung112-spec.md`.
Numbers below are copied from it and belong to the cases it ran; the sandbox page shows its own.*

**In one sentence:** every engine on the sandbox page now pays for the air that keeps its turbine from melting, and an
engine built around that air loses much less, in thrust and in distance from stall, than a finished engine that has the same air added.

**How it works.** The gas leaving the burner is hotter than the turbine's metal can stand, so some of the compressor's air skips
the burner and cools the turbine instead. Rung 91 gave the model that air, and rung 93 worked out how much the metal needs.
But only one view paid for it. Now every row of vanes and blades takes the air that keeps it at its limit, the air mixes back
into the gas behind the row, and thrust and fuel change. The shaft also pays to spin the blades' air up to the
wheel's speed. Some of the air is taken partway along the compressor, where it is colder and has cost less to squeeze.

- **Building for it matters more than the air itself.** Take the same air from the same engine twice. With the engine's
  passages cut for it, both compressors stay as far from stall as with no cooling, and thrust falls from 615.1 to 587.8 newtons
  per kilogram of air per second. Added to an engine cut without it, both compressors move toward stall and thrust falls to 546.3.
- **It costs thrust but saves fuel per thrust.** The page's opening design uses 6.72 % of its core air this way. It loses 4.90 % of
  its thrust and burns 1.91 % less fuel for each newton, because the air that skipped the burner took no fuel. Light the
  afterburner and the fuel saving turns into a cost: the afterburner has to heat the cooler gas back up.
- **Part throttle is better for it.** A cooler turbine needs less air. Give that air back to the burner and both shafts run
  faster, so throttled back to 1100 K the engine makes 8.3 % more thrust than the same engine cooled for free.
- **In a slam the air can follow the heat.** If the cooling air is re-set at every moment, the metal stays at its limit through the
  whole overshoot. If it is fixed at the design's amount, the metal runs about 175 K too hot at the peak. A real blade takes time to
  warm up, which the model leaves out, so a short overheating looks worse here than it is.
- **What the predictions got wrong.** The largest miss was one habit: taking a slope from engines on the drawing board and using it
  on an engine in flight. On the drawing board the pressure ratio is held. In flight, more cooling air slows the shaft and the
  pressure ratio falls.

**On the page.** The page opens with the cooling air charged, on every view that can charge it: look for *Turbine cooling air* on
*Design* and *Fly it*. *Try this → Cool the turbine for free* switches it off and shows the difference. (Later: the throttle
slam of a turbofan, missing here, came with rung 114.)
