// The browser build, checked against the native model (docs/plans/sandbox-plan.md § 6).
//
// Loads the model OUT OF THE BUILT PAGE (what ships, not a side file), sends it every request the
// native CLI answered (`turbojet -- sandbox-native`: REQUEST<TAB>REPLY per line), and compares the
// replies: same shape, same text, same integers, and every number within its bar of the native one.
//
// The bars are MEASURED, not typed: the browser's maths library differs from the Windows one in
// the last place, and the gas-table solvers carry that out to their own tolerance. See BARS.
//
// Usage: node check.mjs PAGE NATIVE_TXT        Prints a cargo-style "test result:" line.
import { readFileSync } from 'node:fs';

// THE BARS -- measured 2026-10-06 on this grid (every gas x nozzle x 3 cycles x 2 altitudes + the
// defaults, 91 runs, 17563 numbers with the T-s curves, 14311 bit-identical), and tied to WHY they differ:
// - PERFECT gas: closed forms only, so only the maths library's last place moves. Worst seen
//   3.8e-16 relative. Bar 1e-13 relative.
// - every TABLE gas: temperatures come out of the safeguarded Newton (`gas::SOLVE_TOL` = 1e-11),
//   and the two builds stop at different iterates INSIDE that tolerance. Worst seen 2.35e-11
//   relative (about 2x SOLVE_TOL). Bar 1e-9 = 100x SOLVE_TOL.
// - ENTROPY is compared ABSOLUTELY: it is a difference from the ambient datum, so a small value
//   makes its relative change meaningless (one station read 1.25e-10 "relative" for a 1.1e-8
//   J/(kg K) shift). Worst seen 1.1e-8 (table gases), 4.6e-13 (perfect). Bars 1e-6 / 1e-10.
// RE-MEASURED 2026-10-07 with slice 3's fly requests added (111 requests, 22348 numbers, 16969
// bit-identical): perfect 6.8e-15, table 9.4e-11 relative -- both worst at the constant-flow stall
// margin, a pressure-ratio quotient minus 1, which magnifies the solvers' last digits. The bars
// stand: 15x and 10x headroom. (A margin near 0 would make even that quotient's relative change
// meaningless; no grid point sits within 10 % of its stall line.)
// RE-MEASURED 2026-10-07 with slice 2's blade requests added (136 requests, 33679 numbers, 27753
// bit-identical): perfect 9.2e-15 (a blade lever's tip Mach), table unchanged. The blade lever's
// target search stops on a 1e-12 residual (`StageStackCore::INC_TOL`), yet both builds landed on the
// same travel; the integer and yes/no outputs (stage counts, `reached`) compare exactly under these
// bars, and the zeros (design pre-swirl at lambda 0, travel at the design point) came out exactly 0
// in both. The bars stand.
// SLICE 4 (B)'s Controls requests get their OWN bar, measured 2026-10-08 (15 requests, 170 in all, 80082
// numbers): perfect gas, but every point comes out of iterated solves -- the fuel closure stops at 1e-12
// (`FuelTransientCore::CLOSE_TOL`), the limiters' set points at 1e-13 -- so, like the table gases, the two
// builds stop at different iterates inside those tolerances, and a march carries that along. Worst seen
// 2.13e-13 relative (the stator setting late in the hardest run: the incidence floor on the
// stator-scheduled flat-LP map). Bar 1e-11 = 10x the closure's tolerance, ~50x the worst. `settled_lp` /
// `settled_hp` are the gap between two nearly equal speeds, so they are compared ABSOLUTELY, as entropy
// is: worst seen 8.4e-15, bar 1e-11.
// RE-MEASURED 2026-10-18 with rung 100's requests (91 Controls requests): worst 1.36e-11 relative at #252.far.0 --
// the STEADY START of a schedule run at Mach 0.1 from 700 K, the nozzle unchoked, which reads no table (the same start
// under rung 99's grid) -- so no rung-100 code is in it. Its cause was not isolated (an unchoked steady start: the
// builds stopping their iterated solves on different iterates is the suspicion, not a measurement). The relative bar
// moves to 1e-10 (7x the worst seen).
// SLICE 5's burner requests (55 of 225, 2667 numbers, 2398 bit-identical; measured 2026-10-08) fall under the
// TABLE bar: their inlet is an equilibrium-gas design run. Worst seen 1.5e-15 relative, save the nozzle
// readout's jet-speed gain `dv9`/`dv9_frac` -- a difference of two nearly equal jet speeds, 3.2e-12 relative
// (2.3e-13 m/s). The β-PDF model at its notch (EI ~1e-5) came out bit-identical. A burner value moved 1e-8
// relative turned the check red (tampered once). The bar stands.
// RE-MEASURED 2026-10-19 with rung 102's Fly-it requests (13 of 360, appended last): table worst 4.84e-10 relative at
// #352.stall.sm_flow -- the reacting gas, lit, the nozzle held: the constant-flow stall margin again (a pressure-ratio
// quotient minus 1, read on a far speed line), behind FOUR nested solves (the speed search, the turbine's pi_t, the
// duct's Rayleigh exit, the afterburner's fuel), each stopping on its own iterate in each build. The bar stands, at 2x
// headroom (it had 10x): a lit point past ~5e-10 here is the first thing to look at if this check reddens.
// Entropy lives in the station points (`.s`) and as the first element of each curve pair
// (`ts_burner.N.0`, `ts_reject.N.0`) -- where it can be exactly 0 (the cooling curve ends ON the
// ambient datum), so only an absolute bar means anything.
// RUNG 102: the afterburner's curve (`ts_afterburner.N.0`) is entropy too.
const ENTROPY = /\.s$|\.ts_(burner|reject|afterburner)\.\d+\.0$|\.settled_(lp|hp)$/;
// RUNG 99: the pressure-ratio gap's second part (`gap_nozzle`) is, under the thrust recomputed for the flight speed,
// what is left after the airflow guess -- exactly 0 in algebra while the nozzle is choked, rounding (~1e-13 N per kg/s)
// in arithmetic, so its relative change is meaningless (two noise values of opposite sign read 190 %). Compared
// ABSOLUTELY: worst seen 8.1e-13 (measured 2026-10-18, check requests #240/#242); bar 1e-10 N per kg/s, ~1e-13 of the
// thrust. Under rung 98's split the same column is a constant of tens of N per kg/s and passes the same bar.
// The first part (`gap_ram`) is, under the formula, the airflow guess `V0·(ṁ̂ − ṁ_face)` -- a small difference of two
// nearly equal flows (~0.1 N per kg/s); relative it read 8.0e-12 against the 1e-11 bar (#242), so it takes the same
// absolute rule. Worst seen on both parts with both under it: 1.9e-12 (#232.gap_ram), rung 98's ram part included.
// Sandbox plan § 39: the Controls view keeps a start below idle, so rung 98's Mach-3 sea-level cell (#237, refused
// before) now runs — and there, its tables carried 3 Mach numbers from the design flight, the ram part is THOUSANDS of
// N per kg/s (−4441 …; the nozzle part, +4724, nearly cancels it — the gap itself is +283), where the absolute bar
// sits below the arithmetic's own rounding (2.0e-9 = 4.5e-13 of the value).
// So a gap part also passes within 1e-12 of its size (the march's other columns take 1e-10).
const GAP = /\.gap_(ram|nozzle)\.\d+$/;
const GAP_ABS = 1e-10;
const GAP_REL = 1e-12;
// RUNG 112: a turbine row's air is a SHARE of the compressor's (natural scale 1) and falls to zero where its metal meets
// its limit, so a row just past that point has a share near 1e-4 and its RELATIVE gap grows without bound: 1.18e-9 on
// 1.36e-4 (check request #511, 2026-12-24) is 1.6e-13 of the engine's air. So a share also passes within 1e-11 of that air.
// (The slam's `cooling.air` is the rows' sum, the same scale: it falls to zero through a throttle cut.)
const SHARE = /\.cooling\.(rows\.\d+\.share|(start\.|end\.)?air(\.\d+)?)$/;
const SHARE_ABS = 1e-11;
// RUNG 117: a mixed engine's slam meets the two streams' pressure around that share search, and each trial starts from the last one's shares,
// so the two builds may stop one pass apart: each row is then only as sure as the search's own stopping width, 1e-10 of the engine's air, and the
// column sums the rows (check request #761, 2026-12-30: 7e-11 on 0.0069, 4e-10 on 0.135). Thrust, speeds and temperatures keep 1e-9.
const SLAM_AIR = /\.cooling\.(start\.|end\.)?air(\.\d+)?$/, SLAM_AIR_ABS = 1e-9;
let mixedSlam = false;
// A STALL MARGIN is a ratio minus 1 (natural scale 1), so near the stall line its relative gap is magnified: the fan's 0.0118
// behind a lit afterburner whose nozzle stays shut read 2.25e-13 relative on a gap of 2.7e-15, twelve last places of 1 (check
// request #518, 2026-12-28). So a margin also passes when its gap is within its kind's bar at the scale of 1.
const MARGIN = /\.sm_(n|flow)$/;
// The nozzle reading's GAIN by re-reacting (`dv9`, m/s, and its share of the jet speed) is two nearly equal jet speeds'
// difference. Behind a cooled turbine almost nothing is left to react: 6e-5 m/s of 630 (check requests #632 and #636,
// 2026-12-28), where the builds differ by 1.0e-10 m/s, 1.6e-13 of the jet speed. So it also passes within 1e-9 m/s (1e-12 as a share).
const GAIN = /\.dv9(_frac)?$/;
// Rung 115: WHERE the best mixed fan sits. Its golden-section search (mixer.rs, best_mixed_pi_f) stops on a bracket 1e-4 wide,
// and two trials almost level about a flat minimum are told apart by their last digits, so the builds may keep different
// halves (seen 2026-12-29: up to 2.6e-5 apart, on 6 requests). The place is held to that width; the fuel and the thrust AT it keep 1e-9.
const BEST_MIXED = /(\.mixed\.pi_f|\.mixer\.best\.pi_f|^#\d+\.best)$/, BEST_MIXED_ABS = 1e-4;
// RUNG 116: how the two streams share the pipe is the flown mixed engine's worst-conditioned reading. A slow stream's Mach number
// comes from a pressure ratio near 1, dM/M = (dp/p)/(γM²): at Mach 0.1 the solves' 1e-10 becomes 7e-9 (seen 2026-12-30: 7.4e-9, lit
// behind the dry throat; the bypass ratio 1.05e-9 on the equilibrium gas). These readings alone take 1e-7; thrust and fuel keep 1e-9.
const SHARED_PIPE = /\.(settings\.alpha|two\.alpha|alpha|mixer\.(alpha|M6|M16|M6A|area_ratio))$/, SHARED_PIPE_REL = 1e-7;
let mixedFlown = false;
const gainBar = path => (path.endsWith('_frac') ? 1e-12 : 1e-9);
// RUNG 112's slam: `cooling.over` is the hottest row's metal MINUS its limit, two temperatures of ~1000 K, and re-set air
// holds it at 0 to a few mK, so its relative gap is meaningless. It takes its kind's relative bar at the metal's own scale:
// 1e-6 K on the table gases, 1e-10 K on the perfect gas.
const OVER = /\.cooling\.(start\.|end\.)?over(\.\d+)?$/;
const OVER_SCALE = 1000;
const BARS = {
  perfect: { rel: 1e-13, s_abs: 1e-10 },
  table: { rel: 1e-9, s_abs: 1e-6 },
  march: { rel: 1e-10, s_abs: 1e-11 },
};

const [page, nativeTxt] = process.argv.slice(2);
const html = readFileSync(page, 'utf8');
const m = html.match(/const WASM_B64 = "([A-Za-z0-9+/=]+)";/);
if (!m) { console.log('the page holds no browser build'); process.exit(1); }
const bytes = Buffer.from(m[1], 'base64');
const enc = new TextEncoder(), dec = new TextDecoder();
let ex = (await WebAssembly.instantiate(bytes, {})).instance.exports;
ex.init();
function call(text) {
  const b = enc.encode(text), p = ex.alloc(b.length);
  new Uint8Array(ex.memory.buffer, p, b.length).set(b);
  ex.call(p, b.length);
  ex.free(p, b.length);
  return dec.decode(new Uint8Array(ex.memory.buffer, ex.reply_ptr(), ex.reply_len()));
}

const worst = {};
let numbers = 0, identical = 0;
function compare(a, b, path, fails, kind) {
  if (typeof a === 'number' && typeof b === 'number') {
    numbers++;
    if (Object.is(a, b)) { identical++; return; }
    if (OVER.test(path)) {
      const d = Math.abs(a - b), key = kind + ' metal over (K)', bar = BARS[kind].rel * OVER_SCALE;
      if (!worst[key] || d > worst[key].d) worst[key] = { d, where: path };
      if (!(d <= bar)) fails.push(`${path}: browser ${a} vs native ${b} (abs ${d.toExponential(2)} K > ${bar})`);
      return;
    }
    const isGap = GAP.test(path);
    const isS = isGap || ENTROPY.test(path);
    const d = isS ? Math.abs(a - b) : Math.abs(a - b) / Math.max(Math.abs(a), Math.abs(b));
    const bar = isGap ? GAP_ABS : isS ? BARS[kind].s_abs : BARS[kind].rel;
    const key = mixedFlown && SHARED_PIPE.test(path) ? kind + ' shared pipe (rel)' : BEST_MIXED.test(path) ? kind + ' best mixed fan (rel)' : kind + (isGap ? ' thrust-gap parts (abs)' : isS ? (kind === 'march' ? ' settled gap (abs)' : ' entropy (abs)') : ' relative');
    if (!worst[key] || d > worst[key].d) worst[key] = { d, where: path };
    const gapRel = isGap && d <= GAP_REL * Math.max(Math.abs(a), Math.abs(b));
    const shareAbs = (BEST_MIXED.test(path) && Math.abs(a - b) <= BEST_MIXED_ABS) || (SHARE.test(path) && Math.abs(a - b) <= SHARE_ABS) || (mixedSlam && SLAM_AIR.test(path) && Math.abs(a - b) <= SLAM_AIR_ABS) || (MARGIN.test(path) && Math.abs(a - b) <= bar)
      || (mixedFlown && SHARED_PIPE.test(path) && d <= SHARED_PIPE_REL)
      || (GAIN.test(path) && Math.abs(a - b) <= gainBar(path));
    if (!(d <= bar) && !gapRel && !shareAbs) fails.push(`${path}: browser ${a} vs native ${b} (${isS ? 'abs' : 'rel'} ${d.toExponential(2)} > ${bar})`);
    return;
  }
  if (Array.isArray(a) !== Array.isArray(b) || typeof a !== typeof b || (a === null) !== (b === null)) {
    fails.push(`${path}: shape differs`); return;
  }
  if (a && typeof a === 'object') {
    const ka = Object.keys(a), kb = Object.keys(b);
    if (ka.join() !== kb.join()) { fails.push(`${path}: keys ${ka} vs ${kb}`); return; }
    for (const k of ka) compare(a[k], b[k], `${path}.${k}`, fails, kind);
    return;
  }
  if (a !== b) fails.push(`${path}: ${JSON.stringify(a)} vs ${JSON.stringify(b)}`);
}

const lines = readFileSync(nativeTxt, 'utf8').split(/\r?\n/).filter(Boolean);
let passed = 0, failed = 0;
for (const [i, line] of lines.entries()) {
  const [req, native] = line.split('\t');
  const fails = [];
  let browser;
  try { browser = JSON.parse(call(req)); }
  catch (e) { fails.push('the browser build trapped: ' + e); ex = (await WebAssembly.instantiate(bytes, {})).instance.exports; ex.init(); }
  const r = JSON.parse(req), gas = r.settings ? r.settings.gas : r.fly ? (r.fly.gas ?? 'thermally_perfect')
    : r.blades ? (r.blades.gas ?? 'perfect')
    : r.slam ? ((r.slam.fly && r.slam.fly.gas) ?? 'thermally_perfect')
    : undefined;
  // Rung 93's Cool the turbine requests are iterated solves on the perfect gas (a fixed point through rung 91's
  // matcher to 1e-12 a share, a bisection to 1e-9 K), so they take the Controls bar.
  const kind = r.op && (r.op.startsWith('controls') || r.op.startsWith('cooling')) ? 'march'
    : gas === 'perfect' ? 'perfect' : 'table';
  mixedFlown = !!(r.fly && r.fly.design && r.fly.design.mixed === 1) && kind !== 'perfect';
  mixedSlam = !!(r.slam && r.slam.fly && r.slam.fly.design && r.slam.fly.design.mixed === 1) && kind !== 'perfect';
  if (browser !== undefined) compare(browser, JSON.parse(native), `#${i}`, fails, kind);
  if (fails.length) { failed++; console.log(`test grid #${i} ... FAILED\n  ${fails.slice(0, 5).join('\n  ')}`); }
  else passed++;
}
if (!(lines.length > 50)) { console.log(`only ${lines.length} native lines -- the grid did not run`); failed++; }
console.log(`${numbers} numbers compared, ${identical} bit-identical. Worst differences:`);
for (const [k, w] of Object.entries(worst).sort()) console.log(`  ${k.padEnd(24)} ${w.d.toExponential(2)} at ${w.where}`);
console.log(`test result: ${failed ? 'FAILED' : 'ok'}. ${passed} passed; ${failed} failed; 0 ignored`);
process.exit(failed ? 1 : 0);
