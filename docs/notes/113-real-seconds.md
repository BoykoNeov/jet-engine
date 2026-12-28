# Rung 113 — The rotors get a weight

*Plain-language notes. The formal derivation, tests and every number's source are in `docs/rung113-spec.md`.
Numbers below are copied from it and belong to the cases it ran; the sandbox page shows its own.*

**In one sentence:** the model now works out how heavy an engine's spinning parts are, so its runs can be read in seconds, and it
says plainly that a right weight does not make its answer as slow as a real engine's.

**How it works.** A shaft speeds up when its turbine gives more power than its compressor takes. How fast depends on how hard the
rotor is to spin. Until now the model measured time in the rotor's own response time, called τ, and never said how long that is.
Now it builds the rotor: every row of blades, and under each row the disc that has to hold those blades when the shaft turns a
fifth too fast. Add them up and τ comes out in seconds.

- **On the page's opening engine one τ is 0.372 seconds.** The high-pressure rotor has 19.8 kilograms of blades and discs and turns
  20 760 times a minute.
- **Real engines are slower than this.** Three engines were measured in the early 1950s. Given their own rotor weights, this model
  would answer a small push on the fuel 1.8 to 2.8 times faster than they did. Its compressor asks for more extra power as it
  speeds up than theirs seem to have. What else held them back is not known here. So read the seconds as the rotor's share only.
- **The two shafts are not alike.** By weight the low-pressure shaft takes 1.75 times as long as the high-pressure one. Until now both were
  given the same time, and that is still the setting the page opens with.
- **A slow low-pressure shaft makes the other one faster.** That was a surprise. When fuel is added, the slow shaft brings less air, so the same
  fuel burns hotter. The hotter gas pushes the high-pressure turbine harder. The turbine peaks 15 K hotter for it.
- **Some blades would not last.** The opening engine's first turbine blade would break after about 4 hours in the 1960s alloy it is
  worked out for. The model shows that and does not forbid it.

**On the page.** *Engine* has a table, *The rotors, weighed*. *Fly it*'s throttle slam shows seconds under its time scale, and a
switch, *Shaft weights*, gives each shaft its own. *Controls* still counts in τ, because part of its turbine has no stage count
to weigh.
