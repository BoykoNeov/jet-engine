# Rung 114 — The turbofan's throttle is slammed

*Plain-language notes. The formal derivation, tests and every number's source are in `docs/rung114-spec.md`.
Numbers below are copied from it and belong to the cases it ran; the sandbox page shows its own.*

**In one sentence:** a fan engine can now have its throttle slammed, and its push arrives late, because most of it comes from a big fan on a slow shaft.

**How it works.** The fan sits on the low-pressure shaft. When the throttle opens, that shaft needs time to speed up, and the fan with it.
Meanwhile the air has to split between the core and the bypass. The model finds the split at every moment: the fan's nozzle is a fixed
hole, so only one split lets through exactly the bypass air the fan has just pushed.

- **The push comes late.** With each shaft at its own rotor's weight, an engine with six times as much bypass air as core air (fan
  pressure ratio 1.81, fuel metered) takes 1.49 seconds to gain 90 % of the extra thrust. The page's opening engine, which has no fan, takes 0.41.
- **The fan is safer than the compressor behind it.** At high bypass its flow swings less, compared with its steady line, than the high-pressure compressor's.
- **In cruise the danger turns round.** Opening the throttle moves the fan away from stall, and closing it moves it toward. Standing on
  the ground it is the usual way about.
- **It overshoots hotter, not cooler.** That was a surprise. The same change of temperature is a bigger move for a fan engine: its core air has to
  grow 1.56 times instead of 1.38. So more fuel meets air that has not arrived yet, and the turbine peaks at 1849 K instead of 1738.

**What is left out.** No air is stored in the bypass duct, the fan has no gearbox, and nothing limits the fuel. Real engines limit it.

**On the page.** Give the design some bypass air on *Design*, then open *Fly it*: the throttle slam runs, with a chart of the bypass ratio.
Set *Shaft weights* to each its own to see the fan lag. *Engine* lists what the fan's shaft weighs.
