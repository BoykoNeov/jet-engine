# Rung 116 — The mixed engine is flown

*Plain-language notes. The formal derivation, tests and every number's source are in `docs/rung116-spec.md`.
Numbers below are copied from it and belong to the cases it ran; the sandbox page shows its own.*

**In one sentence:** pull the throttle back on an engine that mixes its two streams, and the cool bypass air takes over the room the hot core no longer needs.

**How it works.** The two streams meet in one pipe and leave through one nozzle. The pipe was built for full throttle. At part throttle the core sends less gas, so it needs less of
the pipe, and more bypass air flows in. An engine with two nozzles cannot do that: each stream has its own opening.

- **The bypass ratio climbs further.** From 2 at full throttle in cruise it rises by 0.98 at 70 % throttle. With two nozzles it rises by 0.41.
- **The stall danger moves.** Well throttled back in cruise, the fan stands further from stall than with two nozzles (9.8 % against 8.1 % in one case), and the core's own compressor nearer (17.9 % against 20.1 %). Standing still the fan gains nothing.
- **The fuel saving fades.** Mixing saves 2 to 10 % of the fuel at full throttle in cruise. At 70 % it lies between a 5 % cost and a 3.6 % saving: the core is cooler, so there is less heat to share.
- **Near idle there are two ways to run,** and coming down in throttle they meet. There the engine stops running.
- **An afterburner needs its nozzle opened.** Held at its full-throttle size, the hot gas backs up into the bypass duct and pushes the fan toward stall.

**What went wrong.** One forecast was checked against a real engine, NASA's test of a TF30. The model's bypass ratio was 0.087 too high at 76 % fan speed, just outside the limit set beforehand. The measured
curve lies between the mixed model and the two-nozzle one, so it cannot confirm the main finding.

**What is left out.** The two streams mix completely at every throttle. The throttle slam is not built for this engine.

**On the page.** Give the design some bypass air, tick *Mix the bypass air into the core's jet*, then open *Fly it* and pull the throttle back.
