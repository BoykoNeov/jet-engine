# Rung 111 — The turbofan on charts

*Plain-language notes. The formal derivation, tests and every number's source are in `docs/rung111-spec.md`.
Numbers below are copied from it and belong to the cases it ran; the sandbox page shows its own.*

**In one sentence:** once the fan and the core's compressor each follow a chart of how they behave away from their
design, a weaker fan reaches into the core and lowers the core compressor's pressure ratio, which a two-shaft turbojet
with no fan barely does.

**How it works.** Rung 110 flew the turbofan with every part held at its design efficiency. Here the fan and the
high-pressure compressor each get a chart (a "map"): for each shaft speed, how much pressure the compressor gives and how
efficient it is at each airflow, and where it stalls. The fan's chart is read for all the air through the fan, the core's
and the bypass air together. The charts are invented, representative shapes; there is no measured one yet (roadmap B4).
Each compressor also gets its own stall line, which you set.

- **The fan reaches into the core.** Make the fan 0.01 less efficient and, with the turbine temperature held, the core's
  compressor gives a lower pressure ratio at every fan point that runs (1 439 of 1 439). The low-pressure turbine's work
  is shared: a weaker fan blows less air around the core, so each kilogram of core air takes more of that work, and the
  core's compressor starts from hotter air. With no fan, the front compressor reaches the rear one only through the
  turbines' charts, far more weakly, and not at all when those charts are flat.
- **Two stall margins that cannot be compared.** In cruise the fan always has the smaller margin. But the same stall-line
  setting sits at a different distance on each compressor's chart, so comparing the two sizes compares the settings, not
  the compressors. And on these charts every margin falls as the throttle comes back, partly because of the chart's own
  shape: the pressure a speed line can still add shrinks with the speed squared, even where the fan's flow moves away
  from its stall line.
- **The low-throttle edge moves up.** A chart that loses efficiency away from its design stops 19 standing low-throttle
  points that the flat-chart engine still runs. Standing at high bypass, the fan reaches its stall line where the engine
  stops running.
- **The edge of running says why.** Where rung 110 could only say "did not settle", the model now steps the throttle down
  1 K at a time to the first refusal that names a physical reason, and gives that. All 169 such edges in rung 110's
  census now name one; most say the core's nozzle cannot pass the low-pressure turbine's flow.

**On the page.** *Fly it* flies this engine for every design. The opening design (fan pressure ratio 1.6, no bypass air)
flies on two shafts: two shaft-speed tiles, two stall-margin tiles, and a map for each compressor. Set the fan pressure
ratio to 1 on the Design view to fly the one-shaft engine. With no bypass air the throttle slam and the afterburner run on
two shafts too (both shafts get the same response time); a turbofan's slam came later, with rung 114. *Try this → Throttle back
to 900 K* (experiment 9 in `docs/sandbox/EXPERIMENTS.md`). Since rung 112 it flies charged for its turbine's cooling air.
