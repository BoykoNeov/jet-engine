# Rung 117 — The mixed engine's throttle is slammed

*Plain-language notes. The formal derivation, tests and every number's source are in `docs/rung117-spec.md`.
Numbers below are copied from it and belong to the cases it ran; the sandbox page shows its own.*

**In one sentence:** slam the throttle open on an engine that mixes its two streams, and the bypass air rushes into the room the slow core has not filled, which spares the fan and strains the core's own compressor.

**How it works.** Both streams share one pipe and one nozzle. When the throttle opens, the shafts need time to speed up. Until they have, the core sends less gas than it soon will, and part of the pipe stands free. The bypass air takes it.
At every moment the model searches for the one pressure at which the two streams can meet and the nozzle passes them both.

- **The fan is spared, in cruise.** At bypass 2 its flow strays half as far toward stall as with two nozzles (0.028 against 0.057). At bypass 1 there is no difference worth the name, and standing still with a lot of bypass air it is worse off.
- **The core's compressor pays.** It strays 0.120 toward stall instead of 0.087. The crowded pipe holds the low-pressure turbine back, and that backs up into the core.
- **It overshoots hotter,** by 12 to 154 K. The same change of temperature is a bigger move for this engine: more of its core air still has to arrive.
- **The push comes about as fast** as with two nozzles.
- **Near idle there are two ways to run,** as rung 116 found. The slower one does not last: nudge the shafts and the engine leaves it.

**What went wrong.** The main forecast was the wrong way round. I expected the hot core gas to crowd the fan's air out of the shared nozzle. It does, but the free room in the pipe matters more. The forecast of an equal peak temperature missed as well.

**What is left out.** No air is stored in the bypass duct, the two streams mix completely at every moment, and nothing limits the fuel. No measured slam of such an engine was found to check against.

**On the page.** Give the design some bypass air, tick *Mix the bypass air into the core's jet*, open *Fly it* and run the throttle slam. *Fan air against core gas* shows how the two streams meet.
