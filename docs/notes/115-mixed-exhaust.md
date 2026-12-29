# Rung 115 — The two jets are mixed into one

*Plain-language notes. The formal derivation, tests and every number's source are in `docs/rung115-spec.md`.
Numbers below are copied from it and belong to the cases it ran; the sandbox page shows its own.*

**In one sentence:** leading the fan's air back into the core's hot gas before one shared nozzle saves a few percent of the fuel in flight, and asks for a weaker fan.

**How it works.** A jet's speed goes as the square root of its temperature. Heating a lot of cool air a little therefore gains more push than cooling a little hot gas
loses. The two streams meet behind the turbine, where nothing can hold a pressure difference between them. From there, three rules give the mixed gas: the
mass, the push and the energy going in must all come out.

- **It saves about 4 % in cruise.** At two kilograms of bypass air per kilogram of core air, each exhaust with its own best fan: 4.3 %.
- **It wants a weaker fan.** Evening out a pressure difference where the streams meet costs pressure, and the cost grows quickly with the difference. So the best fan pressure ratio falls from 3.46 to 2.34.
- **Only some fans work at all.** Too weak a fan, and the core's gas would push the bypass air back up its duct. Too strong, and that air would arrive faster than sound. In the same
  engine the fan pressure ratio must lie between 2.20 and 3.07.
- **Standing still it can cost fuel.** At eight times as much bypass air as core air, the extra pressure loss usually outweighs the gain.
- **It opens the way to an afterburner.** The bypass air still has all its oxygen. Lighting a second burner behind the mixer multiplies the thrust by 2.45 at bypass ratio 2.

**What is left out.** The model mixes the two streams completely; real mixers get 60 to 85 % of that gain. A mixer also needs a longer, heavier casing, which is not
counted. And the engine cannot be flown yet away from its design point.

**On the page.** Give the design some bypass air on *Design*, then tick *Mix the bypass air into the core's jet*. The button below it finds the fan at which the two
streams match. *Engine* shows the two streams joining.
