// The built page, in a REAL browser (docs/plans/sandbox-plan.md § 6): the one layer the Rust tests
// and check.mjs cannot reach -- the loader, the Worker, the "does not run" panel, the linked knobs.
// The project's pages once had no test and looked fine (memory: visuals-model-binding).
//
// A headless Chrome with its OWN profile folder (under W:\temp\claude) and its own debugging port
// (Chrome picks a free one and writes it to the profile), its PID recorded at launch. It is shut
// down through that port; only if it survives is it killed -- by that PID, never by name.
//
// Usage: node browser.mjs PAGE NATIVE_TXT       Prints a cargo-style "test result:" line.
import { spawn, execFileSync } from 'node:child_process';
import { existsSync, readFileSync, mkdirSync, rmSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [page, nativeTxt] = process.argv.slice(2);
const CHROME = process.env.SANDBOX_CHROME || [
  'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe',
  'C:\\Program Files (x86)\\Google\\Chrome\\Application\\chrome.exe',
].find(existsSync);
if (!CHROME) { console.log('no Chrome found (set SANDBOX_CHROME)'); console.log('test result: FAILED. 0 passed; 1 failed; 0 ignored'); process.exit(1); }
const PROFILE = `W:\\temp\\claude\\jet-sandbox-chrome-${process.pid}`;
mkdirSync(PROFILE, { recursive: true });
// The folder is named for this Node's PID, which Windows reuses: on 2026-10-19 a run landed on a folder left by a
// 2026-10-15 run, read THAT run's port file before Chrome rewrote it, and failed "fetch failed" on a dead port.
// So a port file already there is stale by construction; remove it before Chrome starts.
rmSync(`${PROFILE}\\DevToolsActivePort`, { force: true });
const sleep = ms => new Promise(r => setTimeout(r, ms));

const chrome = spawn(CHROME, ['--headless=new', '--disable-gpu', `--user-data-dir=${PROFILE}`,
  '--remote-debugging-port=0', '--no-first-run', '--disable-extensions', 'about:blank'], { stdio: 'ignore' });
console.log(`chrome PID ${chrome.pid}, profile ${PROFILE}`);

function session(wsUrl) {
  const ws = new WebSocket(wsUrl); let id = 0; const pending = new Map(); const events = [];
  ws.onmessage = m => { const d = JSON.parse(m.data); if (d.id && pending.has(d.id)) { pending.get(d.id)(d); pending.delete(d.id); } else if (d.method) events.push(d); };
  const opened = new Promise(r => ws.onopen = r);
  const send = (method, params = {}) => new Promise(r => { const i = ++id; pending.set(i, r); ws.send(JSON.stringify({ id: i, method, params })); });
  return { opened, ws, send, events };
}

let passed = 0, failed = 0;
function check(name, ok, detail = '') {
  if (ok) { passed++; console.log(`test ${name} ... ok`); }
  else { failed++; console.log(`test ${name} ... FAILED${detail ? '\n  ' + detail : ''}`); }
}

// The bars of check.mjs, for comparing the page's opening run with the native one.
function close(a, b, path = '') {
  if (typeof a === 'number') {
    // Rung 100: the settled gaps too, as check.mjs compares them (a gap between two nearly equal speeds: 7.8e-10 at
    // Mach 0.05 from 700 K, 4.4e-16 apart, read 5.7e-7 "relative").
    const isSettled = /\.settled_(lp|hp)$/.test(path);
    const isS = isSettled || /\.s$|\.ts_(burner|reject|afterburner)\.\d+\.0$/.test(path);
    // Rung 99: the thrust gap's parts are small differences (the formula's rest is 0 in algebra): absolute, as check.mjs.
    const isGap = /\.gap_(ram|nozzle)\.\d+$/.test(path);
    // Rung 112's slam: the metal minus its limit, at the metal's own scale, as check.mjs.
    if (/\.cooling\.(start\.|end\.)?over(\.\d+)?$/.test(path)) return Math.abs(a - b) <= 1e-6 ? null : `${path}: ${a} vs ${b}`;
    // Rung 115: the best mixed fan's place, to its search's stopping width, as check.mjs.
    if (/(\.mixed|\.mixer\.best)\.pi_f$/.test(path)) return Math.abs(a - b) <= 1e-4 ? null : `${path}: ${a} vs ${b}`;
    const d = isS || isGap ? Math.abs(a - b) : Math.abs(a - b) / Math.max(Math.abs(a), Math.abs(b), 1e-300);
    return a === b || d <= (isGap ? 1e-10 : isSettled ? 1e-11 : isS ? 1e-6 : 1e-9) ? null : `${path}: ${a} vs ${b}`;
  }
  if (a && typeof a === 'object') {
    for (const k of Object.keys(b)) { const e = close(a[k], b[k], `${path}.${k}`); if (e) return e; }
    return null;
  }
  return a === b ? null : `${path}: ${JSON.stringify(a)} vs ${JSON.stringify(b)}`;
}

let version = null;     // read as soon as the port is up, so the finally below can always close
try {
  let port = null;
  for (let i = 0; i < 100 && !port; i++) {
    try { port = readFileSync(`${PROFILE}\\DevToolsActivePort`, 'utf8').split(/\r?\n/)[0]; } catch { await sleep(100); }
  }
  if (!port) throw new Error('Chrome never opened its debugging port');
  const get = async (path, method = 'GET') => (await fetch(`http://127.0.0.1:${port}${path}`, { method })).json();
  version = await get('/json/version');
  const tab = await get('/json/new?about:blank', 'PUT');
  const s = session(tab.webSocketDebuggerUrl); await s.opened;
  await s.send('Runtime.enable');
  // A ceiling, so a page that never answers FAILS the drive (and the finally closes Chrome) instead of
  // leaving Node to drop out on an unsettled await with Chrome still running -- slice 5's hang did that
  // twice. The slowest single call is one per-pocket burner point, ~10 s.
  const ev = async (expression, ms = 300000) => {
    let timer;
    const late = new Promise((_, no) => { timer = setTimeout(() => no(new Error(`no answer in ${ms / 1000} s: ${expression.slice(0, 160)}`)), ms); });
    const r = await Promise.race([s.send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true }), late])
      .finally(() => clearTimeout(timer));
    if (r.result?.exceptionDetails) throw new Error(JSON.stringify(r.result.exceptionDetails).slice(0, 300));
    return r.result?.result?.value;
  };
  const waitFor = async (expr, ms = 15000) => {
    for (let t = 0; t < ms; t += 100) { if (await ev(expr)) return true; await sleep(100); }
    return false;
  };
  // Start a run, wait IN THE PAGE until it is going, then move a knob. The page waits 200-250 ms for a knob to settle, and a
  // fast or busy machine can finish a short run within that (GitHub runs 51681826154, 51683602800): here the wait is 1 ms,
  // so what is tested is the stop, not who is faster. Answers whether the run was going when the knob moved.
  const startThenMove = (start, ready, id, value, ms = 20000) => ev(`(async () => {
    ${start}; const t0 = performance.now();
    while (!(${ready})) { if (performance.now() - t0 > ${ms}) return false; await new Promise(r => setTimeout(r, 1)); }
    const later = window.setTimeout, el = document.getElementById('${id}'); el.value = '${value}';
    window.setTimeout = (f, d, ...a) => later(f, Math.min(d || 0, 1), ...a);
    try { el.dispatchEvent(new Event('input', {bubbles: true})); el.dispatchEvent(new Event('change', {bubbles: true})); }
    finally { window.setTimeout = later; }
    return true; })()`);
  const shot = async (name, width = 1280, dark = false) => {
    if (!process.env.SANDBOX_SHOTS) return;
    const { writeFileSync } = await import('node:fs');
    mkdirSync(process.env.SANDBOX_SHOTS, { recursive: true });
    await s.send('Emulation.setDeviceMetricsOverride', { width, height: 900, deviceScaleFactor: 1, mobile: width < 500 });
    await s.send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: dark ? 'dark' : 'light' }] });
    await sleep(400);
    const r = await s.send('Page.captureScreenshot', { format: 'png', captureBeyondViewport: true });
    writeFileSync(join(process.env.SANDBOX_SHOTS, `${name}.png`), Buffer.from(r.result.data, 'base64'));
    await s.send('Emulation.clearDeviceMetricsOverride'); await s.send('Emulation.setEmulatedMedia', { features: [] });
  };
  // The page OPENS with the turbine's cooling air charged (rung 112, D14); check 17h reads that opening on the bare address.
  // Every check before it is about the engine cooled for free, which is what the model's own defaults mean. So the page is
  // opened by an address from BEFORE the switch (no `cooling` key: it must open with the switch off), and its three openings,
  // which Reset all and the views' first runs read, are set to free cooling as well.
  const freeCooling = `(() => { DEFAULTS.cooling = 0; B_DEFAULTS.cooling = C_DEFAULTS.cooling = 'off'; B.cooling = C.cooling = 'off'; })()`;
  await s.send('Page.navigate', { url: pathToFileURL(page).href + '#' + encodeURIComponent('{"view":"design"}') });
  const native = JSON.parse(readFileSync(nativeTxt, 'utf8').split(/\r?\n/)[0].split('\t')[1]);

  // 1. The page loads from a double-click (file://) and starts the model off the page's thread.
  const started = await waitFor("window.sandbox && window.sandbox.state !== 'loading' && window.sandbox.state !== 'running' && saveAddress.ready");
  const openedFree = await ev(`[S.cooling, !!window.sandbox.last.cooling, DEFAULTS.cooling]`);
  check('an_address_from_before_the_switch_opens_with_it_off', JSON.stringify(openedFree) === '[0,false,1]', JSON.stringify(openedFree));
  await ev(freeCooling);
  const mode = started ? await ev('window.sandbox.mode') : null;
  check('page_starts_the_model_in_a_worker', started && mode === 'worker', `state/mode: ${started}/${mode}`);

  // 2. Its opening design is the native opening run (the defaults: the production cycle).
  const first = await ev('window.sandbox.last');
  const e2 = first ? close(first, native) : 'no result';
  check('opening_design_matches_the_native_run', !e2, e2);
  const shown = await ev("document.getElementById('v-thrust').textContent");
  check('the_thrust_tile_shows_the_run', first && shown === (first.thrust / 1e3).toLocaleString('en-US', { minimumFractionDigits: 3, maximumFractionDigits: 3 }) || (first && Math.abs(parseFloat(shown.replace(/,/g, '')) - first.thrust / 1e3) < 0.01 * first.thrust / 1e3), `tile ${shown}`);

  // 3. A design that fails INSIDE the model: the panel, its plain words, the model's own message.
  const trapState = await ev(`window.sandbox.set({gas:'reacting', pi_c:1.02, Tt4:2300, M0:0.05, eta_c:0.6, eta_t:0.6, T0:216.65, p0:5529.3})`);
  const bad = await ev(`[document.getElementById('bad').classList.contains('show'), document.getElementById('bad-plain').textContent, document.getElementById('bad-raw').textContent]`);
  check('a_model_failure_shows_the_does_not_run_panel', trapState === 'does-not-run' && bad[0] && /rich/.test(bad[1]) && /rich mixture/.test(bad[2]), JSON.stringify([trapState, bad]));
  // A failure whose message is NOT ASCII (`Σ`): the words request must be escaped for the model's JSON
  // reader, or it traps inside the trap handler and the page never answers (latent from slice 1 until slice 5).
  const sigState = await ev(`window.sandbox.set({gas:'equilibrium', pi_c:3.62, Tt4:2344.7, M0:0.85, eta_c:0.88, eta_t:0.9, T0:216.65, p0:22632})`, 30000);
  const sig = await ev(`[document.getElementById('bad-plain').textContent, document.getElementById('bad-raw').textContent]`);
  check('a_failure_message_that_is_not_ascii_gets_its_plain_words', sigState === 'does-not-run' && /Σ/.test(sig[1]) && !/Σ/.test(sig[0]) && sig[0].length > 40,
        JSON.stringify([sigState, sig]));

  // 4. ...and the model recovers: a precheck refusal next, on the re-created instance.
  const preState = await ev(`window.sandbox.set({gas:'equilibrium', pi_c:10, Tt4:400, M0:0.85, eta_c:0.88, eta_t:0.9, T0:250, p0:50000})`);
  const plain = await ev(`document.getElementById('bad-plain').textContent`);
  check('a_precheck_refusal_names_the_reason', preState === 'does-not-run' && /cool the air/.test(plain), JSON.stringify([preState, plain]));

  // 5. Reset brings back the opening design exactly (same browser, same build: bit for bit).
  await ev(`document.getElementById('reset').click()`);
  await waitFor(`window.sandbox.state === 'ran'`);
  const again = await ev('window.sandbox.last');
  check('reset_reproduces_the_opening_design', JSON.stringify(again) === JSON.stringify(first), 'differs after reset');
  const panelGone = await ev(`!document.getElementById('bad').classList.contains('show')`);
  check('the_panel_clears_when_a_design_runs', panelGone);

  // 6. The linked knobs: moving altitude moves T0/p0 through the standard atmosphere.
  await ev(`(() => { const a = document.getElementById('altitude'); a.value = '11000'; a.dispatchEvent(new Event('input')); })()`);
  const moved = await waitFor(`window.sandbox.last && Math.abs(window.sandbox.last.ambient.altitude - 11000) < 0.01`);
  const amb = await ev('window.sandbox.last.ambient');
  check('altitude_drives_air_temperature_and_pressure', moved && amb.p0 > 22000 && amb.p0 < 23000, JSON.stringify(amb));

  // 7. Pin & compare: pin, change the turbine temperature, and the change columns fill.
  await ev(`document.getElementById('pin').click()`);
  await ev(`window.sandbox.set({Tt4: 1600})`);
  const cmp = await ev(`[document.getElementById('perf-delta').textContent, document.getElementById('d-thrust').textContent, document.getElementById('pin-legend').hidden]`);
  check('pin_and_compare_shows_the_change', cmp[0] === 'Change' && /^\+/.test(cmp[1]) && cmp[2] === false, JSON.stringify(cmp));

  // 8. FLY IT (slice 3). Back to the opening design, then freeze it: the first fly point is the
  // design flown at its own point -- the native `{"op":"fly","fly":{}}` -- and lands on 100 % speed.
  await ev(`document.getElementById('reset').click()`);
  // Wait for the RESET's own run (an older finished run also reads 'ran').
  await waitFor(`window.sandbox.state === 'ran' && window.sandbox.last.nu === undefined && window.sandbox.last.thrust === ${first.thrust}`);
  await shot('design-light');
  // RUNG 111: the opening design (fan pressure ratio 1.6, no bypass air) flies TWO shafts: both at 100 % at its point
  // (gate 11's 1e-6: the split's own error is ~1e-10).
  await ev(`document.getElementById('mode-fly').click()`);
  const flew = await waitFor(`window.sandbox.view() === 'fly' && window.sandbox.state === 'ran' && window.sandbox.last && window.sandbox.last.two !== undefined`);
  const fly0 = await ev('window.sandbox.last');
  const nativeFly = JSON.parse(readFileSync(nativeTxt, 'utf8').split(/\r?\n/).find(l => l.startsWith('{"op":"fly","fly":{}}')).split('\t')[1]);
  const e8 = fly0 ? close(fly0, nativeFly) : 'no fly result';
  check('fly_it_opens_on_the_design_point_and_matches_native', flew && !e8 && Math.abs(fly0.two.nu_fan - 1) < 1e-6
        && Math.abs(fly0.two.nu_hp - 1) < 1e-6, e8 || `speeds ${fly0 && fly0.two && [fly0.two.nu_fan, fly0.two.nu_hp]}`);
  const vis = await ev(`['fly-set','fly2-tiles','map-card','slam-set','slam-card','cycle-set','fly-tiles','map-which','fly-fan-map-row','fly-fan-stall-row'].map(i => document.getElementById(i).hidden)`);
  check('fly_mode_shows_its_knobs_and_hides_the_design', JSON.stringify(vis) === '[false,false,false,false,false,true,true,false,false,false]', JSON.stringify(vis));
  // The frozen line shows BOTH: the design as set (slice 1's own run) and the convergent re-run.
  const frozen = await ev(`document.getElementById('frozen').textContent`);
  const kn = (frozen.match(/[\d,.]+ kN/g) || []).map(t => parseFloat(t.replace(/,/g, '')));
  check('the_frozen_line_shows_the_design_as_set_and_the_re_run', /As you set it \(a fully expanded nozzle, equilibrium-chemistry gas\)/.test(frozen)
        && kn.length === 2 && Math.abs(kn[0] - first.thrust / 1e3) < 0.01 && Math.abs(kn[1] - fly0.design_point.thrust / 1e3) < 0.01, frozen);

  // 9. Throttle back: both shafts slow, and the running line streams onto the map — the low-pressure compressor's,
  // then the HP compressor's at the switch (its own axis, its own point).
  await ev(`(() => { const a = document.getElementById('fly-Tt4'); a.value = '1200'; a.dispatchEvent(new Event('input')); })()`);
  const slowed = await waitFor(`window.sandbox.last && window.sandbox.last.fly && window.sandbox.last.fly.Tt4 === 1200`);
  const nu12 = await ev('[window.sandbox.last.two.nu_fan, window.sandbox.last.two.nu_hp]');
  const lined = await waitFor(`window.sandbox.line > 8`, 60000);
  const drawn = await ev(`document.querySelectorAll('#map .rline, #map .stall, #map .speed, #map .now').length`);
  const lpAxis = await ev(`document.getElementById('map').textContent`);
  await ev(`document.getElementById('map-hp').click()`);
  const hpMap = await ev(`[document.querySelectorAll('#map .rline, #map .stall, #map .speed, #map .now').length, document.getElementById('map').textContent, document.getElementById('map-hp').getAttribute('aria-pressed')]`);
  await ev(`document.getElementById('map-fan').click()`);
  check('throttle_back_slows_the_shaft_and_draws_the_running_line', slowed && nu12[0] < 0.97 && nu12[1] < 0.97 && lined && drawn >= 8
        && /low-pressure compressor pressure ratio/.test(lpAxis) && hpMap[0] >= 8 && /HP compressor pressure ratio/.test(hpMap[1]) && hpMap[2] === 'true',
        `speeds ${nu12}, line ${await ev('window.sandbox.line')}, drawn ${drawn}, HP ${hpMap[0]} ${hpMap[2]}`);
  // The two-shaft tiles read the reply: both speeds, both stall margins.
  const tiles2 = await ev(`['v-nuf','v-nuh','v-opr','v-mcore','v-smf','v-smh'].map(i => document.getElementById(i).textContent)`);
  const t12 = await ev('window.sandbox.last.two');
  check('the_two_shaft_tiles_read_the_reply', Math.abs(parseFloat(tiles2[0]) - t12.nu_fan * 100) < 0.01 && Math.abs(parseFloat(tiles2[1]) - t12.nu_hp * 100) < 0.01
        // the margins show 3 significant digits: within half a unit of the third
        && Math.abs(parseFloat(tiles2[4]) - t12.stall_fan.sm_n * 100) <= 0.5 * 10 ** (Math.floor(Math.log10(Math.abs(t12.stall_fan.sm_n * 100))) - 2)
        && Math.abs(parseFloat(tiles2[5]) - t12.stall_hp.sm_n * 100) <= 0.5 * 10 ** (Math.floor(Math.log10(Math.abs(t12.stall_hp.sm_n * 100))) - 2),
        JSON.stringify([tiles2, t12.nu_fan, t12.nu_hp]));

  // 10. Below idle: the fly view's own plain words, then recovery.
  const idle = await ev(`window.sandbox.fly({Tt4: 400})`);
  const idleText = await ev(`[document.getElementById('bad-title').textContent, document.getElementById('bad-plain').textContent]`);
  check('below_idle_says_so_in_the_fly_views_words', idle === 'does-not-run' && /does not run here/.test(idleText[0]) && /idle|shaft speed|throttle|Raise Tt4/.test(idleText[1]), JSON.stringify([idle, idleText]));
  const back = await ev(`window.sandbox.fly({Tt4: 1300})`);
  check('the_fly_view_recovers_after_a_failure', back === 'ran' && !(await ev(`document.getElementById('bad').classList.contains('show')`)), back);

  // 11. In fly mode the flight knobs move the FLIGHT, never the frozen design.
  const designBefore = await ev('JSON.stringify(window.sandbox.last.design_point)');
  await ev(`(() => { const a = document.getElementById('altitude'); a.value = '11000'; a.dispatchEvent(new Event('input')); })()`);
  // (11 km on the design flight's day, ~2 K below standard: the pressure is not the standard 22 632 Pa,
  // so read the altitude the result reports, as step 6 does.)
  const climbed = await waitFor(`window.sandbox.last && window.sandbox.last.fly && Math.abs(window.sandbox.last.ambient.altitude - 11000) < 0.01 && window.sandbox.last.fly.p0 < 23000`);
  const designAfter = await ev('JSON.stringify(window.sandbox.last.design_point)');
  const where = await ev(`JSON.stringify([window.sandbox.state, window.sandbox.last.fly, document.getElementById('altitude').value, document.getElementById('bad-plain').textContent])`);
  check('fly_altitude_moves_the_flight_not_the_design', climbed && designBefore === designAfter, `${climbed} ${where}`);

  if (process.env.SANDBOX_SHOTS) {
    await shot('fly-light'); await shot('fly-dark', 1280, true); await shot('fly-phone', 390);
    // The states nobody had looked at: the nozzle unchoked (the stall tile's words) and a failure.
    await ev(`window.sandbox.fly({T0: 250, p0: 50000, Tt4: 450})`); await shot('fly-unchoked');
    await ev(`window.sandbox.fly({Tt4: 400})`); await shot('fly-failed');
    await ev(`window.sandbox.fly({Tt4: 1300})`);
  }

  // RUNG 111 step 4: the slam on two shafts (no bypass air). At the design flight and throttle, the default slam (the
  // native `{"op":"slam","slam":{}}`) is the page's temperature-commanded run; both runs reach the chart and the map,
  // the table names both shafts, and the shaft toggle redraws the flow chart for the other compressor (its own path,
  // its own stall line — which sits at the same height whenever it is the chart's lowest value, so the PATH is compared).
  const nativeOf2 = pred => JSON.parse(readFileSync(nativeTxt, 'utf8').split(/\r?\n/).find(l => pred(l.split('\t')[0])).split('\t')[1]);
  await ev(`window.sandbox.fly({T0: 250, p0: 50000, M0: 0.85, Tt4: 1500})`);
  const sl2 = await ev(`window.sandbox.slam({from: 1100, ramp: 0.5, settle: 3, mode: 'both'}).then(r => r)`, 180000);
  const es2 = sl2 && sl2.temperature ? close(sl2.temperature, nativeOf2(q => q === '{"op":"slam","slam":{}}')) : 'no slam result';
  await ev(`document.getElementById('q-phi').click()`);
  const drawn2 = await ev(`[document.querySelectorAll('#slam-chart .tcmd, #slam-chart .tfuel').length, document.querySelectorAll('#map .tcmd, #map .tfuel').length,
    document.getElementById('slam-table').tBodies[0].rows.length, document.getElementById('slam-which').hidden,
    document.querySelector('#slam-chart .stall') !== null && document.querySelector('#slam-chart path.tcmd').getAttribute('d'),
    document.getElementById('slam-table').tBodies[0].rows[7].cells[1].textContent]`);
  await ev(`document.getElementById('slam-hp').click()`);
  const hpStall = await ev(`[document.querySelector('#slam-chart .stall') !== null && document.querySelector('#slam-chart path.tcmd').getAttribute('d'), document.getElementById('map-hp').getAttribute('aria-pressed'), document.querySelectorAll('#map .tcmd, #map .tfuel').length]`);
  await ev(`document.getElementById('slam-fan').click()`); await ev(`document.getElementById('q-Tt4').click()`);
  const lpEnd = sl2 && sl2.temperature && sl2.temperature.two ? sl2.temperature.two.nu_lp[sl2.temperature.two.nu_lp.length - 1] * 100 : NaN;
  check('the_slam_on_two_shafts_matches_native_and_draws_both_shafts', !es2 && sl2.fuel && sl2.fuel.ok === 1 && sl2.fuel.two
        && drawn2[0] === 4 && drawn2[1] === 2 && drawn2[2] === 12 && drawn2[3] === false && drawn2[4]
        && Math.abs(parseFloat(drawn2[5]) - lpEnd) < 0.05 && hpStall[0] && hpStall[0] !== drawn2[4]
        && hpStall[1] === 'true' && hpStall[2] === 2, (es2 || '') + ` ${JSON.stringify([drawn2, hpStall, lpEnd])}`);
  if (process.env.SANDBOX_SHOTS) {
    await shot('slam-two'); await ev(`document.getElementById('q-nu').click()`); await shot('slam-two-nu');
    await ev(`document.getElementById('q-Tt4').click()`);
  }
  // RUNG 114: the same slam on a turbofan. The native runs at the rotors' own ratio; the bypass-ratio chart draws; the button
  // names the fan; a run too short for the fan's shaft says how much is still to come; and without a fan the chart's button goes.
  await ev(`window.sandbox.design()`, 60000); await ev(`window.sandbox.set({alpha: 6})`, 60000);
  await ev(`window.sandbox.fly({T0: 250, p0: 50000, M0: 0.85, Tt4: 1500})`, 60000);
  const slF = await ev(`window.sandbox.slam({from: 1100, ramp: 0.5, settle: 3, mode: 'both', weights: 'rotors'}).then(r => r)`, 180000);
  const natF = nativeOf2(q => { const x = JSON.parse(q); return x.op === 'slam' && x.slam.fly && x.slam.fly.design.alpha === 6 && !x.slam.fly.cooling && x.slam.weights === 'rotors' && x.slam.mode === 'fuel' && x.slam.settle === 3; });
  const eF = slF && slF.fuel ? close(slF.fuel, natF) : 'no slam result';
  await ev(`document.getElementById('q-alpha').click()`);
  const drawnF = await ev(`[document.querySelectorAll('#slam-chart .tcmd, #slam-chart .tfuel').length, document.getElementById('slam-fan').textContent,
    document.getElementById('slam-stops').textContent, document.getElementById('slam-table').textContent, document.getElementById('q-alpha').hidden]`);
  check('a_turbofan_slams_and_shows_its_bypass_ratio', !eF && slF.fuel.ok === 1 && slF.fuel.two.rho > 2 && slF.fuel.alpha.length === slF.fuel.s.length
        && drawnF[0] === 4 && /Fan/.test(drawnF[1]) && /thrust change still to come/.test(drawnF[2]) && /Bypass ratio: lowest to highest/.test(drawnF[3])
        && !/NaN|undefined/.test(drawnF[3]) && drawnF[4] === false, (eF || '') + ' ' + JSON.stringify([slF && slF.fuel && slF.fuel.reason, drawnF]));
  if (process.env.SANDBOX_SHOTS) { await shot('slam-turbofan'); await shot('slam-turbofan-phone', 390); }
  await ev(`window.sandbox.design()`, 60000); await ev(`window.sandbox.set({alpha: 0})`, 60000);
  await ev(`window.sandbox.fly({T0: 250, p0: 50000, M0: 0.85, Tt4: 1500})`, 60000);
  await ev(`window.sandbox.slam({from: 1100, ramp: 0.5, settle: 3, mode: 'both', weights: 'equal'}).then(r => 1)`, 180000);
  check('without_a_fan_the_bypass_chart_goes', await ev(`document.getElementById('q-alpha').hidden && document.getElementById('q-Tt4').getAttribute('aria-pressed') === 'true'
        && !window.sandbox.slamRuns().fuel.alpha`));
  // The afterburner on two shafts, held lit (the native first lit line on the opening design): less thrust than unlit,
  // station 7 drawn, both compressors' unlit margins beside the lit ones; then not fitted again.
  const lit2State = await ev(`window.sandbox.fly({ab: 'lit', Tt7: 1900})`, 60000);
  const lit2 = await ev('window.sandbox.last');
  const eLit2 = lit2 ? close(lit2, nativeOf2(q => q.startsWith('{"op":"fly"') && q.includes('"ab":"lit"') && q.includes('"Tt7":1900')
    && !q.includes('a8_') && q.includes('},"gas":"thermally_perfect"') && !q.includes('"pi_f":1.0'))) : 'no result';
  const ab2Shown = await ev(`[document.getElementById('ab-tiles').hidden, document.getElementById('fly2-tiles').hidden,
    document.getElementById('d-smf').textContent, document.getElementById('d-smh').textContent,
    [...document.getElementById('stations').tBodies[0].rows].map(r => r.cells[0].textContent).join('|')]`);
  check('the_lit_afterburner_on_two_shafts_matches_native_and_shows_its_tiles', lit2State === 'ran' && !eLit2 && lit2.two
        && lit2.afterburner && lit2.thrust < lit2.afterburner.dry.thrust && ab2Shown[0] === false && ab2Shown[1] === false
        && /^unlit: /.test(ab2Shown[2]) && /^unlit: /.test(ab2Shown[3]) && /7 · afterburner exit/.test(ab2Shown[4]),
        eLit2 || `${lit2State} ${JSON.stringify(ab2Shown)}`);
  await ev(`window.sandbox.fly({ab: 'none'})`);

  // The one-shaft engine — the fan pressure ratio at 1 (`check_one_shaft_requests`): back to Design, π_f 1, fly again.
  const piF0 = await ev('window.sandbox.last.design_point.pi_f');
  await ev(`document.getElementById('mode-design').click()`);
  await ev(`window.sandbox.set({pi_f: 1})`);
  const oneState = await ev(`window.sandbox.fly({})`);
  const oneFly = await ev('window.sandbox.last');
  const nativeOf1 = pred => JSON.parse(readFileSync(nativeTxt, 'utf8').split(/\r?\n/).find(l => pred(l.split('\t')[0])).split('\t')[1]);
  const nativeOneFly = nativeOf1(q => q.startsWith('{"op":"fly"') && q.includes('"pi_f":1.0') && !q.includes('"ab"'));
  const e1 = oneFly ? close(oneFly, nativeOneFly) : 'no result';
  const vis1 = await ev(`['fly-tiles','fly2-tiles','map-which','fly-fan-map-row'].map(i => document.getElementById(i).hidden)`);
  check('a_fan_pressure_ratio_of_1_flies_one_shaft_and_matches_native', oneState === 'ran' && !e1 && oneFly.two === undefined
        && Math.abs(oneFly.nu - 1) < 1e-9 && JSON.stringify(vis1) === '[false,true,true,true]', e1 || `${oneState} ${JSON.stringify(vis1)}`);

  // 11b. SLAM THE THROTTLE (slice 4 A). Back at the design flight and throttle, the page's opening slam
  // (temperature commanded) is the native one-shaft slam; the fuel-metered run overshoots; both
  // paths reach the time chart and the map.
  await ev(`window.sandbox.fly({T0: 250, p0: 50000, M0: 0.85, Tt4: 1500})`);
  const sl = await ev(`window.sandbox.slam({from: 1100, ramp: 0.5, settle: 3, mode: 'both'}).then(r => r)`);
  const nativeSlam = nativeOf1(q => q.startsWith('{"op":"slam"') && q.includes('"pi_f":1.0') && !q.includes('"ab"'));
  const es = sl && sl.temperature ? close(sl.temperature, nativeSlam) : 'no slam result';
  const over = sl && sl.fuel && sl.fuel.ok ? Math.max(...sl.fuel.Tt4) - sl.fuel.end.Tt4 : NaN;
  // Each run draws two paths: the whole run thin and dashed, its choked stretches full width on top.
  const drawnS = await ev(`[document.querySelectorAll('#slam-chart .tcmd, #slam-chart .tfuel').length, document.querySelectorAll('#map .tcmd, #map .tfuel').length, document.getElementById('slam-table').tBodies[0].rows.length, document.getElementById('slam-card').hidden]`);
  check('the_slam_matches_native_and_the_fuel_run_overshoots', !es && over > 100 && drawnS[0] === 4 && drawnS[1] === 2 && drawnS[2] === 8 && drawnS[3] === false,
        (es || '') + ` overshoot ${over} K, drawn ${JSON.stringify(drawnS)}`);
  // A fuel slam that outruns the model's fuel range: the points it has, and why it stopped, in words.
  const st = await ev(`window.sandbox.slam({from: 1000, ramp: 0.1, settle: 3, mode: 'fuel'}).then(r => r)`);
  const stopText = await ev(`document.getElementById('slam-stops').textContent`);
  check('a_stopped_run_shows_its_points_and_says_why', st && st.fuel && st.fuel.ok === 1 && st.fuel.stop && st.fuel.stop.kind === 'fuel_cap'
        && st.fuel.s.length === 5 && /stopped at .* after 5 of \d+ points/.test(stopText) && /fuel arrived faster/.test(stopText) && /Model message/.test(stopText),
        JSON.stringify([st && st.fuel && st.fuel.stop, stopText.slice(0, 200)]));
  // A starting throttle below idle: no shaft speed balances there, and the words name WHICH throttle. (400 K stood here
  // until 2026-12-27, but the engine turns steadily there, making drag; only a crash had stopped it.)
  await ev(`window.sandbox.slam({from: 300, ramp: 0.5, settle: 1, mode: 'temperature'})`);
  const idleSlam = await ev(`document.getElementById('slam-stops').textContent`);
  check('a_slam_from_below_idle_names_the_starting_throttle', /^At the starting throttle \(300 K\): No shaft speed gives a workable operating point/.test(idleSlam), idleSlam.slice(0, 200));
  // A knob moved during a slow run stops it (its worker is killed), and the new run finishes.
  const k0 = await ev('window.sandbox.kills');
  const slamGoing = await startThenMove(`window.sandbox.slam({from: 1100, settle: 10, mode: 'both'})`, `window.sandbox.slamState === 'running'`, 'slam-ramp', '0.3');
  const fin = await waitFor(`window.sandbox.slamState === 'done' && window.sandbox.slamRuns().fuel && window.sandbox.slamRuns().fuel.slam && window.sandbox.slamRuns().fuel.slam.ramp === 0.3`, 60000);
  check('a_knob_move_stops_a_running_slam_and_the_new_one_finishes', slamGoing && fin && (await ev('window.sandbox.kills')) > k0, `going ${slamGoing}, finished ${fin}, kills ${k0} -> ${await ev('window.sandbox.kills')}`);
  await ev(`window.sandbox.slam({from: 1100, ramp: 0.5, settle: 3, mode: 'both'})`);
  if (process.env.SANDBOX_SHOTS) {
    await shot('slam-light'); await shot('slam-dark', 1280, true); await shot('slam-phone', 390);
    await ev(`document.getElementById('q-phi').click()`); await shot('slam-phi');
    await ev(`window.sandbox.slam({from: 1000, ramp: 0.1, settle: 3, mode: 'fuel'})`); await shot('slam-stopped');
    await ev(`document.getElementById('q-Tt4').click()`);
    await ev(`window.sandbox.slam({from: 1100, ramp: 0.5, settle: 3, mode: 'both'})`);
  }

  // 11c. RUNG 102: the afterburner fitted to the engine you fly. Lit with the nozzle held is the native first of
  // check_ab_fly_requests and gives LESS thrust than unlit; opened by the rule it gives more; the slam refuses a fitted
  // afterburner in words; "not fitted" restores the plain engine bit for bit.
  await ev(`window.sandbox.fly({T0: 250, p0: 50000, M0: 0.85, Tt4: 1500})`);
  const plainFly = await ev('window.sandbox.last');
  const litState = await ev(`window.sandbox.fly({ab: 'lit', Tt7: 1900})`, 30000);
  const litFly = await ev('window.sandbox.last');
  const nativeLitFly = JSON.parse(readFileSync(nativeTxt, 'utf8').split(/\r?\n/).find(l => {
    const q = l.split('\t')[0];
    return q.startsWith('{"op":"fly"') && q.includes('"ab":"lit"') && q.includes('"Tt7":1900') && !q.includes('a8_')
      && q.includes('"gas":"thermally_perfect"') && q.includes('"M0":0.85') && q.includes('"pi_f":1.0');
  }).split('\t')[1]);
  const eLit = litFly ? close(litFly, nativeLitFly) : 'no result';
  check('the_lit_afterburner_flown_matches_native_and_gives_less_thrust_held', litState === 'ran' && !eLit
        && litFly.afterburner && litFly.thrust < litFly.afterburner.dry.thrust, eLit || litState);
  const flyAbShown = await ev(`[document.getElementById('fly-ab-set').hidden, document.getElementById('fly-ab-box').hidden,
    document.getElementById('ab-tiles').hidden, document.getElementById('d-ab-a8').textContent,
    [...document.getElementById('stations').tBodies[0].rows].map(r => r.cells[0].textContent).join('|')]`);
  check('the_flown_afterburner_shows_its_knobs_tiles_and_station', flyAbShown[0] === false && flyAbShown[1] === false
        && flyAbShown[2] === false && /held at its dry size/.test(flyAbShown[3]) && /7 · afterburner exit/.test(flyAbShown[4]),
        JSON.stringify(flyAbShown));
  const matched = await ev(`window.sandbox.fly({a8_match: 1})`, 30000);
  const mFly = await ev('window.sandbox.last');
  check('opened_by_the_rule_the_lit_engine_beats_unlit_at_the_dry_core', matched === 'ran' && mFly.thrust > mFly.afterburner.dry.thrust
        && Math.abs(mFly.nu - mFly.afterburner.dry.nu) < 1e-9 && /by the rule/.test(await ev(`document.getElementById('d-ab-a8').textContent`)),
        JSON.stringify([matched, mFly.thrust, mFly.afterburner && mFly.afterburner.dry]));
  if (process.env.SANDBOX_SHOTS) { await shot('fly-afterburner'); await shot('fly-afterburner-phone', 390); }
  await ev(`window.sandbox.slam({from: 1100, ramp: 0.5, settle: 3, mode: 'both'})`);
  const abSlam = await ev(`document.getElementById('slam-stops').textContent`);
  check('the_slam_refuses_a_fitted_afterburner_in_words', /without an afterburner/.test(abSlam), abSlam.slice(0, 200));
  await ev(`window.sandbox.fly({ab: 'none', a8_match: 0, Tt7: 2000})`, 30000);
  check('not_fitted_restores_the_plain_engine', JSON.stringify(await ev('window.sandbox.last')) === JSON.stringify(plainFly), 'differs');
  await ev(`window.sandbox.slam({from: 1100, ramp: 0.5, settle: 3, mode: 'both'})`);

  // 12. The slow gas runs when the knob is let go, not per step of a drag.
  await ev(`(() => { const g = document.getElementById('fly-gas'); g.value = 'equilibrium'; g.dispatchEvent(new Event('change')); })()`);
  const eq = await waitFor(`window.sandbox.last && window.sandbox.last.fly && window.sandbox.last.fly.gas === 'equilibrium' && window.sandbox.state === 'ran'`, 20000);
  const n0 = await ev('window.sandbox.last.fly.Tt4');
  await ev(`(() => { const r = document.getElementById('fly-Tt4-r'); r.value = '1250'; r.dispatchEvent(new Event('input')); })()`);
  await sleep(1500);
  const held = await ev('window.sandbox.last.fly.Tt4');
  await ev(`document.getElementById('fly-Tt4-r').dispatchEvent(new Event('change'))`);
  const released = await waitFor(`window.sandbox.last.fly.Tt4 === 1250 && window.sandbox.state === 'ran'`, 20000);
  check('the_slow_gas_runs_on_release', eq && held === n0 && released, `eq ${eq}, held ${held} (was ${n0}), released ${released}`);
  // ...and on the equilibrium gas the slam is refused, in words.
  const eqSlam = await waitFor(`window.sandbox.slamState !== 'running' && /does not run on the equilibrium gas/.test(document.getElementById('slam-stops').textContent)`, 20000);
  check('the_slam_is_refused_on_the_equilibrium_gas_in_words', eqSlam, await ev(`document.getElementById('slam-stops').textContent`));
  // RUNG 111: back to the opening design's fan pressure ratio (section 17 reads the opening design exactly).
  await ev(`document.getElementById('mode-design').click()`);
  await ev(`window.sandbox.set({pi_f: ${piF0}})`);

  // 13. SIZE THE BLADES (slice 2). The opening sizing is the native `blade_size` of the defaults (rung
  // 85's default cell), and the lever sweep streams in on its own worker.
  const nativeOf = req => JSON.parse(readFileSync(nativeTxt, 'utf8').split(/\r?\n/).find(l => l.startsWith(req + '\t')).split('\t')[1]);
  await ev(`document.getElementById('mode-blades').click()`);
  const sized = await waitFor(`window.sandbox.view() === 'blades' && window.sandbox.state === 'ran' && window.sandbox.last && window.sandbox.last.lp !== undefined`);
  const b0 = await ev('window.sandbox.last');
  const eb = b0 ? close(b0, nativeOf('{"op":"blade_size","blades":{}}')) : 'no sizing';
  const tiles = await ev(`['v-klp','v-khp'].map(i => document.getElementById(i).textContent)`);
  check('blades_open_on_rung_85s_default_cell_and_match_native', sized && !eb && tiles.join() === '2,5', eb || JSON.stringify(tiles));
  const bvis = await ev(`['blades-set','bk-set','lever-set','bl-machine-card','bl-lever-card','flight-set','ts-card','out'].map(i => document.getElementById(i).hidden)`);
  check('blades_view_shows_its_cards_and_hides_the_rest', JSON.stringify(bvis) === '[false,false,false,false,false,true,true,true]', JSON.stringify(bvis));
  const swept = await waitFor(`window.sandbox.lever === 9`, 30000);
  const p0 = await ev('window.sandbox.points()[0]');
  // The native grid's design-point lever request (the defaults at 1500 K), found by its fields: JS and
  // Rust spell 1500.0 differently, so request text cannot be matched.
  const nativeLever = JSON.parse(readFileSync(nativeTxt, 'utf8').split(/\r?\n/).filter(Boolean).map(l => l.split('\t'))
    .find(([q]) => { const r = JSON.parse(q); return r.op === 'blade_lever' && r.Tt4 === 1500 && JSON.stringify(r.blades) === JSON.stringify(b0.blades); })?.[1] ?? 'null');
  const e13 = !p0 ? 'no point' : !nativeLever ? 'no native design-point lever line' : close(p0, nativeLever);
  const drawn13 = await ev(`[document.querySelectorAll('#bl-lever-chart .lp, #bl-lever-chart .hp, #bl-lever-chart .redline').length, document.getElementById('bl-lever-table').tBodies[0].rows.length, document.querySelectorAll('#bl-stair .steps, #bl-stair .rnow').length]`);
  check('the_lever_sweep_streams_and_its_design_point_matches_native', swept && !e13 && drawn13[0] >= 6 && drawn13[1] === 9 && drawn13[2] === 2, (e13 || '') + ' ' + JSON.stringify(drawn13));

  // 13b. Rung 112 (D16): the engine charged for its turbine's cooling air, through its own dropdown. The sized blades do not
  // move by a bit; re-set, the lever's design point is the native reply and the air falls with the throttle (the LP overspeed
  // with it); fixed, one share everywhere and the metal cooler than its limit; off, the opening sweep again.
  {
  const nativeCool = readFileSync(nativeTxt, 'utf8').split(/\r?\n/).filter(l => /^\{"op":"blade_/.test(l) && l.includes('"cooling":"reset"'))
    .map(l => l.split('\t')).map(([q, r]) => ({ q: JSON.parse(q), r: JSON.parse(r) }));
  const free = await ev('window.sandbox.points()');
  const pickAir = async m => { await ev(`window.sandbox.lever = 0; (e => { e.value = '${m}'; e.dispatchEvent(new Event('change')); })(document.getElementById('bl-cooling'))`);
    return waitFor(`window.sandbox.state === 'ran' && ((window.sandbox.last.cooling || {}).shares || 'off') === '${m}' && window.sandbox.lever === 9
      && window.sandbox.points().every(p => (p.cool_vane !== undefined) === (${m !== 'off'}))`, 60000); };
  const table13 = () => ev(`[...document.getElementById('bl-lever-table').tBodies[0].rows].map(r => [...r.cells].map(c => c.textContent))`);
  const airR = await pickAir('reset'), sizeR = await ev('window.sandbox.last'), ptsR = await ev('window.sandbox.points()'), rowsR = await table13();
  const same = JSON.stringify([sizeR.lp, sizeR.hp]) === JSON.stringify([b0.lp, b0.hp]);
  const nats = nativeCool.filter(x => JSON.stringify(x.q.blades) === JSON.stringify(sizeR.blades));
  const nSize = nats.find(x => x.q.op === 'blade_size'), nLevers = nats.filter(x => x.q.op === 'blade_lever');
  const eSize = nSize ? close(sizeR, nSize.r) : 'no native sizing';
  const eLever = nLevers.length < 3 ? `${nLevers.length} native throttles` : nLevers.map(x => close(ptsR.find(p => p.Tt4 === x.q.Tt4), x.r)).find(Boolean);
  const airs = ptsR.map(p => p.cool_vane + p.cool_blade), low = ptsR.reduce((a, p) => (p.Tt4 < a.Tt4 ? p : a)), was = free.find(p => p.Tt4 === low.Tt4);
  const seen = await ev(`['bl-charge-box', 'bl-cool-line'].map(i => document.getElementById(i).hidden).concat([/vanes take [\\d.]+ %/.test(document.getElementById('bl-cool-line').textContent)])`);
  if (process.env.SANDBOX_SHOTS) { await shot('blades-charged'); await shot('blades-charged-phone', 390); }
  check('the_blades_engine_pays_for_its_cooling_air', airR && same && !eSize && !eLever && Math.max(...airs) > 0.05 && Math.min(...airs) === 0
        && low.n_lp < was.n_lp - 0.03 && low.n_hp_bare > was.n_hp_bare + 0.02 && rowsR.every(r => r.length === 11) && rowsR[0][10] === 'at the limit'
        && JSON.stringify(seen) === '[false,false,true]', JSON.stringify([airR, same, eSize, eLever, airs, seen, rowsR[0], rowsR[8]]));
  const airF = await pickAir('fixed'), ptsF = await ev('window.sandbox.points()'), rowsF = await table13();
  const heldF = Math.max(...ptsF.map(p => Math.abs(p.cool_vane + p.cool_blade - airs[0])));
  const lowF = ptsF.find(p => p.Tt4 === low.Tt4);
  const airOff = await pickAir('off');
  const back = JSON.stringify(await ev('window.sandbox.points()')) === JSON.stringify(free) && JSON.stringify(await ev('window.sandbox.last')) === JSON.stringify(b0);
  check('fixed_cooling_air_leaves_the_lever_where_it_was_and_the_switch_goes_off', airF && heldF < 1e-9 && Math.abs(lowF.n_lp - was.n_lp) < 0.015
        && / below$/.test(rowsF[8][10]) && airOff && back && await ev(`document.getElementById('bl-charge-box').hidden && document.querySelector('#bl-lever-table .bl-air').hidden`),
        JSON.stringify([airF, heldF, lowF.n_lp, was.n_lp, rowsF[8], airOff, back]));
  }

  // 14. A design whose low throttles never reach the target or are not modelled: both shown in words.
  await ev(`window.sandbox.blades({pi_lpc: 4, pi_hpc: 10, Tt4: 1200})`);
  // The PREVIOUS sweep's count still reads 9 until this design's sweep starts (200 ms later): wait for
  // THIS design's grid, which starts at its own 1200 K.
  await waitFor(`window.sandbox.lever === 9 && window.sandbox.points()[0].Tt4 === 1200`, 30000);
  const rows = await ev(`[...document.getElementById('bl-lever-table').tBodies[0].rows].map(r => r.textContent)`);
  // Rung 103: the two lowest throttles (720, 780 K) were "Not modelled: … nozzle unchokes"; the view now re-solves them,
  // so they are lever rows like the rest (both short of the target) and no row says the old words.
  check('unreached_and_not_modelled_throttles_are_said_in_words', rows.length === 9 && rows.filter(r => /no \(last setting\)/.test(r)).length >= 2
        && rows.filter(r => /Not modelled/.test(r)).length === 0 && /^720no \(last setting\)/.test(rows[8]), JSON.stringify(rows.slice(-3)));
  if (process.env.SANDBOX_SHOTS) { await shot('blades-light'); await shot('blades-dark', 1280, true); await shot('blades-phone', 390); }

  // 15. Blades that cannot be built: the panel in plain words, then recovery.
  const badB = await ev(`window.sandbox.blades({hp: {h: 1.0}})`);
  const badText = await ev(`[document.getElementById('bad-title').textContent, document.getElementById('bad-plain').textContent]`);
  check('blades_that_cannot_be_built_say_why', badB === 'does-not-run' && /cannot be built/.test(badText[0]) && /high-pressure spool's hub-to-tip/.test(badText[1]), JSON.stringify([badB, badText]));
  if (process.env.SANDBOX_SHOTS) await shot('blades-failed');
  await ev(`document.getElementById('reset').click()`);
  const rebuilt = await waitFor(`window.sandbox.state === 'ran' && window.sandbox.last.lp && window.sandbox.last.blades.pi_lpc === 3`);
  check('the_blades_view_recovers_on_reset', rebuilt && JSON.stringify(await ev('window.sandbox.last')) === JSON.stringify(b0), 'differs after reset');

  // 16. On the slow gas a knob move STOPS the running sweep (its worker is killed) and a new one finishes.
  const killsBefore = await ev('window.sandbox.kills');
  await ev(`window.sandbox.blades({gas: 'thermally_perfect'})`);
  const busy = await waitFor(`/computing throttle [2-9]/.test(document.getElementById('bl-progress').textContent)`, 30000);
  await ev(`(() => { const a = document.getElementById('bk-h'); a.value = '0.55'; a.dispatchEvent(new Event('input')); })()`);
  const done16 = await waitFor(`window.sandbox.lever === 9 && window.sandbox.last.blades.lp.h === 0.55 && window.sandbox.last.blades.hp.h === 0.55`, 120000);
  const kills = await ev('window.sandbox.kills');
  check('a_knob_move_stops_a_slow_sweep_and_the_new_one_finishes', busy && done16 && kills > killsBefore, `busy ${busy}, done ${done16}, kills ${killsBefore} -> ${kills}`);

  // 16b. CONTROLS (slice 4 B). The opening run is the native `{"op":"controls","controls":{}}`, and the view
  // shows its own knobs and cards.
  await ev(`document.getElementById('mode-controls').click()`);
  const cOpen = await waitFor(`window.sandbox.view() === 'controls' && window.sandbox.ctlState === 'done' && window.sandbox.last && window.sandbox.last.controls !== undefined`, 30000);
  const c0 = await ev('window.sandbox.last');
  const ec = c0 ? close(c0, nativeOf('{"op":"controls","controls":{}}')) : 'no run';
  const cvis = await ev(`['ctl-set','ctl-sw-set','ctl-lever-set','ctl-out','ctl-card','flight-set','ts-card','blades-set','M0-row','ctl-flight-note'].map(i => document.getElementById(i).hidden)`);
  check('controls_open_on_the_bare_run_and_match_native', cOpen && !ec && JSON.stringify(cvis) === '[false,false,false,false,false,false,true,true,false,false]', (ec || '') + JSON.stringify(cvis));
  // RUNG 113 (O28): the stage knob re-weighs the rotors and leaves the run alone; the seconds stand on the axis, in the table and
  // the note; with the shaft weights the rotors' own, the run is the native one at that ratio and the ratio knob is off.
  const natC = (op, want) => { const l = readFileSync(nativeTxt, 'utf8').split(/\r?\n/).filter(x => x.startsWith(`{"op":"${op}","controls"`)).map(x => x.split('\t'))
    .find(([q]) => { const c = JSON.parse(q).controls; return (c.cooling ?? 'off') === 'off' && (c.stages ?? 3) === want.stages && (c.weights ?? 'knob') === want.weights; });
    return l ? JSON.parse(l[1]) : null; };
  const ctlSet = (id, v, kind) => ev(`(e => { e.value = '${v}'; e.dispatchEvent(new Event('${kind}')); })(document.getElementById('${id}'))`);
  await waitFor(`window.sandbox.ctlRotors() !== null`, 10000);
  const w3 = await ev('window.sandbox.ctlRotors()');
  await ev(`window.__before = window.sandbox.last`);
  await ctlSet('ctl-stages', '5', 'input');
  const w5In = await waitFor(`window.sandbox.ctlRotors().shafts && window.sandbox.ctlRotors().shafts[0].turbine.length === 4`, 10000);
  await sleep(600);
  const w5 = await ev('window.sandbox.ctlRotors()'), n3 = natC('rotors', { stages: 3, weights: 'knob' }), n5 = natC('rotors', { stages: 5, weights: 'knob' });
  const seen = await ev(`[window.__before === window.sandbox.last, document.querySelectorAll('#ctl-chart .secs').length > 2, document.getElementById('ctl-clock').textContent.includes('with 4,'),
    / s\\)/.test(document.getElementById('ctl-table').textContent), document.getElementById('ctl-rho').disabled, !/NaN|undefined/.test(document.getElementById('ctl-card').textContent)]`);
  const eStage = n3 && n5 ? close(w3, n3) || close(w5, n5) : 'no native line';
  check('the_controls_stage_knob_weighs_the_rotors_and_leaves_the_run', w5In && !eStage && w3.clock === w5.clock && w5.rho < w3.rho && JSON.stringify(seen) === '[true,true,true,true,false,true]',
        (eStage || '') + JSON.stringify(seen));
  if (process.env.SANDBOX_SHOTS) { await shot('controls-seconds'); await shot('controls-seconds-phone', 390); }
  await ctlSet('ctl-stages', '3', 'input'); await ctlSet('ctl-weights', 'rotors', 'change');
  const ownIn = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && window.sandbox.last.controls.weights === 'rotors'`, 30000);
  const eOwnC = close(await ev('window.sandbox.last'), natC('controls', { stages: 3, weights: 'rotors' }));
  check('the_controls_shafts_run_at_their_own_weights', ownIn && !eOwnC && await ev(`document.getElementById('ctl-rho').disabled && /runs at its own weight/.test(document.getElementById('ctl-clock').textContent)`), eOwnC || '');
  await ctlSet('ctl-weights', 'knob', 'change');
  await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && !window.sandbox.last.controls.weights && window.sandbox.last.controls.rho === 1`, 30000);
  // A switch: the temperature limiter, through its checkbox, cuts the fuel and holds the redline.
  await ev(`(() => { const c = document.getElementById('ctl-redline_on'); c.checked = true; c.dispatchEvent(new Event('change')); })()`);
  const capped = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && window.sandbox.last.controls.redline_on === 1`, 30000);
  const rl = await ev(`[Math.max(...window.sandbox.last.Tt4), window.sandbox.last.holder.filter(h => h === 'redline').length, document.querySelectorAll('#ctl-chart .hold-redline').length, document.getElementById('v-cpk').textContent]`);
  check('the_temperature_limiter_switch_holds_the_redline', capped && Math.abs(rl[0] - 1480) < 1e-6 && rl[1] > 10 && rl[2] === rl[1] && /^1,480/.test(rl[3]), JSON.stringify(rl));
  // Pin & compare: pin the limited run, switch it off, and the pinned column and line appear.
  await ev(`document.getElementById('pin').click()`);
  await ev(`window.sandbox.controls({redline_on: 0})`);
  const pc = await ev(`[document.getElementById('ctl-pin-head').textContent, document.querySelectorAll('#ctl-chart .tpin').length, document.getElementById('d-cpk').textContent]`);
  check('pin_and_compare_overlays_the_pinned_run', pc[0] === 'Pinned run' && pc[1] === 1 && /^\+/.test(pc[2]), JSON.stringify(pc));
  // A combination the model refuses, in words: a release lag with nothing to lag.
  const rf = await ev(`window.sandbox.controls({release_on: 1}).then(r => r.state)`);
  const rfText = await ev(`[document.getElementById('bad-title').textContent, document.getElementById('bad-plain').textContent]`);
  check('a_refused_combination_says_why', rf === 'does-not-run' && /does not start/.test(rfText[0]) && /switch one of them on/.test(rfText[1]), JSON.stringify([rf, rfText]));
  // An early stop: the floor above where the stator-scheduled LP compressor runs starves the engine.
  const fs = await ev(`window.sandbox.controls({release_on: 0, floor_on: 1, lever: 'stator'}).then(r => r.run)`);
  const fsText = await ev(`document.getElementById('ctl-stops').textContent`);
  check('an_early_stop_shows_its_points_and_says_why', fs && fs.stop && fs.stop.kind === 'floor_unreachable' && fs.s.length < fs.expected_points
        && /stall floor could no longer be held/.test(fsText) && /cut to .* % of the schedule/.test(fsText) && /Model message/.test(fsText)
        && !(await ev(`document.getElementById('bad').classList.contains('show')`)), JSON.stringify([fs && fs.stop, fsText.slice(0, 200)]));
  if (process.env.SANDBOX_SHOTS) { await ev(`document.getElementById('ctlq-phi_lp').click()`); await shot('controls-stopped'); await ev(`document.getElementById('ctlq-Tt4').click()`); }
  // ...the incidence floor moves with the stators and lets the same run complete.
  const inc = await ev(`window.sandbox.controls({floor_ref: 'incidence'}).then(r => r.run)`);
  check('the_incidence_floor_lets_the_run_complete', inc && !inc.stop && inc.s.length === inc.expected_points, JSON.stringify(inc && inc.stop));
  // A knob moved during a run stops it (its worker is killed), and the new run finishes.
  const ck0 = await ev('window.sandbox.kills');
  const ctlGoing = await startThenMove(`window.sandbox.controls({lever: 'none', floor_ref: 'phi', floor_on: 1, redline_on: 1, accel_on: 1, settle: 8})`,
    `window.sandbox.ctlState === 'running'`, 'ctl-ramp', '0.3');
  const cfin = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && window.sandbox.last.controls.ramp === 0.3`, 60000);
  check('a_knob_move_stops_a_running_controls_run_and_the_new_one_finishes', ctlGoing && cfin && (await ev('window.sandbox.kills')) > ck0,
        `going ${ctlGoing}, finished ${cfin}, kills ${ck0} -> ${await ev('window.sandbox.kills')}`);
  // Rung 86: BOTH levers beside a fuel limiter, refused as open physics until then. A flow-coefficient
  // floor at 0.759 starves the stators-alone run; with the bleed beside them it runs to the end.
  const both = await ev(`window.sandbox.controls({lever: 'both', floor_on: 1, floor_ref: 'phi', floor_phi: 0.759,
                         redline_on: 0, accel_on: 0, ramp: 0.5, settle: 2}).then(r => r.run)`);
  const bothVis = await ev(`['ctl-stator-box','ctl-bleed-box','ctl-ref-row'].map(i => document.getElementById(i).hidden)`);
  check('both_levers_run_together_and_show_both_sets_of_knobs', both && !both.stop && both.s.length === both.expected_points
        && JSON.stringify(bothVis) === '[false,false,false]', JSON.stringify([both && both.stop, bothVis]));
  if (process.env.SANDBOX_SHOTS) { await ev(`document.getElementById('ctlq-lever').click()`); await shot('controls-both'); await ev(`document.getElementById('ctlq-Tt4').click()`); }
  // ...and the stators alone under a floor above the starting point: the run stops at once and says so.
  const z = await ev(`window.sandbox.controls({lever: 'stator', floor_phi: 0.825}).then(r => r.run)`);
  const zText = await ev(`document.getElementById('ctl-stops').textContent`);
  check('a_run_starved_at_once_is_a_result', z && z.stop && z.s.length < 3 && zText.length > 0
        && !(await ev(`document.getElementById('bad').classList.contains('show')`)), JSON.stringify([z && z.stop, z && z.s.length, zText.slice(0, 160)]));
  if (process.env.SANDBOX_SHOTS) { await shot('controls-starved'); }
  // Rung 87: the CONTROLLED valve, through its own buttons. Beside the stators, watching blade incidence, it
  // opens on its own and holds a target that moves with them (drawn on the LP flow-coefficient chart); beside
  // a stall floor watching the flow coefficient the run starves, and matched to an incidence floor it runs on.
  await ev(`window.sandbox.controls({lever: 'both', floor_on: 0, floor_phi: 0.78}).then(r => r.run)`);
  await ev(`document.getElementById('ctl-bmode-valve').click()`);
  const vOn = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && window.sandbox.last.controls.bleed_mode === 'valve'`, 30000);
  await ev(`document.getElementById('ctl-vref-inc').click()`);
  const vInc = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && window.sandbox.last.controls.valve_ref === 'incidence'`, 30000);
  const vr = await ev(`(() => { const r = window.sandbox.last; return [Math.max(...r.bleed), Math.min(...r.valve), r.controls.valve_phi, r.stop === null]; })()`);
  const vVis = await ev(`['ctl-valve-box','ctl-bsched-box'].map(i => document.getElementById(i).hidden)`);
  await ev(`document.getElementById('ctlq-phi_lp').click()`);
  const vLine = await ev(`document.querySelectorAll('#ctl-chart .valvel').length`);
  check('the_controlled_valve_opens_on_its_own_and_its_incidence_target_moves', vOn && vInc && vr[0] > 0 && vr[1] < vr[2] && vr[3]
        && JSON.stringify(vVis) === '[false,true]' && vLine > 0, JSON.stringify([vOn, vInc, vr, vVis, vLine]));
  if (process.env.SANDBOX_SHOTS) { await shot('controls-valve'); }
  const mm = await ev(`window.sandbox.controls({floor_on: 1, floor_ref: 'phi'}).then(r => r.run)`);
  const mt = await ev(`window.sandbox.controls({floor_ref: 'incidence', floor_phi: 0.77}).then(r => r.run)`);
  check('a_valve_and_a_floor_watching_different_things_starve_the_run', mm && mm.stop && mm.stop.kind === 'floor_unreachable'
        && mt && !mt.stop && mt.s.length === mt.expected_points, JSON.stringify([mm && mm.stop, mt && mt.stop]));
  // Rung 88: the SLOW valve, through its own button — rung 65's march (route 'valve_lag'), its time-constant knob
  // shown, the opening drawn at its recorded position, its widest opening reached LATER than the instant valve's.
  const inst = await ev(`window.sandbox.controls({floor_on: 0}).then(r => r.run)`);
  await ev(`document.getElementById('ctl-vspd-slow').click()`);
  const vSlow = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && window.sandbox.last.controls.valve_speed === 'slow'`, 30000);
  const slv = await ev(`(() => { const r = window.sandbox.last; return [r.route, r.stop === null, r.s.length === r.expected_points,
                        r.bleed.indexOf(Math.max(...r.bleed))]; })()`);
  const tauVis = await ev(`document.getElementById('ctl-vtau-box').hidden`);
  const instPeakAt = inst ? inst.bleed.indexOf(Math.max(...inst.bleed)) : NaN;
  check('the_slow_valve_runs_on_its_own_march_and_lags_the_instant_one', vSlow && slv[0] === 'valve_lag' && slv[1] && slv[2]
        && !tauVis && slv[3] > instPeakAt, JSON.stringify([vSlow, slv, tauVis, instPeakAt]));
  if (process.env.SANDBOX_SHOTS) { await ev(`document.getElementById('ctlq-lever').click()`); await shot('controls-slow-valve'); }
  // Rung 89: the slow valve CLOSING at its own speed, through its own button — the same march (route 'valve_lag'), its
  // knob shown, and a slower close (0.2 against the 0.05 opening) holding bleed to a LATER point than the symmetric valve.
  const lastOpen = `(() => { const b = window.sandbox.last.bleed; let j = -1; b.forEach((x, i) => { if (x > 1e-6) j = i; }); return j; })()`;
  const symLast = await ev(lastOpen);
  await ev(`document.getElementById('ctl-vcls-own').click()`);
  const vOwn = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && window.sandbox.last.controls.valve_close === 'own'`, 30000);
  const own = await ev(`(() => { const r = window.sandbox.last; return [r.route, r.stop === null, r.s.length === r.expected_points]; })()`);
  const ownLast = await ev(lastOpen);
  const tcVis = await ev(`document.getElementById('ctl-vtc-box').hidden`);
  check('the_slow_valve_closes_at_its_own_speed_and_holds_its_bleed_longer', vOwn && own[0] === 'valve_lag' && own[1] && own[2]
        && !tcVis && ownLast > symLast, JSON.stringify([vOwn, own, tcVis, symLast, ownLast]));
  if (process.env.SANDBOX_SHOTS) { await ev(`document.getElementById('ctlq-lever').click()`); await shot('controls-asym-valve'); }
  // Rung 90: the aircraft's customer bleed, through its own buttons — its knob shown, its share read back at the
  // start, and beside the instant flow-coefficient valve the valve bleeding MORE with it, and more again for a fixed
  // amount (the scored B3/B5, on this view's engine).
  await ev(`window.sandbox.controls({lever: 'bleed', bleed_mode: 'valve', valve_ref: 'phi', valve_speed: 'instant',
            valve_close: 'same', floor_on: 0, customer: 'off'}).then(r => r.run)`);
  const sumB = `window.sandbox.last.bleed.reduce((a, x) => a + (x || 0), 0)`;
  const offSum = await ev(sumB);
  await ev(`document.getElementById('ctl-cust-share').click()`);
  const cShare = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && window.sandbox.last.controls.customer === 'share'`, 30000);
  const shareSum = await ev(sumB);
  const cs = await ev(`[window.sandbox.last.start.customer_share, window.sandbox.last.stop === null,
                        document.getElementById('ctl-cshare-box').hidden, document.getElementById('ctl-camount-box').hidden]`);
  await ev(`document.getElementById('ctl-cust-amount').click()`);
  const cAmt = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && window.sandbox.last.controls.customer === 'amount'`, 30000);
  const amtSum = await ev(sumB);
  check('the_customer_bleed_makes_the_lp_valve_bleed_more', cShare && cAmt && cs[0] === 0.05 && cs[1] && !cs[2] && cs[3]
        && shareSum > offSum && amtSum > shareSum, JSON.stringify([cShare, cAmt, cs, offSum, shareSum, amtSum]));
  if (process.env.SANDBOX_SHOTS) { await ev(`document.getElementById('ctlq-lever').click()`); await shot('controls-customer'); }
  // Rung 112: the opening run with the cooling air re-set, natively (its request differs from the defaults in that key only).
  const ctlCooled = readFileSync(nativeTxt, 'utf8').split(/\r?\n/).filter(l => l.startsWith('{"op":"controls"') && l.includes('"cooling":"reset"'))
    .map(l => l.split('\t')).map(([q, r]) => ({ controls: JSON.parse(q).controls, reply: JSON.parse(r) }))[0];
  // Rung 91: turbine cooling through its own knob — typed into the vane box, its note shown, read back on the run,
  // and beside the instant valve the valve bleeding MORE than with no cooling (the scored B3, on this view's engine).
  await ev(`window.sandbox.controls({customer: 'off', cool_vane: 0, cool_blade: 0}).then(r => r.run)`);
  const noCool = await ev(sumB);
  await ev(`(() => { const e = document.getElementById('ctl-cool_vane'); e.value = '0.05';
            e.dispatchEvent(new Event('input', {bubbles: true})); })()`);
  const cVane = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && window.sandbox.last.controls.cool_vane === 0.05`, 30000);
  const vaneSum = await ev(sumB);
  const cn = await ev(`[document.getElementById('ctl-cool-note').hidden, window.sandbox.last.stop === null]`);
  check('turbine_cooling_makes_the_lp_valve_bleed_more', cVane && !cn[0] && cn[1] && vaneSum > noCool,
        JSON.stringify([cVane, cn, noCool, vaneSum]));
  if (process.env.SANDBOX_SHOTS) { await ev(`document.getElementById('ctlq-lever').click()`); await shot('controls-cooling'); }
  await ev(`window.sandbox.controls({cool_vane: 0, cool_blade: 0}).then(r => r.run)`);
  // Rung 92: the generator through its own buttons — its knobs and note shown, its share of the HP turbine's work
  // read back at the start, and beside the instant valve the valve bleeding MORE with the HP-shaft load and less with
  // the same power on the LP shaft (the scored B3/B4, on this view's engine).
  await ev(`document.getElementById('ctl-gen-hp').click()`);
  const gHp = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && window.sandbox.last.controls.generator === 'hp'`, 30000);
  const hpSum = await ev(sumB);
  const gn = await ev(`[document.getElementById('ctl-gen-note').hidden, document.getElementById('ctl-gen-box').hidden,
                        document.getElementById('ctl-gpower-box').hidden, window.sandbox.last.start.generator_share_hp,
                        window.sandbox.last.stop === null]`);
  await ev(`document.getElementById('ctl-gen-lp').click()`);
  const gLp = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && window.sandbox.last.controls.generator === 'lp'`, 30000);
  const lpSum = await ev(sumB);
  check('the_hp_generator_makes_the_lp_valve_bleed_more_than_the_lp_one', gHp && gLp && !gn[0] && !gn[1] && !gn[2]
        && gn[3] > 0.02 && gn[4] && hpSum > noCool && lpSum < hpSum, JSON.stringify([gHp, gLp, gn, noCool, hpSum, lpSum]));
  if (process.env.SANDBOX_SHOTS) { await ev(`document.getElementById('ctlq-lever').click()`); await shot('controls-generator'); }
  await ev(`window.sandbox.controls({generator: 'off'}).then(r => r.run)`);
  // Rung 93: the metal readout, switched on through its own box beside 5 % vane and 3 % blade air -- its knobs and the
  // chart's metal button shown, both metals read at every point with both limits drawn, the slam's peak above the end's
  // steady metal (the overshoot reaches the metal), and the run itself unmoved (the same Tt4 column as without it).
  const mOff = await ev(`window.sandbox.controls({cool_vane: 0.05, cool_blade: 0.03, metal_on: 0, redline_on: 0}).then(r => r.run.Tt4)`);
  await ev(`(() => { const e = document.getElementById('ctl-metal_on'); e.checked = true; e.dispatchEvent(new Event('change', {bubbles: true})); })()`);
  const mOn = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && window.sandbox.last.controls.metal_on === 1`, 30000);
  const mr = await ev(`(() => { const r = window.sandbox.last; return [document.getElementById('ctl-metal-box').hidden,
      document.getElementById('ctlq-metal').hidden, r.metal_limit && r.metal_limit.vane, r.metal_vane.every(v => typeof v === 'number'),
      Math.max(...r.metal_vane), r.end.metal_vane, JSON.stringify(r.Tt4)]; })()`);
  await ev(`document.getElementById('ctlq-metal').click()`);
  const mDrawn = await ev(`[document.querySelectorAll('#ctl-chart .rline').length, document.querySelectorAll('#ctl-chart .redline').length]`);
  check('the_metal_readout_reads_both_metals_and_leaves_the_run_alone', mOn && !mr[0] && !mr[1] && mr[2] > 1200 && mr[3]
        && mr[4] > mr[5] && mr[6] === JSON.stringify(mOff) && mDrawn[0] >= 1 && mDrawn[1] === 2, JSON.stringify([mOn, mr.slice(0, 6), mDrawn]));
  if (process.env.SANDBOX_SHOTS) await shot('controls-metal');
  await ev(`window.sandbox.controls({metal_on: 0, cool_vane: 0, cool_blade: 0}).then(r => r.run)`);
  // Rung 112 (D16): the cooling air charged, through its own dropdown -- re-set, the run matches native, the metal sits at its
  // limit, your two shares are greyed and the metal cap goes; fixed, the air is one number and the metal passes its limit.
  await ev(`window.sandbox.controls(Object.assign({}, ${JSON.stringify(ctlCooled.controls)}, {cooling: 'off', hold_cap: 1})).then(r => r.run)`);
  const pickCool = m => ev(`(e => { e.value = '${m}'; e.dispatchEvent(new Event('change')); })(document.getElementById('ctl-cooling'))`);
  await pickCool('reset');
  const paidR = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.cooling && window.sandbox.last.cooling.shares === 'reset'`, 30000);
  const paidGap = close(await ev('window.sandbox.last'), ctlCooled.reply);
  await ev(`document.getElementById('ctlq-air').click()`);
  const paid = await ev(`(() => { const r = window.sandbox.last, $ = i => document.getElementById(i); return [$('ctl-cool_vane').disabled,
      $('ctl-hold_cap').disabled && !$('ctl-hold_cap').checked, $('ctl-share-note').hidden, Math.max(...r.metal_vane) - r.metal_limit.vane < 1e-6,
      document.querySelectorAll('#ctl-chart .rline').length > 0 && !$('ctl-chart').innerHTML.includes('NaN'), /charged, re-set/.test($('ctl-table').textContent)]; })()`);
  if (process.env.SANDBOX_SHOTS) { await shot('controls-charged'); await shot('controls-charged-phone', 390); }
  check('the_controls_engine_pays_for_its_cooling_air', paidR && !paidGap && JSON.stringify(paid) === '[true,true,false,true,true,true]', JSON.stringify([paidR, paidGap, paid]));
  await pickCool('fixed');
  const heldR = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.cooling && window.sandbox.last.cooling.shares === 'fixed'`, 30000);
  const heldAir = await ev(`(() => { const r = window.sandbox.last; return [new Set(r.cooling.vane).size, Math.max(...r.metal_vane) > r.metal_limit.vane + 1,
      document.getElementById('ctl-hold_cap').disabled]; })()`);
  await pickCool('off');
  const freed = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && !window.sandbox.last.cooling`, 30000);
  check('held_cooling_air_overheats_the_metal_and_the_switch_goes_off', heldR && JSON.stringify(heldAir) === '[1,true,false]' && freed
        && await ev(`document.getElementById('ctlq-air').hidden && !document.getElementById('ctl-cool_vane').disabled`), JSON.stringify([heldR, heldAir, freed]));
  // Rung 94: with the HP generator on, press "Holds thrust" -- both ends run hotter than their throttles and meet the
  // unloaded engine's thrust; the note shows; the table names the set and actual burner temperatures.
  await ev(`window.sandbox.controls({generator: 'hp', hold: 'tt4'}).then(r => r.run)`);
  await ev(`document.getElementById('ctl-hold-thrust').click()`);
  const hOn = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && window.sandbox.last.controls.hold === 'thrust'`, 30000);
  const hr = await ev(`(() => { const r = window.sandbox.last; return [r.start.Tt4, r.start.hold_set, r.end.Tt4, r.end.hold_set,
      Math.abs(r.start.thrust / r.start.hold_target - 1), document.getElementById('ctl-hold-note').hidden,
      [...document.getElementById('ctl-table').tBodies[0].rows].some(t => /→/.test(t.cells[1].textContent))]; })()`);
  // (meets it to the search's 0.01 K: a held quantity moves <= ~2e-5 over that -- sandbox plan § 43)
  check('holding_thrust_runs_the_ends_hotter_and_meets_the_unloaded_thrust', hOn && hr[0] > hr[1] && hr[2] > hr[3] && hr[4] < 1e-4
        && hr[5] === false && hr[6], JSON.stringify([hOn, hr]));
  if (process.env.SANDBOX_SHOTS) await shot('controls-hold');
  await ev(`window.sandbox.controls({generator: 'off', hold: 'tt4'}).then(r => r.run)`);
  // Rung 95: hold thrust, then switch on "Govern during the move" through its own checkbox -- the governed route, the
  // thrust ON the throttle's straight line wherever no limiter cuts, a hotter peak than the open-loop run, the demand
  // drawn on the thrust chart with the clamp legend, and the table's governor row.
  const openPeak = await ev(`window.sandbox.controls({hold: 'thrust', govern: 0}).then(r => Math.max(...r.run.Tt4))`);
  await ev(`(() => { const e = document.getElementById('ctl-govern'); e.checked = true; e.dispatchEvent(new Event('change', {bubbles: true})); })()`);
  const gOn = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && window.sandbox.last.controls.govern === 1`, 30000);
  await ev(`document.getElementById('ctlq-thrust').click()`);
  const gr = await ev(`(() => { const r = window.sandbox.last; return [r.route, Math.max(...r.Tt4),
      Math.max(...r.thrust.map((t, i) => r.holder[i] === 'none' ? Math.abs(t / r.demand[i] - 1) : 0)),
      document.getElementById('ctl-gov-box').hidden, document.getElementById('ctl-clamp-legend').hidden,
      document.querySelectorAll('#ctl-chart .demand').length,
      [...document.getElementById('ctl-table').tBodies[0].rows].some(t => /holds thrust/.test(t.cells[1].textContent))]; })()`);
  check('governing_thrust_holds_the_throttles_line_and_runs_hotter', gOn && gr[0] === 'governor' && gr[1] > openPeak + 100
        && gr[2] < 1e-9 && gr[3] === false && gr[4] === false && gr[5] === 1 && gr[6], JSON.stringify([gOn, openPeak, gr]));
  if (process.env.SANDBOX_SHOTS) {
    // The settings panel scrolls inside itself, so a full-page shot shows only its top: un-clip it for this shot.
    const unclip = on => `(() => { const e = document.getElementById('ctl-govern'); let p = e.parentElement;
      while (p && getComputedStyle(p).overflowY === 'visible') p = p.parentElement; if (!p) return null;
      for (const [k, v] of [['maxHeight', 'none'], ['overflow', 'visible'], ['position', 'static']]) p.style[k] = ${on} ? v : '';
      return p.className; })()`;
    await ev(unclip(true)); await shot('controls-governor'); await ev(unclip(false));
  }
  // Rung 96: still governing thrust, read it from the pressure ratio through its own button -- the run reads 'epr', the
  // engine gives more thrust than the control believes all through the move, the believed line is drawn on the thrust
  // chart, and the table's governor row names the reading.
  await ev(`document.getElementById('ctl-by-epr').click()`);
  const iOn = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && window.sandbox.last.controls.thrust_by === 'epr'`, 30000);
  const ir = await ev(`(() => { const r = window.sandbox.last; return [r.route, r.reading,
      r.thrust.slice(1, 26).every((t, i) => t > r.thrust_inferred[i + 1]),
      document.getElementById('ctl-by-row').hidden, document.querySelectorAll('#ctl-chart .believed').length,
      [...document.getElementById('ctl-table').tBodies[0].rows].some(t => /read from the pressure ratio/.test(t.cells[1].textContent))]; })()`);
  check('reading_thrust_from_the_pressure_ratio_draws_what_the_control_believes', iOn && ir[0] === 'governor' && ir[1] === 'epr'
        && ir[2] && ir[3] === false && ir[4] === 1 && ir[5], JSON.stringify([iOn, ir]));
  if (process.env.SANDBOX_SHOTS) {
    const unclip = on => `(() => { const e = document.getElementById('ctl-govern'); let p = e.parentElement;
      while (p && getComputedStyle(p).overflowY === 'visible') p = p.parentElement; if (!p) return null;
      for (const [k, v] of [['maxHeight', 'none'], ['overflow', 'visible'], ['position', 'static']]) p.style[k] = ${on} ? v : '';
      return p.className; })()`;
    await ev(unclip(true)); await shot('controls-inferred'); await ev(unclip(false));
  }
  // Rung 106: govern HP speed by the proportional law at the page's default gain (20) with the temperature limiter on,
  // then tick its lag through its own checkbox -- the page nudges the gain to the lag's edge (10) and says so, the run
  // takes the lagged-governor route, and the lag's cut holds the fuel somewhere.
  await ev(`window.sandbox.controls({thrust_by: 'true', hold: 'speed', speed_law: 'prop', gov_gain: 20, redline_on: 1, gov_lag_on: 0, gov_lag_two: 0 /* rung 108's box unticked: the single lag */}).then(r => r.run)`);
  await ev(`(() => { const e = document.getElementById('ctl-gov_lag_on'); e.checked = true; e.dispatchEvent(new Event('change', {bubbles: true})); })()`);
  const lOn = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && window.sandbox.last.controls.gov_lag_on === 1`, 60000);
  const lr = await ev(`(() => { const r = window.sandbox.last, n = document.getElementById('ctl-lagnudge');
      return [r.route, r.controls.gov_gain, document.getElementById('ctl-gov_gain').value, n.hidden, /moved to 10/.test(n.textContent),
              r.holder.includes('lag'), r.ds, r.s.length === r.expected_points]; })()`);
  // plan § 47: the governed lag runs on the finer step, every point recorded
  check('the_lag_beside_the_governor_nudges_the_gain_and_runs_the_lagged_route', lOn && lr[0] === 'governor_lag' && lr[1] === 10
        && lr[2] === '10' && lr[3] === false && lr[4] && lr[5] && lr[6] === 0.005 && lr[7], JSON.stringify([lOn, lr]));
  // Rung 107 + plan § 45: govern thrust with the acceleration schedule at the page's default attack (0.02), then tick the
  // realistic release -- no knob moves (the cut may be that fast now), and the run takes the governed-release route on
  // the finer step: every point present, 0.005 τ apart, with the lag holding the fuel somewhere.
  await ev(`window.sandbox.controls({hold: 'thrust', speed_law: 'rate', gov_gain: 20, redline_on: 0, gov_lag_on: 0, accel_on: 1, release_on: 0, tau_att: 0.02, tau_rel: 0.1, gov_lag_two: 1}).then(r => r.run)`);
  await ev(`(() => { const e = document.getElementById('ctl-release_on'); e.checked = true; e.dispatchEvent(new Event('change', {bubbles: true})); })()`);
  const relOn = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && window.sandbox.last.controls.release_on === 1`, 60000);
  const relR = await ev(`(() => { const r = window.sandbox.last, n = document.getElementById('ctl-relnudge');
      return [r.route, r.controls.tau_att, document.getElementById('ctl-tau_att').value, n.hidden, r.ds,
              r.s.length === r.expected_points, Math.abs(r.s[1] - r.s[0] - 0.005) < 1e-12, r.holder.includes('lag')]; })()`);
  check('a_fast_cut_beside_the_governor_moves_no_knob_and_runs_the_governed_release_route_on_the_finer_step', relOn
        && relR[0] === 'governor_release' && relR[1] === 0.02 && relR[2] === '0.02' && relR[3] === true && relR[4] === 0.005
        && relR[5] && relR[6] && relR[7], JSON.stringify([relOn, relR]));
  if (process.env.SANDBOX_SHOTS) { await ev(`document.getElementById('ctlq-thrust').click()`); await shot('controls-fast-cut');
                                   await ev(`document.getElementById('ctlq-Tt4').click()`); }
  await ev(`window.sandbox.controls({accel_on: 0, release_on: 0, tau_att: 0.02, tau_rel: 0.1}).then(r => r.run)`);
  // Rung 108: govern thrust with the temperature limiter on and "…cuts fast, gives back slowly" ticked (the page's
  // default, the user's choice; restored above), then tick the limiter's lag (0.2) through its own checkbox -- the
  // new box shows ticked, the cut-in knob appears at 0.02, the lag knob is relabelled as the give-back time, and the run
  // takes the governed two-speed route on the finer step, every point present, the lag holding the fuel somewhere. Its
  // cost on the page (the user's condition for shipping) is printed against rung 106's at the same lag.
  await ev(`window.sandbox.controls({hold: 'thrust', speed_law: 'rate', gov_gain: 20, redline_on: 1, gov_lag_on: 0, gov_lag: 0.2, gov_lag_att: 0.02}).then(r => r.run)`);
  await ev(`(() => { const e = document.getElementById('ctl-gov_lag_on'); e.checked = true; e.dispatchEvent(new Event('change', {bubbles: true})); })()`);
  const twoOn = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && window.sandbox.last.controls.gov_lag_on === 1`, 120000);
  const twoR = await ev(`(() => { const r = window.sandbox.last;
      return [r.route, r.controls.gov_lag_att, document.getElementById('ctl-gov_lag_two').checked && document.getElementById('ctl-gov_lag_att').value,
              document.getElementById('ctl-gov_lag_two-box').hidden, /Giving back/.test(document.getElementById('ctl-gov_lag-lbl').textContent),
              r.ds, r.s.length === r.expected_points, Math.abs(r.s[1] - r.s[0] - 0.005) < 1e-12, r.holder.includes('lag')]; })()`);
  check('the_two_speed_limiter_beside_the_governor_runs_its_route_on_the_finer_step', twoOn && twoR[0] === 'governor_two_speed'
        && twoR[1] == null /* written to a reply only off its default */ && twoR[2] === '0.02' && twoR[3] === false && twoR[4] && twoR[5] === 0.005 && twoR[6] && twoR[7]
        && twoR[8], JSON.stringify([twoOn, twoR]));
  if (process.env.SANDBOX_SHOTS) await shot('controls-two-speed');
  {
    const timed = o => ev(`(async () => { const t = performance.now(); const r = await window.sandbox.controls(${o});
        return [r.run, Math.round(performance.now() - t)]; })()`);
    const rows = [];
    for (const [name, o] of [['governed 106', `{gov_lag_two: 0}`], ['governed two-speed', `{gov_lag_two: 1}`],
                             ['open 47', `{govern: 0, gov_lag_two: 0}`], ['open two-speed', `{govern: 0, gov_lag_two: 1}`]]) {
      const ms = [];
      for (let i = 0; i < 2; i++) ms.push((await timed(o))[1]);
      rows.push(`${name} ${ms.join('/')} ms`);
    }
    console.log(`  rung 108 page cost (thrust hold, redline, lag 0.2, cut-in 0.02; two runs each): ${rows.join('; ')}`);
  }
  await ev(`window.sandbox.controls({govern: 1, gov_lag_two: 1, gov_lag_att: 0.02, gov_lag_on: 0, gov_lag: 0.2, redline_on: 0}).then(r => r.run)`);
  await ev(`window.sandbox.controls({govern: 0, hold: 'tt4', thrust_by: 'true', speed_law: 'rate', gov_gain: 20, redline_on: 0, gov_lag_on: 0}).then(r => r.run)`);
  await ev(`document.getElementById('ctlq-Tt4').click()`);
  await ev(`window.sandbox.controls({lever: 'none', floor_on: 0, floor_phi: 0.75, floor_ref: 'phi', bleed_mode: 'schedule',
            valve_ref: 'phi', valve_speed: 'instant', valve_close: 'same', customer: 'off'}).then(r => r.run)`);
  // Plan § 27: the altitude knob. Pin the design-flight run, drag the shared Flight fieldset's altitude to 15 km -- it
  // sits under the engine's own fieldset, Mach too since § 29 -- and the run flies in thin air: the pressure is the standard
  // atmosphere's, the same move runs hotter than the pinned one, the table names the air, and the not-settled note says
  // why. Then type a pressure: the altitude follows it (the pressure altitude).
  await ev(`document.getElementById('unpin').click()`);
  await ev(`window.sandbox.controls({}).then(r => r.run)`);
  await ev(`document.getElementById('pin').click()`);
  const basePeak = Math.max(...nativeOf('{"op":"controls","controls":{}}').Tt4);
  await ev(`(() => { const a = document.getElementById('altitude'); a.value = '15000'; a.dispatchEvent(new Event('input', {bubbles: true})); })()`);
  const aOn = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && window.sandbox.last.controls.p0 < 13000`, 30000);
  const ar = await ev(`(() => { const r = window.sandbox.last, fs = document.getElementById('flight-set'); return [r.controls.p0,
      r.controls.T0, Math.max(...r.Tt4), r.density_ratio, fs.hidden, fs.previousElementSibling && fs.previousElementSibling.id,
      document.getElementById('M0-row').hidden, document.getElementById('ctl-flight-note').hidden,
      [...document.getElementById('ctl-table').tBodies[0].rows].some(t => /^15,000 m/.test(t.cells[1].textContent)),
      /as dense as at the design flight/.test(document.getElementById('ctl-stops').textContent),
      document.getElementById('ctl-pin-head').textContent, document.getElementById('d-cpk').textContent]; })()`);
  check('the_altitude_knob_flies_the_two_shaft_engine_in_thin_air', aOn && Math.abs(ar[0] - 12111.8) < 1 && ar[1] < 220
        && ar[2] > basePeak + 100 && ar[3] < 0.3 && ar[4] === false && ar[5] === 'ctl-set' && ar[6] === false && ar[7] === false
        && ar[8] && ar[9] && ar[10] === 'Pinned run' && /^\+/.test(ar[11]), JSON.stringify([aOn, basePeak, ar]));
  if (process.env.SANDBOX_SHOTS) { await shot('controls-altitude'); await shot('controls-altitude-phone', 390); }
  await ev(`(() => { const p = document.getElementById('p0'); p.value = '50000'; p.dispatchEvent(new Event('input', {bubbles: true})); })()`);
  const pOn = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && window.sandbox.last.controls.p0 === 50000`, 30000);
  const alt = await ev(`+document.getElementById('altitude').value`);
  check('a_typed_pressure_moves_the_altitude_to_its_pressure_altitude', pOn && Math.abs(alt - 5579) <= 1, JSON.stringify([pOn, alt]));
  // Plan § 29: the Mach knob flies it too. From the design flight's air, Mach 1.6: the engine takes in air rammed about
  // twice as dense, the air itself stays put, and the table names the Mach.
  await ev(`window.sandbox.controls({T0: 250, p0: 50000}).then(r => r.run)`);
  await ev(`(() => { const m = document.getElementById('M0'); m.value = '1.6'; m.dispatchEvent(new Event('input', {bubbles: true})); })()`);
  const machOn = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && window.sandbox.last.controls.M0 === 1.6`, 30000);
  const machR = await ev(`(() => { const r = window.sandbox.last; return [r.controls.M0, r.density_ratio, r.controls.p0, r.controls.T0,
      [...document.getElementById('ctl-table').tBodies[0].rows].some(t => /^Flight Mach/.test(t.cells[0].textContent) && /^1\\.60/.test(t.cells[1].textContent))]; })()`);
  check('the_mach_knob_flies_the_two_shaft_engine_faster', machOn && machR[0] === 1.6 && machR[1] > 1.5 && machR[2] === 50000 && machR[3] === 250 && machR[4],
        JSON.stringify([machOn, machR]));
  await ev(`window.sandbox.controls({M0: 0.85}).then(r => r.run)`);
  // Rung 98: governed on the pressure ratio at Mach 1.4, the control's tables made at the design flight (the default):
  // the run matches native, the tables row and both corrections show, the ends give less thrust than asked, and the
  // results table says where the tables were made. Then the tables made at this flight: nothing carried, the
  // corrections hidden. check_requests holds both runs; find the native answers by their settings.
  const r98Native = at => (() => { for (const l of readFileSync(nativeTxt, 'utf8').split(/\r?\n/)) {
    const [rq, out] = l.split('\t'); if (!out || !rq.startsWith('{"op":"controls"')) continue;
    const c = JSON.parse(rq).controls;
    if (c.M0 === 1.4 && c.thrust_by === 'epr' && c.govern === 1 && c.table_at === at && c.T0 === 250
        && (at === 'flight' || c.speed_corr === 'none')) return JSON.parse(out);
  } })();
  // (Pinned to no speed correction: rung 99 made the speed grid the default.)
  await ev(`window.sandbox.controls({govern: 1, hold: 'thrust', thrust_by: 'epr', M0: 1.4, speed_corr: 'none'}).then(r => r.run)`);
  const tOn = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && window.sandbox.last.controls.M0 === 1.4
      && window.sandbox.last.controls.thrust_by === 'epr' && window.sandbox.last.controls.speed_corr === 'none'`, 30000);
  const tNat = r98Native('design');
  const tc = tOn ? (tNat ? close(await ev('window.sandbox.last'), tNat) : 'no native answer') : 'no run';
  const tr = await ev(`(() => { const r = window.sandbox.last; return [r.tables.carried, r.start.hold_achieved < r.start.hold_target,
      r.end.hold_achieved < r.end.hold_target, document.getElementById('ctl-tables-row').hidden, document.getElementById('ctl-corr-box').hidden,
      [...document.getElementById('ctl-table').tBodies[0].rows].some(t => /^The control's tables/.test(t.cells[0].textContent)
        && /made at the design flight/.test(t.cells[1].textContent))]; })()`);
  check('tables_made_at_the_design_flight_fly_mach_1_4_short_of_the_asked_thrust', tOn && !tc && tr[0] === 1 && tr[1] && tr[2]
        && tr[3] === false && tr[4] === false && tr[5], (tc || '') + JSON.stringify(tr));
  if (process.env.SANDBOX_SHOTS) await shot('controls-tables');
  // (The speed setting back to the default first, so the run matches its native answer.)
  await ev(`window.sandbox.controls({speed_corr: 'grid'}).then(r => r.run)`);
  await ev(`document.getElementById('ctl-tat-flight').click()`);
  const fOn = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && window.sandbox.last.controls.table_at === 'flight'`, 30000);
  const fNat = r98Native('flight');
  const fc = fOn ? (fNat ? close(await ev('window.sandbox.last'), fNat) : 'no native answer') : 'no run';
  const tf = await ev(`[window.sandbox.last.tables.carried, document.getElementById('ctl-corr-box').hidden]`);
  check('tables_made_at_this_flight_carry_nothing', fOn && !fc && tf[0] === 0 && tf[1] === true, (fc || '') + JSON.stringify(tf));
  // Rung 99: the same flight on the speed grid (the default): the run matches native, the speed toggle shows, the
  // starting end now gives a little MORE thrust than asked (the nozzle's push bends the curve down there), and the
  // results table names the two tables blended. Then the thrust recomputed: the gap splits into the airflow guess and a
  // rest of nothing (the nozzle choked throughout).
  const r99Native = sc => (() => { for (const l of readFileSync(nativeTxt, 'utf8').split(/\r?\n/)) {
    const [rq, out] = l.split('\t'); if (!out || !rq.startsWith('{"op":"controls"')) continue;
    const c = JSON.parse(rq).controls;
    // Rung 100 pinned rung 99's moved requests to its reduce settings: the page runs the defaults, so skip those.
    if (c.M0 === 1.4 && c.thrust_by === 'epr' && c.govern === 1 && c.table_at === 'design' && c.T0 === 250 && c.speed_corr === sc
        && c.from === 1000 && !c.formula_choked && c.low_grid !== 0)
      return JSON.parse(out);
  } })();
  await ev(`window.sandbox.controls({table_at: 'design', speed_corr: 'grid'}).then(r => r.run)`);
  const s99gOn = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && window.sandbox.last.controls.speed_corr === 'grid'
      && window.sandbox.last.controls.table_at === 'design' && window.sandbox.last.controls.M0 === 1.4`, 30000);
  const s99gNat = r99Native('grid');
  const s99gc = s99gOn ? (s99gNat ? close(await ev('window.sandbox.last'), s99gNat) : 'no native answer') : 'no run';
  const s99gr = await ev(`(() => { const r = window.sandbox.last; return [r.tables.speed.slices.join(','), r.start.hold_achieved > r.start.hold_target,
      Math.abs(r.end.hold_achieved / r.end.hold_target - 1) < 0.01, document.getElementById('ctl-spd-grid').getAttribute('aria-pressed'),
      [...document.getElementById('ctl-table').tBodies[0].rows].some(t => /^The control's tables/.test(t.cells[0].textContent)
        && /Mach 1\\.2 and 1\\.6 tables blended/.test(t.cells[1].textContent))]; })()`);
  check('the_speed_grid_blends_the_mach_1_2_and_1_6_tables_and_misses_by_tenths', s99gOn && !s99gc && s99gr[0] === '1.2,1.6' && s99gr[1] && s99gr[2]
        && s99gr[3] === 'true' && s99gr[4], (s99gc || '') + JSON.stringify(s99gr));
  await ev(`document.getElementById('ctl-spd-formula').click()`);
  const s99xOn = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && window.sandbox.last.controls.speed_corr === 'formula'`, 30000);
  const s99xNat = r99Native('formula');
  const s99xc = s99xOn ? (s99xNat ? close(await ev('window.sandbox.last'), s99xNat) : 'no native answer') : 'no run';
  const s99xr = await ev(`(() => { const r = window.sandbox.last; return [r.tables.speed.split,
      [...document.getElementById('ctl-table').tBodies[0].rows].some(t => /^That gap's two parts/.test(t.cells[0].textContent)
        && /the rest\\s+nothing/.test(t.cells[1].textContent))]; })()`);
  check('the_thrust_recomputed_leaves_only_the_airflow_guess_while_choked', s99xOn && !s99xc && s99xr[0] === 'airflow_rest' && s99xr[1],
        (s99xc || '') + JSON.stringify(s99xr));
  if (process.env.SANDBOX_SHOTS) await shot('controls-speed');
  // Rung 100: below choke. The thrust recomputed from the pressure ratio at Mach 0.05 from 700 K: the run matches
  // native, its start is unchoked, and the gap's rest reads nothing -- the jet's push worked out from the reading,
  // choked or not. Then the fan speed: the results name the table rows its formula settles on.
  const r100Native = by => (() => { for (const l of readFileSync(nativeTxt, 'utf8').split(/\r?\n/)) {
    const [rq, out] = l.split('\t'); if (!out || !rq.startsWith('{"op":"controls"')) continue;
    const c = JSON.parse(rq).controls;
    if (c.M0 === 0.05 && c.from === 700 && c.thrust_by === by && c.govern === 1 && c.speed_corr === 'formula'
        && !c.formula_choked && c.T0 === 250) return JSON.parse(out);
  } })();
  await ev(`window.sandbox.controls({M0: 0.05, from: 700}).then(r => r.run)`);
  const u1On = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && window.sandbox.last.controls.M0 === 0.05
      && window.sandbox.last.controls.from === 700 && window.sandbox.last.controls.thrust_by === 'epr'`, 60000);
  const u1Nat = r100Native('epr');
  const u1c = u1On ? (u1Nat ? close(await ev('window.sandbox.last'), u1Nat) : 'no native answer') : 'no run';
  const u1r = await ev(`(() => { const r = window.sandbox.last; return [r.choked.filter(c => !c).length,
      [...document.getElementById('ctl-table').tBodies[0].rows].some(t => /^That gap's two parts/.test(t.cells[0].textContent)
        && /the rest\\s+nothing \\(the jet's push is worked out from the pressure ratio/.test(t.cells[1].textContent))]; })()`);
  check('below_choke_the_thrust_recomputed_reads_the_jets_push_exactly', u1On && !u1c && u1r[0] > 0 && u1r[1], (u1c || '') + JSON.stringify(u1r));
  await ev(`window.sandbox.controls({thrust_by: 'n1'}).then(r => r.run)`);
  const u2On = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && window.sandbox.last.controls.thrust_by === 'n1'
      && window.sandbox.last.controls.M0 === 0.05`, 60000);
  const u2Nat = r100Native('n1');
  const u2c = u2On ? (u2Nat ? close(await ev('window.sandbox.last'), u2Nat) : 'no native answer') : 'no run';
  const u2r = await ev(`(() => { const r = window.sandbox.last; return [(r.tables.speed.fan_rows || []).length,
      [...document.getElementById('ctl-table').tBodies[0].rows].some(t => /^The control's tables/.test(t.cells[0].textContent)
        && /settles on the table's engine at/.test(t.cells[1].textContent))]; })()`);
  check('below_choke_the_fan_speed_formula_names_the_table_rows_it_settles_on', u2On && !u2c && u2r[0] === 2 && u2r[1], (u2c || '') + JSON.stringify(u2r));
  // Rung 101: the formula's airflow from the exhaust sensor, at Mach 1.4 from 700 K. Its toggle shows under the
  // formula only; pressed, the run matches native, the gap's guess is the sensor's and is nothing (read off the number,
  // absolute: the belief is the true thrust at every point). Then the sensor slowed to one shaft time constant: the
  // run matches native, and the results say how far the probe fell behind the gas.
  const r101Native = lagged => (() => { for (const l of readFileSync(nativeTxt, 'utf8').split(/\r?\n/)) {
    const [rq, out] = l.split('\t'); if (!out || !rq.startsWith('{"op":"controls"')) continue;
    const c = JSON.parse(rq).controls;
    if (c.M0 === 1.4 && c.from === 700 && c.thrust_by === 'epr' && c.govern === 1 && c.speed_corr === 'formula'
        && c.airflow === 'exhaust' && c.customer === 'off' && (c.exhaust_lag === 1) === lagged
        && (!lagged || c.exhaust_tau === undefined)) return JSON.parse(out);
  } })();
  await ev(`window.sandbox.controls({M0: 1.4, thrust_by: 'epr'}).then(r => r.run)`);
  await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && window.sandbox.last.controls.M0 === 1.4
      && window.sandbox.last.controls.thrust_by === 'epr'`, 60000);
  const airVis = await ev(`[document.getElementById('ctl-air-box').hidden, document.getElementById('ctl-elag-box').hidden]`);
  await ev(`document.getElementById('ctl-air-exhaust').click()`);
  const x1On = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && window.sandbox.last.controls.airflow === 'exhaust'
      && window.sandbox.last.controls.M0 === 1.4`, 60000);
  const x1Nat = r101Native(false);
  const x1c = x1On ? (x1Nat ? close(await ev('window.sandbox.last'), x1Nat) : 'no native answer') : 'no run';
  const x1r = await ev(`(() => { const r = window.sandbox.last; return [r.tables.speed.airflow,
      Math.max(...r.gap_ram.map(v => v === null ? 0 : Math.abs(v))), document.getElementById('ctl-elag-box').hidden,
      [...document.getElementById('ctl-table').tBodies[0].rows].some(t => /^That gap's two parts/.test(t.cells[0].textContent)
        && /the exhaust sensor's guess of the air swallowed/.test(t.cells[1].textContent))]; })()`);
  check('the_exhaust_sensor_reads_the_air_swallowed_and_the_belief_is_the_true_thrust', x1On && !x1c && airVis[0] === false
        && airVis[1] === true && x1r[0] === 'exhaust' && x1r[1] <= 1e-9 && x1r[2] === false && x1r[3], (x1c || '') + JSON.stringify([airVis, x1r]));
  await ev(`document.getElementById('ctl-exhaust_lag').click()`);
  const x2On = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && window.sandbox.last.controls.exhaust_lag === 1`, 60000);
  const x2Nat = r101Native(true);
  const x2c = x2On ? (x2Nat ? close(await ev('window.sandbox.last'), x2Nat) : 'no native answer') : 'no run';
  const x2r = await ev(`(() => { const r = window.sandbox.last; return [(r.exhaust_sensor || []).length, document.getElementById('ctl-etau-box').hidden,
      [...document.getElementById('ctl-table').tBodies[0].rows].some(t => /^The exhaust sensor behind the gas/.test(t.cells[0].textContent)
        && +t.cells[1].textContent.replace(/,/g, '') > 0)]; })()`);
  check('a_slow_exhaust_sensor_falls_behind_the_gas_and_the_run_matches_native', x2On && !x2c && x2r[0] === 126 && x2r[1] === false && x2r[2],
        (x2c || '') + JSON.stringify(x2r));
  if (process.env.SANDBOX_SHOTS) await shot('controls-airflow');
  await ev(`window.sandbox.controls({govern: 0, hold: 'tt4', thrust_by: 'true', M0: 0.85, table_at: 'design', speed_corr: 'grid',
      airflow: 'table', exhaust_lag: 0}).then(r => r.run)`);
  // Rung 97: at sea level on a +40 K day the 700 K start has the nozzle unchoked. The run matches native, its unchoked
  // stretch is drawn thin and dashed under the full-width choked one, the legend says so, and the table counts it.
  // check_requests holds this run (rung 97's first entry); find its native answer by its settings, not its spelling.
  const warmNative = (() => { for (const l of readFileSync(nativeTxt, 'utf8').split(/\r?\n/)) {
    const [rq, out] = l.split('\t'); if (!out || !rq.startsWith('{"op":"controls"')) continue;
    const c = JSON.parse(rq).controls;
    if (c.from === 700 && Math.abs(c.T0 - 328.15) < 1e-9 && c.generator === 'off' && c.cool_vane === 0 && !c.govern) return JSON.parse(out);
  } })();
  await ev(`window.sandbox.controls({T0: 328.15, p0: 101325, from: 700}).then(r => r.run)`);
  const uOn = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && window.sandbox.last.controls.from === 700`, 30000);
  const uc = uOn ? (warmNative ? close(await ev('window.sandbox.last'), warmNative) : 'no native answer') : 'no run';
  const ur = await ev(`(() => { const r = window.sandbox.last; return [r.choked.filter(c => !c).length, r.start.choked,
      document.querySelectorAll('#ctl-chart path.unch').length, /nozzle unchoked/.test(document.getElementById('ctl-legend').textContent),
      [...document.getElementById('ctl-table').tBodies[0].rows].some(t => /^Nozzle unchoked/.test(t.cells[0].textContent)
        && /^9 of 126, starting end too$/.test(t.cells[1].textContent))]; })()`);
  check('an_unchoked_stretch_is_drawn_dashed_and_counted', uOn && !uc && ur[0] === 9 && ur[1] === 0 && ur[2] >= 1 && ur[3] && ur[4],
        (uc || '') + JSON.stringify(ur));
  if (process.env.SANDBOX_SHOTS) await shot('controls-unchoked');
  // Plan § 39: a start below idle (Mach 2.6 at the design altitude, 820 K) runs, and the page says so, with the model's
  // thrust per kg/s of inlet air; above idle (960 K) the note is gone.
  const shape0 = await ev('window.sandbox.last.controls.shape');
  const bi = await ev(`window.sandbox.controls({T0: 250, p0: 50000, M0: 2.6, from: 820, shape: 'flat-lp'}).then(r => r.run)`);
  const biNote = await ev(`[...document.querySelectorAll('#ctl-stops .idle-note')].map(n => n.textContent)`);
  const above = await ev(`window.sandbox.controls({from: 960}).then(r => [r.run.start.below_idle, document.querySelectorAll('#ctl-stops .idle-note').length])`);
  check('a_start_below_idle_runs_and_the_page_warns', bi && !bi.stop && bi.s.length === bi.expected_points && bi.start.below_idle < 0
        && biNote.length === 1 && /^The starting point gives more drag than thrust: [−-]?[0-9.,]+ N per kg\/s/.test(biNote[0])
        && above[0] == null && above[1] === 0, JSON.stringify([bi && bi.stop, bi && bi.start.below_idle, biNote, above]));
  if (process.env.SANDBOX_SHOTS) { await ev(`window.sandbox.controls({from: 820})`); await shot('controls-below-idle'); }
  await ev(`window.sandbox.controls({T0: 250, p0: 50000, M0: 0.85, from: 1000, shape: ${JSON.stringify(shape0)}}).then(r => r.run)`);
  if (process.env.SANDBOX_SHOTS) {
    await ev(`window.sandbox.controls({settle: 2, ramp: 0.5, lever: 'bleed'})`);
    await shot('controls-light'); await shot('controls-dark', 1280, true); await shot('controls-phone', 390);
    await ev(`document.getElementById('ctlq-fuel').click()`); await shot('controls-fuel');
    await ev(`document.getElementById('ctlq-Tt4').click()`);
  }
  await ev(`document.getElementById('unpin').click()`);

  // 16b-104. RUNG 104: the LP turbine's inlet-vane law, a select on each two-shaft view. On Controls, an unchoked slam
  // (sea level +40 K, Mach 0.85, from 700 K) under the default differs in the HP shaft from the same slam with the
  // select on "choked" (the old model) — the select reaches the engine, and the reply echoes the choice; then back.
  const tsel = await ev(`['ctl-turbine', 'bl-turbine', 'cl-turbine'].map(id => { const s = document.getElementById(id);
    return s ? [...s.options].map(o => o.value).join(',') : null; })`);
  const tEll = await ev(`window.sandbox.controls({T0: 328.15, p0: 101325, M0: 0.85, from: 700, shape: 'flow/press'})
    .then(r => r.run && r.run.nu_hp)`);
  await ev(`(() => { const s = document.getElementById('ctl-turbine'); s.value = 'pin'; s.dispatchEvent(new Event('change')); })()`);
  await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls.turbine === 'pin'`, 60000);
  const tPin = await ev(`window.sandbox.last.nu_hp`);
  await ev(`(() => { const s = document.getElementById('ctl-turbine'); s.value = 'ellipse'; s.dispatchEvent(new Event('change')); })()`);
  await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls.turbine === undefined`, 60000);
  const tBack = await ev(`window.sandbox.last.nu_hp`);
  check('the_turbine_vane_law_select_reaches_the_engine',
        tsel.every(x => x === 'ellipse,two,one,pin') && Array.isArray(tEll) && Array.isArray(tPin)
        && tEll.length === tPin.length && tEll.some((v, i) => v !== tPin[i]) && JSON.stringify(tBack) === JSON.stringify(tEll),
        JSON.stringify([tsel, tEll && tEll.slice(0, 3), tPin && tPin.slice(0, 3)]));
  await ev(`window.sandbox.controls({T0: 250, p0: 50000, M0: 0.85, from: 1000, shape: ${JSON.stringify(shape0)}})`);

  // 16b-ab. RUNG 102 (Part C): the afterburner lit at the ramp's end of the opening slam, the nozzle held — the native
  // reply of `check_ab_requests`' second request; its knobs, chart and row; "holds thrust" refused lit in words; "not
  // fitted" back on the opening run.
  await ev(`document.getElementById('reset').click()`);
  await waitFor(`window.sandbox.ctlState === 'done'`, 30000);
  await ev(`(() => { const s = document.getElementById('ctl-ab'); s.value = 'lit'; s.dispatchEvent(new Event('change')); })()`);
  const abOn = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.afterburner !== undefined`, 30000);
  const abNative = (() => { for (const l of readFileSync(nativeTxt, 'utf8').split(/\r?\n/)) {
    const [rq, out] = l.split('\t'); if (!out || !rq.startsWith('{"op":"controls"')) continue;
    const c = JSON.parse(rq).controls;
    if (c.ab === 'lit' && c.Tt7 === undefined && c.light_at === undefined && c.a8_ratio === undefined && !c.a8_match
        && !c.govern && !c.redline_on && c.lever === 'none') return JSON.parse(out);
  } })();
  const eab = abOn ? (abNative ? close(await ev('window.sandbox.last'), abNative) : 'no native answer') : 'no run';
  check('the_controls_afterburner_lit_matches_native', abOn && !eab, eab || '');
  await ev(`document.getElementById('ctlq-ab').click()`);
  const abVis = await ev(`[document.getElementById('ctl-ab-box').hidden, document.getElementById('ctl-ab-lit-box').hidden,
    document.getElementById('ctlq-ab').hidden, document.querySelectorAll('#ctl-chart .rline').length,
    [...document.getElementById('ctl-table').tBodies[0].rows].map(t => t.cells[0].textContent + ' = ' + t.cells[1].textContent)
      .find(t => /^Afterburner/.test(t)) || '']`);
  check('the_controls_afterburner_shows_its_knobs_chart_and_row', abVis[0] === false && abVis[1] === false && abVis[2] === false
        && abVis[3] >= 1 && /lit at 0\.500 τ; at the end its exit is 2,000 K, the nozzle throat ×1\.00 its dry size/.test(abVis[4]),
        JSON.stringify(abVis));
  if (process.env.SANDBOX_SHOTS) { await shot('controls-afterburner'); await shot('controls-afterburner-phone', 390); }
  await ev(`document.getElementById('ctlq-Tt4').click()`);
  await ev(`window.sandbox.controls({govern: 1, hold: 'thrust'}).then(r => r.state)`);
  const abThrust = await ev(`document.getElementById('bad-plain').textContent`);
  check('holding_thrust_with_the_afterburner_lit_is_refused_in_words', /cannot hold thrust with the main fuel/.test(abThrust),
        abThrust.slice(0, 200));
  await ev(`document.getElementById('reset').click()`);
  const backOn = await waitFor(`window.sandbox.ctlState === 'done' && window.sandbox.last.controls && window.sandbox.last.afterburner === undefined`, 30000);
  const eBack = backOn ? close(await ev('window.sandbox.last'), nativeOf('{"op":"controls","controls":{}}')) : 'no run';
  check('not_fitted_restores_the_opening_controls_run', backOn && !eBack, eBack || '');

  // 16c. THE BURNER (slice 5). The opening burner is the native `{"op":"burner","settings":{},"burner":{}}`
  // (the Design engine's defaults, read on the equilibrium gas); a burner result is the one with `ei_thermal`.
  await ev(`document.getElementById('mode-burner').click()`);
  const bOpen = await waitFor(`window.sandbox.view() === 'burner' && window.sandbox.bnState === 'done' && window.sandbox.bnLast && window.sandbox.bnLast.ei_thermal !== undefined`, 30000);
  const bn0 = await ev('window.sandbox.bnLast');
  const ebn = bn0 ? close(bn0, nativeOf('{"op":"burner","settings":{},"burner":{}}')) : 'no burner';
  const bnvis = await ev(`['bn-set','bn-quench-set','bn-out','bn-card','bn-bell-card','bn-path-card','bn-nozzle-card','cycle-set','bn-jet-card','out','ts-card','components-set'].map(i => document.getElementById(i).hidden)`);
  check('the_burner_opens_on_the_native_burner_and_shows_its_view', bOpen && !ebn && JSON.stringify(bnvis) === '[false,false,false,false,false,false,false,false,true,true,true,true]',
        (ebn || '') + JSON.stringify(bnvis));
  // The richness sweep streams onto the bell chart; the path and the nozzle readout are drawn.
  const bell = await waitFor(`window.sandbox.sweepState === 'done' && window.sandbox.sweepPoints().phi.length === 21`, 60000);
  const bnDrawn = await ev(`[document.querySelectorAll('#bn-bell .rline, #bn-bell .now').length, document.querySelectorAll('#bn-path .rline').length, document.getElementById('bn-nozzle').tBodies[0].rows.length, document.getElementById('v-bei').textContent]`);
  check('the_richness_sweep_streams_and_the_path_and_nozzle_are_drawn', bell && bnDrawn[0] === 2 && bnDrawn[1] === 1 && bnDrawn[2] === 7 && bnDrawn[3] !== '–', JSON.stringify(bnDrawn));
  if (process.env.SANDBOX_SHOTS) { await shot('burner-light'); await shot('burner-dark', 1280, true); await shot('burner-phone', 390); }
  // Jets with the β-PDF model AT its best jet (J 16 at the default spacing): the notch, matching native; then
  // the jet-strength sweep holds the notch with both neighbours above it.
  const notch = await ev(`window.sandbox.burner({quench: 'jets', closure: 'pdf', phi_p: 1.5, J: 16}).then(r => r.run)`);
  const enotch = notch ? close(notch, nativeOf('{"op":"burner","settings":{},"burner":{"phi_p":1.5,"quench":"jets","closure":"pdf","J":16}}')) : 'no run';
  const jsw = await waitFor(`window.sandbox.sweepState === 'done' && window.sandbox.sweepPoints().J.length === 15 && window.sandbox.sweepPoints().phi.length === 21`, 180000);
  const jpts = await ev('window.sandbox.sweepPoints().J');
  const at = jpts ? jpts.findIndex(p => p.x === 16) : -1;
  check('the_jet_sweep_holds_the_pdf_models_notch', !enotch && notch.ei_thermal < 1e-3 && jsw && at > 0 && jpts[at].ei < jpts[at - 1].ei && jpts[at].ei < jpts[at + 1].ei
        && !(await ev(`document.getElementById('bn-jet-card').hidden`)), (enotch || '') + ` at ${at} ${JSON.stringify(jpts && jpts.slice(Math.max(0, at - 1), at + 2))}`);
  if (process.env.SANDBOX_SHOTS) { await shot('burner-jets'); await shot('burner-jets-dark', 1280, true); }
  // The lean floor, refused in words before the model runs; and a model failure, in the burner's own words.
  const lean = await ev(`window.sandbox.burner({quench: 'instant', closure: 'none', phi_p: 0.3}).then(r => r.state)`);
  const leanText = await ev(`document.getElementById('bad-plain').textContent`);
  check('a_front_zone_leaner_than_the_burner_is_refused_in_words', lean === 'does-not-run' && /cannot be leaner than the burner as a whole/.test(leanText), JSON.stringify([lean, leanText]));
  const wide = await ev(`window.sandbox.burner({quench: 'jets', closure: 'pdf', phi_p: 1.5, J: 62, knobs: {k_g: 0.8, g_max: 0.8}}).then(r => r.state)`);
  const wideText = await ev(`[document.getElementById('bad-plain').textContent, document.getElementById('bad-raw').textContent]`);
  check('a_model_failure_in_the_burner_says_why', wide === 'does-not-run' && /spread is too wide/.test(wideText[0]) && /β-PDF shape/.test(wideText[1]), JSON.stringify([wide, wideText]));
  if (process.env.SANDBOX_SHOTS) await shot('burner-failed');
  // A slow (per-pocket) model: one point, computed; its sweeps wait for the button; a knob move while they
  // run stops them (the worker is killed) and the new point finishes.
  const pk = await ev(`window.sandbox.burner({closure: 'pocket', phi_p: 1.5, J: 25}).then(r => r.run)`);
  const waiting = await ev(`[document.getElementById('bn-sweep-row').hidden, window.sandbox.sweepState]`);
  check('a_per_pocket_point_runs_and_its_sweep_waits_for_the_button', pk && pk.state && pk.state.ei_no_pocket_quench > 0 && waiting[0] === false, JSON.stringify(waiting));
  const bk0 = await ev('window.sandbox.kills');
  const going = await startThenMove(`document.getElementById('bn-sweep').click()`,
    `window.sandbox.sweepState === 'running' && /point [1-9]/.test(document.getElementById('bn-sweep-progress').textContent)`, 'bn-tau', '2');
  const bnew = await waitFor(`window.sandbox.bnState === 'done' && window.sandbox.bnLast && window.sandbox.bnLast.burner.tau === 0.002 && window.sandbox.bnLast.burner.closure === 'pocket'`, 180000);
  check('a_knob_move_stops_a_slow_sweep_and_the_new_point_finishes', going && bnew && (await ev('window.sandbox.kills')) > bk0, `going ${going}, new ${bnew}, kills ${bk0} -> ${await ev('window.sandbox.kills')}`);
  // Pin & compare: pin the instant burner, make the front zone richer, and the pinned column and deltas appear.
  await ev(`window.sandbox.burner({closure: 'none', quench: 'instant', phi_p: 1.0, tau: 0.003})`);
  await ev(`document.getElementById('pin').click()`);
  await ev(`window.sandbox.burner({phi_p: 1.3})`);
  const bpc = await ev(`[document.getElementById('bn-pin-head').textContent, document.getElementById('d-bei').textContent]`);
  check('pin_and_compare_shows_the_burners_change', bpc[0] === 'Pinned' && /^[−+]/.test(bpc[1]), JSON.stringify(bpc));
  await ev(`document.getElementById('unpin').click()`);

  // 16d. COOL THE TURBINE (rung 93). The opening knob form and three sweep points match native; the view shows its
  // own cards; the sweep streams all 19 burner temperatures into the table and the chart.
  await ev(`document.getElementById('mode-cooling').click()`);
  const kOpen = await waitFor(`window.sandbox.view() === 'cooling' && window.sandbox.clState === 'done' && window.sandbox.last && window.sandbox.last.points && window.sandbox.last.points.length === 19`, 180000);
  const kl = await ev('window.sandbox.last');
  const ek = kl ? close(kl.knob, nativeOf('{"op":"cooling_knob","cooling":{}}')) : 'no knob';
  const ep = kl ? [[0, 1300], [9, 1750], [18, 2200]].map(([i, t]) => close(kl.points[i], nativeOf(`{"op":"cooling_point","cooling":{},"Tt4":${t}}`))).find(e => e) : 'no sweep';
  const kvis = await ev(`['cool-set','cool-knob-set','cool-out','cool-card','flight-set','ts-card','out','ctl-card'].map(i => document.getElementById(i).hidden)`);
  const kt = await ev(`[document.getElementById('v-clmax').textContent, document.getElementById('cool-table').tBodies[0].rows.length, document.querySelectorAll('#cool-chart path.rline').length]`);
  check('cool_the_turbine_opens_on_the_native_knob_and_sweep', kOpen && !ek && !ep && JSON.stringify(kvis) === '[false,false,false,false,true,true,true,true]'
        && kt[0] !== '–' && kt[1] === 19 && kt[2] === 1, (ek || '') + (ep || '') + JSON.stringify([kOpen, kvis, kt]));
  if (process.env.SANDBOX_SHOTS) {
    await shot('cooling-light'); await shot('cooling-dark', 1280, true); await shot('cooling-phone', 390);
    await ev(`document.getElementById('clq-st').click()`); await shot('cooling-thrust');
    await ev(`document.getElementById('clq-air').click()`);
  }
  // Pin & compare: pin the film sweep, switch to plain convection, and the hottest-burner tile shows its change.
  await ev(`document.getElementById('pin').click()`);
  await ev(`window.sandbox.cooling({tech: 'convection'})`);
  const kpc = await ev(`[document.getElementById('d-clmax').textContent, document.getElementById('cool-pin-legend').hidden]`);
  check('pin_and_compare_shows_the_coolings_change', /^[−+]/.test(kpc[0]) && kpc[1] === false, JSON.stringify(kpc));
  await ev(`document.getElementById('unpin').click()`);
  // Rung 112: the engine is charged for its air. The line names the design it is cut to; the switch gives rung 93's sizing, whose
  // hottest burner sits higher; both new knobs reach the model.
  const cut = await ev(`[document.getElementById('cl-sizing').value, document.getElementById('cl-design').textContent]`);
  check('the_cooling_view_names_the_design_it_is_cut_to', cut[0] === 'cooled' && /vane and .* blade air, the blades moving at \d+ m\/s/.test(cut[1]), JSON.stringify(cut));
  const t112 = await ev(`(async () => { const t = []; const s = document.getElementById('cl-sizing');
    for (const v of [{tech: 'film'}, {sizing: 'uncooled'}, {sizing: 'cooled', pre_swirl: 0}, {pre_swirl: 0.5, loading: 1}, {loading: 2}]) {
      const r = await window.sandbox.cooling(v); t.push(r.state === 'ran' ? r.knob.yours.Tt4 : r.state); }
    return [t, s.value]; })()`);
  check('the_sizing_the_loading_and_the_pre_swirl_reach_the_model', t112[0].every(v => typeof v === 'number') && t112[0][1] > t112[0][0]
        && t112[0][2] !== t112[0][0] && t112[0][3] !== t112[0][0] && t112[0][4] === t112[0][0] && t112[1] === 'cooled', JSON.stringify(t112));
  // The redesigned framing sweeps every point, and the shaft-speed button hides (a fresh design has no off-design speeds).
  const fr = await ev(`window.sandbox.cooling({framing: 'fresh', tech: 'film'}).then(r => [r.state, r.points.length, r.points.every(p => p.ok === 1), document.getElementById('clq-speed').hidden])`);
  check('the_redesigned_framing_sweeps', fr[0] === 'ran' && fr[1] === 19 && fr[2] && fr[3], JSON.stringify(fr));
  // A material year outside Gauntner's trend is refused in words.
  const yr = await ev(`window.sandbox.cooling({framing: 'fixed', year: 1900}).then(r => r.state)`);
  const yrText = await ev(`document.getElementById('bad-plain').textContent`);
  check('a_material_year_outside_the_trend_is_refused_in_words', yr === 'does-not-run' && /material year/.test(yrText), JSON.stringify([yr, yrText]));
  // A knob move while the sweep streams stops it (the worker is killed) and the new sweep finishes.
  await ev(`window.sandbox.cooling({year: 1985}).then(r => r.state)`);
  const kk0 = await ev('window.sandbox.kills');
  const kgoing = await startThenMove(`window.sandbox.cooling({tech: 'transpiration'})`,
    `window.sandbox.clState === 'running' && /of 19/.test(document.getElementById('cool-progress').textContent)`, 'cl-year', '1990');
  const knew = await waitFor(`window.sandbox.clState === 'done' && window.sandbox.last.knob && window.sandbox.last.knob.limit_vane > 1250 && window.sandbox.last.points.length === 19`, 180000);
  check('a_knob_move_stops_the_cooling_sweep_and_the_new_one_finishes', kgoing && knew && (await ev('window.sandbox.kills')) > kk0,
        `going ${kgoing}, new ${knew}, kills ${kk0} -> ${await ev('window.sandbox.kills')}`);
  await ev(`window.sandbox.cooling({tech: 'film', year: 1985}).then(r => r.state)`);

  // 17. Back to design: the design result is the opening one exactly -- the fly and blade sessions changed no design knob.
  await ev(`document.getElementById('mode-design').click()`);
  // A DESIGN result: it has a thrust and no shaft speed (a blade result has neither, so `nu === undefined`
  // alone would pass on the blade view's last result before the design run arrives).
  // (A Controls result has a thrust too -- a LIST -- so the design's station table is what identifies it.)
  const home = await waitFor(`window.sandbox.view() === 'design' && window.sandbox.state === 'ran' && window.sandbox.last.nu === undefined && Array.isArray(window.sandbox.last.stations)`, 20000);
  check('back_to_design_is_the_opening_design', home && JSON.stringify(await ev('window.sandbox.last')) === JSON.stringify(first), 'differs');

  // 17b. RUNG 102: light the afterburner on the opening design. The run is the native one (the first of
  // check_ab_requests), its tiles show, station 7 joins the table, and switching it off restores the opening run.
  const abState = await ev(`window.sandbox.set({afterburner: 1})`, 30000);
  const abRun = await ev('window.sandbox.last');
  // (check_ab_requests lists the gases in GasModel::ALL's order; the opening design's, equilibrium, is the first
  // lit request on that gas.)
  const nativeAb = JSON.parse(readFileSync(nativeTxt, 'utf8').split(/\r?\n/).find(l => l.startsWith('{"op":"run"')
    && l.split('\t')[0].includes('"afterburner":1') && l.split('\t')[0].includes('"gas":"equilibrium"')).split('\t')[1]);
  const eAb = abRun ? close(abRun, nativeAb) : 'no result';
  check('the_afterburner_lit_matches_native', abState === 'ran' && abRun.afterburner && !eAb, eAb || abState);
  const abShown = await ev(`[document.getElementById('ab-tiles').hidden, document.getElementById('ab-box').hidden,
    [...document.getElementById('stations').tBodies[0].rows].map(r => r.cells[0].textContent).join('|'),
    document.getElementById('d-ab-dry').textContent]`);
  check('the_afterburner_shows_its_tiles_knobs_and_station', abShown[0] === false && abShown[1] === false
        && /7 · afterburner exit/.test(abShown[2]) && /lit gives/.test(abShown[3]), JSON.stringify(abShown));
  await shot('design-afterburner');
  const tooHot = await ev(`window.sandbox.set({Tt7: 2600})`, 30000);
  const hotWords = await ev(`document.getElementById('bad-plain').textContent`);
  check('too_hot_an_afterburner_is_refused_in_words', tooHot === 'does-not-run' && /cannot reach 2600 K/.test(hotWords), JSON.stringify([tooHot, hotWords]));
  await ev(`window.sandbox.set({Tt7: 2000, afterburner: 0})`, 30000);
  check('switching_the_afterburner_off_restores_the_opening_design',
        JSON.stringify(await ev('window.sandbox.last')) === JSON.stringify(first), 'differs');

  // 17b-fan. RUNG 109: a fan of bypass ratio 6 on the opening design. The run is the native one (the first of
  // check_fan_requests on the opening gas); its knobs, tiles, chart and stations 13 and 19 show; the fan's efficiency
  // follows the compressor's switch; the afterburner beside it is refused in words; bypass 0 restores the opening run.
  const fanState = await ev(`window.sandbox.set({alpha: 6})`, 60000);
  const fanRun = await ev('window.sandbox.last');
  const nativeFan = JSON.parse(readFileSync(nativeTxt, 'utf8').split(/\r?\n/).find(l => l.startsWith('{"op":"run"')
    && l.split('\t')[0].includes('"alpha":6') && l.split('\t')[0].includes('"gas":"equilibrium"')).split('\t')[1]);
  const eFan = fanRun ? close(fanRun, nativeFan) : 'no result';
  check('the_turbofan_matches_native', fanState === 'ran' && fanRun.fan && !eFan, eFan || fanState);
  const fanShown = await ev(`[document.getElementById('fan-tiles').hidden, document.getElementById('fan-box').hidden,
    document.getElementById('fan-card').hidden,
    [...document.getElementById('stations').tBodies[0].rows].map(r => r.cells[0].textContent).join('|'),
    document.getElementById('d-fan-best').textContent, document.getElementById('fan-chart').innerHTML,
    document.getElementById('ts').innerHTML, document.getElementById('pi_f-note').textContent]`);
  check('the_turbofan_shows_its_knobs_tiles_chart_and_stations', fanShown[0] === false && fanShown[1] === false
        && fanShown[2] === false && /13 · fan exit/.test(fanShown[3]) && /19 · fan nozzle exit/.test(fanShown[3])
        && /less fuel per thrust/.test(fanShown[4]) && /class="fcur"/.test(fanShown[5]) && /class="fbest"/.test(fanShown[5])
        && /class="fanpath"/.test(fanShown[6]) && /^best for this bypass ratio/.test(fanShown[7]),
        JSON.stringify([fanShown[0], fanShown[1], fanShown[2], fanShown[3], fanShown[4], fanShown[7]]));
  // The airflow knob is the core's: with a bypass stream a line under it gives the whole engine's intake.
  const mdotNote = await ev(`[document.getElementById('mdot-note').textContent,
    parseFloat(document.getElementById('mdot').value)]`);
  const wantAll = Math.round(mdotNote[1] * 7);
  check('the_airflow_knob_says_it_is_the_cores', mdotNote[0] === `through the core; with the bypass air, ${wantAll} kg/s in all`,
        JSON.stringify(mdotNote));
  await shot('design-turbofan');
  if (process.env.SANDBOX_SHOTS) await shot('design-turbofan-phone', 390);
  await ev(`window.sandbox.set({compressor_eff: 'polytropic'})`, 60000);
  const fanPoly = await ev(`[document.getElementById('eta_f-row').hidden, document.getElementById('e_f-row').hidden]`);
  await ev(`window.sandbox.set({compressor_eff: 'isentropic'})`, 60000);
  check('the_fan_efficiency_follows_the_compressor_switch', fanPoly[0] === true && fanPoly[1] === false, JSON.stringify(fanPoly));
  const fanAb = await ev(`window.sandbox.set({afterburner: 1})`, 30000);
  const fanAbWords = await ev(`document.getElementById('bad-plain').textContent`);
  check('an_afterburner_on_a_turbofan_is_refused_in_words', fanAb === 'does-not-run' && /not modelled on a turbofan/.test(fanAbWords),
        JSON.stringify([fanAb, fanAbWords]));
  // RUNG 115: the same bypass air mixed into the core's gas. The run is the native one; its own tiles, stations, chart line
  // and T–s path show in place of the two nozzles'; a fan too weak to enter the mixer is refused in words, and the button
  // finds the fan at which the streams match; the afterburner now runs, behind the mixer; Fly it flies it (rung 116), its slam refused in words.
  const mixState = await ev(`window.sandbox.set({afterburner: 0, alpha: 2, pi_f: 2.25, mixed: 1})`, 60000);
  const mixRun = await ev('window.sandbox.last');
  const natMix = ab => JSON.parse(readFileSync(nativeTxt, 'utf8').split(/\r?\n/).filter(l => l.startsWith('{"op":"run"'))
    .map(l => l.split('\t')).find(([q]) => { const w = JSON.parse(q).settings; return w.mixed === 1 && w.alpha === 2 && w.pi_f === 2.25 && w.gas === 'equilibrium'
      && (w.cooling ?? 0) === 0 && (w.afterburner ?? 0) === ab; })[1]);
  const eMix = mixRun ? close(mixRun, natMix(0)) : 'no result';
  check('the_mixed_exhaust_matches_native', mixState === 'ran' && mixRun.mixer && !eMix, eMix || mixState);
  const mixShown = await ev(`[document.getElementById('mix-tiles').hidden, document.getElementById('fan-tiles').hidden,
    document.getElementById('mix-box').hidden, document.getElementById('pi_fn-row').hidden, document.getElementById('mixed-on').checked,
    [...document.getElementById('stations').tBodies[0].rows].map(r => r.cells[0].textContent).join('|'),
    document.getElementById('v-mix-save').textContent, document.getElementById('d-mix-best').textContent,
    document.getElementById('fan-chart').innerHTML, document.getElementById('ts').innerHTML]`);
  const saves = (1 - mixRun.mixer.best.tsfc / mixRun.mixer.separate_best.tsfc) * 100;
  check('the_mixed_exhaust_shows_its_knobs_tiles_chart_and_stations', mixShown[0] === false && mixShown[1] === true && mixShown[2] === false
        && mixShown[3] === true && mixShown[4] === true && /16 · bypass duct's end/.test(mixShown[5]) && /6A · mixed gas/.test(mixShown[5])
        && !/fan nozzle/.test(mixShown[5]) && Math.abs(parseFloat(mixShown[6]) - saves) < 0.01 && /the streams match at/.test(mixShown[7])
        && /class="fcur"/.test(mixShown[8]) && /class="fbest"/.test(mixShown[8]) && /class="fanpath"/.test(mixShown[9]) && />6A</.test(mixShown[9]),
        JSON.stringify([saves, ...mixShown.slice(0, 8)]));
  await shot('design-mixed'); if (process.env.SANDBOX_SHOTS) await shot('design-mixed-phone', 390);
  const weak = await ev(`window.sandbox.set({pi_f: 1.6})`, 30000), weakWords = await ev(`document.getElementById('bad-plain').textContent`);
  await ev(`document.getElementById('mix-fan').click()`);
  const matchedNow = await waitFor(`window.sandbox.state === 'ran' && window.sandbox.last && window.sandbox.last.settings.pi_f !== 1.6`, 30000);
  const matchedRun = await ev('window.sandbox.last');
  check('a_fan_too_weak_for_the_mixer_is_refused_and_the_button_matches_it', weak === 'does-not-run' && /drive it back up the duct/.test(weakWords)
        && matchedNow && Math.abs(matchedRun.mixer.pressure_ratio - 1) < 0.002, JSON.stringify([weak, weakWords, matchedRun?.mixer?.pressure_ratio]));
  const noteAt2 = await ev(`document.getElementById('mix-note').textContent`);
  await ev(`window.sandbox.set({alpha: 3})`, 30000);
  const noteAt3 = await ev(`document.getElementById('mix-note').textContent`);
  check('the_matching_buttons_words_leave_with_the_design_they_were_about', /^runs from/.test(noteAt2) && noteAt3 === '', JSON.stringify([noteAt2, noteAt3]));
  await ev(`window.sandbox.set({alpha: 2})`, 30000);
  // RUNG 116: into Fly it from a mixed design: it flies, at its own design point first; throttled back its tiles stand beside the
  // two-nozzle engine's; lit it runs; it is slammed (rung 117); and the Design view comes back as it was left.
  await ev(`window.sandbox.set({pi_f: 2.25})`, 60000);
  const mixBefore = await ev('JSON.stringify(window.sandbox.last)');
  await ev(`document.getElementById('mode-fly').click()`);
  await waitFor(`window.sandbox.view() === 'fly' && (window.sandbox.state === 'does-not-run' || window.sandbox.state === 'ran' && !!window.sandbox.last?.fly)`, 60000);
  const mixFlew = await ev(`[window.sandbox.state, window.sandbox.last]`), atHome = mixFlew[1]?.mixer;
  check('fly_it_flies_a_mixed_exhaust_at_its_design_point', mixFlew[0] === 'ran' && atHome && Math.abs(atHome.alpha / 2 - 1) < 1e-6
        && Math.abs(atHome.pressure_ratio / atHome.design.pressure_ratio - 1) < 1e-6, JSON.stringify([mixFlew[0], atHome && [atHome.alpha, atHome.pressure_ratio, atHome.design]]));
  await ev(`(() => { const n = document.getElementById('fly-Tt4'); n.value = 1250; n.dispatchEvent(new Event('input')); n.dispatchEvent(new Event('change')); })()`);
  await waitFor(`window.sandbox.state === 'ran' && window.sandbox.last?.fly?.Tt4 === 1250`, 60000);
  const mixBack = await ev(`(() => { const r = window.sandbox.last, q = id => document.getElementById(id); return [r.mixer.alpha, r.mixer.two_nozzles.alpha, r.tsfc / r.mixer.two_nozzles.tsfc,
    q('mixf-tiles').hidden, q('mix-tiles').hidden, q('v-mixf-a').textContent, q('v-mixf-f').textContent, q('d-mixf-sm').textContent,
    [...q('stations').tBodies[0].rows].map(r => r.cells[0].textContent).join('|'), q('ts-mix-legend').hidden, /NaN|undefined/.test(q('out').textContent + q('perf').textContent)]; })()`);
  check('a_throttled_mixed_exhaust_stands_beside_two_nozzles', mixBack[0] > mixBack[1] && mixBack[1] > 2 && mixBack[3] === false && mixBack[4] === true
        && Math.abs(parseFloat(mixBack[5]) - mixBack[0]) < 0.001 && Math.abs(parseFloat(mixBack[6].replace('−', '-')) - (mixBack[2] - 1) * 100) < 0.01
        && /its fan pressure ratio is/.test(mixBack[7]) && /6A · mixed gas/.test(mixBack[8]) && mixBack[9] === false && mixBack[10] === false, JSON.stringify(mixBack));
  // Rung 117: the slam runs on it, the chart can show how the streams meet, and the run ends at its own steady point.
  const mixSlamDone = await waitFor(`window.sandbox.slamState === 'done' && Object.values(window.sandbox.slamRuns()).filter(Boolean).length > 0`, 180000);
  await ev(`document.getElementById('q-meet').click()`);
  const mixSlam = await ev(`(() => { const v = Object.values(window.sandbox.slamRuns()).filter(Boolean), t = document.getElementById('slam-table').textContent;
    return [v.map(r => r.ok === 1 && r.stopped === 0 && !!r.mixer && r.mixer.pressure_ratio.length === r.s.length
      && Math.abs(r.mixer.pressure_ratio.at(-1) / r.end.mixer.pressure_ratio - 1) < 0.02), document.getElementById('q-meet').hidden,
      /where they meet/.test(document.getElementById('slam-chart').textContent), /Fastest the bypass air enters the mixer/.test(t), /NaN|undefined/.test(t + document.getElementById('slam-chart').innerHTML)]; })()`);
  check('a_mixed_exhaust_is_slammed', mixSlamDone && mixSlam[0].length > 0 && mixSlam[0].every(Boolean) && mixSlam[1] === false && mixSlam[2] && mixSlam[3] && !mixSlam[4],
        JSON.stringify(mixSlam));
  await ev(`document.getElementById('q-Tt4').click()`);
  const lineRan = await waitFor(`window.sandbox.line > 10`, 90000);
  check('the_running_line_of_a_mixed_exhaust_is_drawn', lineRan, String(await ev('window.sandbox.line')));
  await shot('fly-mixed'); if (process.env.SANDBOX_SHOTS) await shot('fly-mixed-phone', 390);
  await ev(`(() => { const n = document.getElementById('fly-ab'); n.value = 'lit'; n.dispatchEvent(new Event('change'));
    const m = document.getElementById('fly-a8-match'); m.checked = true; m.dispatchEvent(new Event('change')); })()`);
  await waitFor(`window.sandbox.state === 'ran' && window.sandbox.last.afterburner && window.sandbox.last.afterburner.match === 1`, 60000);
  const mixFlyLit = await ev(`(() => { const r = window.sandbox.last; return [r.thrust / r.afterburner.dry.thrust, r.mixer.alpha, document.getElementById('d-mixf-f').textContent]; })()`);
  check('a_flown_mixed_exhaust_lights_its_afterburner', mixFlyLit[0] > 1.8 && Math.abs(mixFlyLit[1] / mixBack[0] - 1) < 1e-9 && /both unlit/.test(mixFlyLit[2]),
        JSON.stringify(mixFlyLit));
  await ev(`document.getElementById('mode-design').click()`);
  const mixHome = await waitFor(`window.sandbox.view() === 'design' && window.sandbox.state === 'ran' && window.sandbox.last && !window.sandbox.last.fly`, 60000);
  check('the_design_view_comes_back_from_a_flown_mixed_exhaust', mixHome && mixBefore === await ev('JSON.stringify(window.sandbox.last)'), 'differs');
  const mixLit = await ev(`window.sandbox.set({pi_f: 2.25, afterburner: 1})`, 60000), litRun = await ev('window.sandbox.last');
  const eMixLit = litRun ? close(litRun, natMix(1)) : 'no result';
  check('an_afterburner_behind_the_mixer_matches_native', mixLit === 'ran' && litRun.afterburner && litRun.mixer && !eMixLit
        && await ev(`!document.getElementById('ab-tiles').hidden`), eMixLit || mixLit);
  await ev(`window.sandbox.set({afterburner: 0, alpha: 0, mixed: 0, pi_f: DEFAULTS.pi_f})`, 30000);
  check('bypass_ratio_zero_restores_the_opening_design',
        JSON.stringify(await ev('window.sandbox.last')) === JSON.stringify(first)
        && await ev(`document.getElementById('fan-tiles').hidden && document.getElementById('fan-card').hidden && document.getElementById('fan-box').hidden
          && document.getElementById('mdot-note').textContent === ''`),
        'differs');

  // 17c. "TRY THIS" (roadmap A1). On each view with a menu, one experiment chosen THROUGH the menu: it pins the
  // view's opening run, applies the experiment, and the result moves the way its words promise; then "Back to the
  // opening settings" brings the opening run back exactly and clears the pin and the note. Size the blades has none.
  // The menu's words are about the page as it opens: with the cooling air charged.
  await ev(`(() => { DEFAULTS.cooling = 1; C_DEFAULTS.cooling = 'reset'; })()`);
  const tryIdx = await ev(`Object.fromEntries(window.sandbox.experiments.map((e, i) => [(e.view === 'fly' && e.patch.cooling ? 'fly: ' : '') + e.title, i]))`);
  const choose = async (v, ms = 300000) => {
    await ev(`(() => { window.sandbox.tryState = null; const s = document.getElementById('try'); s.value = '${v}';
      s.dispatchEvent(new Event('change')); return null; })()`);
    return waitFor(`window.sandbox.tryState === 'done'`, ms);
  };
  const noteShown = async title => ev(`!document.getElementById('try-note').hidden && !document.getElementById('unpin').hidden
    && document.getElementById('try-note').textContent === window.sandbox.experiments[${tryIdx[title]}].text`);
  const cleared = async () => ev(`document.getElementById('try-note').hidden && document.getElementById('unpin').hidden
    && document.getElementById('try').value === ''`);
  const tryViews = [];
  for (const [view, title, moved, opening, now] of [
    ['design', 'A hotter turbine: 1900 K',
     'p.design.thrust < l.thrust && l.settings.Tt4 === 1900 && /^\\+/.test(document.getElementById("d-thrust").textContent)',
     'window.sandbox.pins().design', 'window.sandbox.last'],
    // Rung 115: the mixed exhaust saves fuel against the best two nozzles; lit, a turbofan's thrust rises by more than a turbojet's.
    ['design', 'Mix the two jets into one', 'l.mixer && document.getElementById("v-mix-save").textContent > 0',
     'window.sandbox.pins().design', 'window.sandbox.last'],
    ['design', 'An afterburning turbofan', 'l.mixer && l.afterburner && l.thrust / l.afterburner.none.thrust > 1.6 && l.tsfc > 1.5 * l.afterburner.none.tsfc',
     'window.sandbox.pins().design', 'window.sandbox.last'],
    // Rung 112 (D14): the opening engines pay for their cooling air; cooled for free they push harder and burn more per newton.
    ['design', 'Cool the turbine for free', 'p.design.cooling && !l.cooling && l.thrust > p.design.thrust && l.tsfc > p.design.tsfc',
     'window.sandbox.pins().design', 'window.sandbox.last'],
    ['fly', 'fly: Cool the turbine for free', 'p.design.cooling && !l.cooling && l.thrust > p.design.thrust && l.tsfc > p.design.tsfc',
     'window.sandbox.pins().design', 'window.sandbox.last'],
    // Its speeds are 1 at the design point to the charged engine's own bar, 1e-5 (tests/sandbox_cooled_fly.rs).
    // Rung 111: the opening engine flies two shafts — both slow, both compressors' margins shrink.
    ['fly', 'Throttle back to 900 K', `(() => { const a = p.design.two, b = l.two; return Math.abs(a.nu_hp - 1) < 1e-5
       && b.nu_fan < a.nu_fan && b.nu_hp < a.nu_hp && b.stall_fan.sm_n < a.stall_fan.sm_n && b.stall_hp.sm_n < a.stall_hp.sm_n
       && l.fly.Tt4 === 900; })()`,
     'window.sandbox.pins().design', 'window.sandbox.last'],
    // The slam the fuel meters peaks hotter than the pinned (opening, 0.5 τ) one: rung 35's overshoot.
    ['fly', 'Slam the throttle faster', `(() => { const r = window.sandbox.slamRuns(); return r.fuel && r.fuel.ok === 1 && p.slam.fuel
       && Math.max(...r.fuel.Tt4) > Math.max(...p.slam.fuel.Tt4) && Math.max(...p.slam.fuel.Tt4) > 1500; })()`,
     'window.sandbox.pins().design', 'window.sandbox.last'],
    ['controls', 'Slam faster: 0.1 τ', 'l.controls.ramp === 0.1 && Math.max(...l.Tt4) > Math.max(...p.controls.Tt4)',
     'window.sandbox.pins().controls', 'window.sandbox.last'],
    ['burner', 'Burn rich: richness 1.5', 'b.burner.phi_p === 1.5 && b.ei_total < p.burner.ei_total',
     '(() => { const { path, nozzle, ...r } = window.sandbox.pins().burner; return r; })()', 'window.sandbox.bnLast'],
    ['cooling', 'Best cooling: transpiration', 'l.knob.yours.Tt4 > p.cooling.knob.yours.Tt4 && l.points.length === 19',
     'window.sandbox.pins().cooling', 'window.sandbox.last'],
  ]) {
    if (!tryViews.includes(view)) {
      tryViews.push(view);
      await ev(`document.getElementById('mode-${view}').click()`);
      await waitFor(`window.sandbox.view() === '${view}'`);
      const n = await ev(`[document.getElementById('try-row').hidden, document.getElementById('try').options.length,
        window.sandbox.experiments.filter(e => e.view === '${view}').length]`);
      check(`the_${view}_view_offers_its_experiments`, n[0] === false && n[1] === n[2] + 2 && n[2] > 0, JSON.stringify(n));
    }
    const done = await choose(tryIdx[title]);
    // A charged fan's best pressure ratios arrive after the run (the tiles say "searching"): the words are about them too.
    await waitFor(`!(window.sandbox.last && window.sandbox.last.cooling && window.sandbox.last.cooling.fan_pending === 1)`, 60000);
    const ok = done && await ev(`(() => { const p = window.sandbox.pins(), l = window.sandbox.last, b = window.sandbox.bnLast;
      return !!(${moved}); })()`);
    check(`try_${view}_${title.toLowerCase().replace(/[^a-z0-9]+/g, '_').replace(/_$/, '')}_moves_as_its_words_say`,
          ok && await noteShown(title), JSON.stringify([done, await ev(`window.sandbox.state`)]));
    if (view === 'design' && process.env.SANDBOX_SHOTS) { await shot('try-design'); await shot('try-design-phone', 390); await shot('try-design-dark', 1280, true); }
    const was = await ev(`JSON.stringify(${opening})`);
    const back = await choose('back');
    check(`back_to_the_opening_settings_on_${view}_after_${tryIdx[title]}`, back && was === await ev(`JSON.stringify(${now})`) && await cleared(),
          `back ${back}`);
  }
  await ev(`document.getElementById('mode-blades').click()`);
  await waitFor(`window.sandbox.view() === 'blades'`);
  check('size_the_blades_has_no_menu', await ev(`document.getElementById('try-row').hidden`));
  if (process.env.SANDBOX_SHOTS) await shot('try-blades-phone', 390);
  await ev(`window.sandbox.design()`);
  await ev(freeCooling); await ev(`window.sandbox.set({cooling: 0})`, 30000);

  // 17d. SAVE AND SHARE A SETUP (roadmap A7). Three knobs on three levels -- the Design engine, Fly it's throttle,
  // the slam's ramp -- then "Copy link": the page reopened at that address shows the same view, the same knobs and
  // the same results, bit for bit (same build, same requests), and writes the same address back.
  await ev(`window.sandbox.set({pi_c: 12})`, 30000);
  await ev(`window.sandbox.fly({Tt4: 1300})`, 60000);
  await ev(`window.sandbox.slam({ramp: 0.2})`);
  await ev(`document.getElementById('copy-link').click()`);
  await sleep(500);
  const link = await ev(`[location.href, document.getElementById('link-row').hidden, document.getElementById('link-box').value,
    document.getElementById('copy-link').textContent]`);
  const want = await ev(`JSON.stringify([window.sandbox.last, window.sandbox.slamRuns()])`);
  const shared = (() => { try { return JSON.parse(decodeURIComponent(link[0].split('#')[1])); } catch { return null; } })();
  check('copy_link_puts_the_view_and_its_changed_knobs_in_the_address',
        shared && shared.view === 'fly' && shared.design?.pi_c === 12 && shared.fly?.Tt4 === 1300 && shared.slam?.ramp === 0.2
          && (link[3] === 'Link copied' || (link[1] === false && link[2] === link[0])),
        JSON.stringify(link));
  await s.send('Page.navigate', { url: 'about:blank' });
  await sleep(300);
  await s.send('Page.navigate', { url: link[0] });
  const reopened = await waitFor(`window.sandbox && window.sandbox.view && window.sandbox.view() === 'fly'
    && window.sandbox.state === 'ran' && window.sandbox.slamState === 'done'`, 120000);
  const got = reopened ? await ev(`JSON.stringify([window.sandbox.last, window.sandbox.slamRuns()])`) : null;
  const reshown = reopened ? await ev(`[document.getElementById('fly-Tt4').value, location.href]`) : null;
  check('the_shared_address_reopens_the_same_setup', reopened && got === want && reshown[0] === '1300' && reshown[1] === link[0],
        JSON.stringify([reopened, got === want, reshown]));
  if (process.env.SANDBOX_SHOTS) await shot('shared-fly');
  await ev(freeCooling);
  await ev(`window.sandbox.design()`);

  // 17e. AN EMPTIED NUMBER BOX (roadmap A7) shows the value in use again once the cursor leaves it, and starts no
  // run. A headless page never has focus, so no blur would fire: focus emulation gives it one. The altitude is read
  // back from the air (its slider rounds to 50 m), not from the slider.
  await s.send('Emulation.setFocusEmulationEnabled', { enabled: true });
  const emptied = await ev(`(async () => {
    const out = [];
    for (const id of ['pi_c', 'altitude']) {
      const n = document.getElementById(id), was = n.value, last = JSON.stringify(window.sandbox.last);
      n.focus(); n.value = ''; n.dispatchEvent(new Event('input', { bubbles: true }));
      n.dispatchEvent(new Event('change', { bubbles: true })); n.blur();
      await new Promise(r => setTimeout(r, 800));
      out.push([id, was, n.value, JSON.stringify(window.sandbox.last) === last]);
    }
    return out; })()`);
  check('an_emptied_number_box_shows_the_value_in_use_and_runs_nothing',
        emptied.every(([, was, now, same]) => was !== '' && now === was && same), JSON.stringify(emptied));
  await s.send('Emulation.setFocusEmulationEnabled', { enabled: false });

  // 17f. THE ENGINE (roadmap A9): the cutaway of the Design engine. On each check design (turbojet::sandbox_cutaway::
  // check_designs) the page's replies are the native ones, and what the DRAWING used -- the rows its draw loop went over,
  // the turn rate its animation step applied, the temperature its colours give at the flame, its parcel speed at the
  // flight, the compressor face and the jet, the throat's temperature -- is that reply's. tests/sandbox_cutaway.rs
  // measures that the three designs move every one of those, so a drawn constant cannot pass all three.
  const natLines = readFileSync(nativeTxt, 'utf8').split(/\r?\n/).filter(l => l.startsWith('{"op":"cutaway'))
    .map(l => l.split('\t')).map(([q, r]) => [JSON.parse(q), JSON.parse(r)]);
  const natFind = pred => { const l = readFileSync(nativeTxt, 'utf8').split(/\r?\n/).map(x => x.split('\t')).find(([q]) => { try { return pred(JSON.parse(q)); } catch { return false; } });
    return l ? JSON.parse(l[1]) : null; };
  const opening = first.settings;
  const pageDefaults = await ev(`(async () => (await model.ask(JSON.stringify({ op: 'defaults' }))).reply)()`);
  const natFor = (op, d, ideal = false) => {
    const want = { ...opening, ...d };
    // Roadmap A11: the fan's and the afterburner's knobs are in the key too (the reply carries them only off their
    // defaults, so an absent one is the default on both sides).
    const hit = natLines.find(([q]) => q.op === op && !!q.ideal === ideal && q.settings.gas === want.gas && q.settings.nozzle === want.nozzle
      && ['pi_c', 'mdot', 'M0', 'Tt4', 'T0', 'p0', 'alpha', 'pi_f', 'Tt7'].every(k => (q.settings[k] ?? null) === (want[k] ?? null))
      && (q.settings.afterburner ?? 0) === (want.afterburner ?? 0) && (q.settings.mixed ?? 0) === (want.mixed ?? 0)
      && ['cooling', 'cool_stages', 'cool_loading', 'cool_pre_swirl'].every(k => (q.settings[k] ?? pageDefaults[k]) === (want[k] ?? pageDefaults[k])));
    return hit ? hit[1] : null;
  };
  const rel = (a, b) => typeof a === 'number' && typeof b === 'number' && Math.abs(a - b) <= 1e-9 * Math.max(Math.abs(b), 1);
  const engDesigns = [{}, { pi_c: 25, mdot: 60, M0: 0.6 }, { pi_c: 4, mdot: 5, M0: 1.6, Tt4: 1300 }];
  const engSeen = [];
  for (const [i, d] of engDesigns.entries()) {
    const r = await ev(`window.sandbox.engine(${JSON.stringify(d)})`, 60000);
    const nat = natFor('cutaway', d), natF = natFor('cutaway_flame', d);
    const e = r.state !== 'ran' ? `state ${r.state}` : !nat || !natF ? 'no native line' : close(r.cut, nat);
    const c = r.cut, dr = r.drawn;
    const drew = dr && [['rows', dr.rows === c.compressor.stages], ['turbine rows', dr.turbineRows === c.turbine_stages],
      ['turn rate', rel(dr.rps * 60 * dr.slow, c.compressor.rpm)], ['flame', rel(dr.flameT, r.flame.t) && rel(r.flame.t, natF.t)],
      ['throat', rel(dr.throatT, c.throat.t)], ['v0', rel(dr.speeds.v0, c.speeds.v0)], ['vx', rel(dr.speeds.vx, c.speeds.vx)],
      ['v9', rel(dr.speeds.v9, c.speeds.v9)]].filter(([, ok]) => !ok).map(([k]) => k);
    check(`the_engine_draws_check_design_${i}_as_the_model_computes_it`, !e && drew && drew.length === 0,
          `${e || ''} off: ${JSON.stringify(drew)} drawn ${JSON.stringify(dr)} reply ${JSON.stringify([c?.compressor, c?.speeds, c?.throat, r.flame])}`);
    engSeen.push(dr);
    // The crowded compressor (many rows packed into the drawn length) is the layout most likely to break: look at it too.
    if (process.env.SANDBOX_SHOTS && i === 1) { await shot('engine-crowded'); await shot('engine-crowded-phone', 390); }
  }
  const moves = ['rows', 'rps', 'flameT', 'throatT'].map(k => [k, new Set(engSeen.map(x => x && x[k])).size > 1])
    .concat(['v0', 'vx', 'v9'].map(k => [k, new Set(engSeen.map(x => x && x.speeds[k])).size > 1])).filter(([, ok]) => !ok);
  check('the_engines_check_designs_move_every_drawn_number', moves.length === 0, JSON.stringify(moves));
  const engVis = await ev(`[window.sandbox.view(), ...['eng-card','cycle-set','components-set','out','ts-card','perf-card','pin'].map(i => document.getElementById(i).hidden),
    document.getElementById('eng-readouts').children.length, document.getElementById('eng-computed').tBodies[0].rows.length]`);
  check('the_engine_view_shows_its_card_beside_the_design_knobs', JSON.stringify(engVis) === '["engine",false,false,false,true,true,true,true,6,9]', JSON.stringify(engVis));
  if (process.env.SANDBOX_SHOTS) { await shot('engine-light'); await shot('engine-dark', 1280, true); await shot('engine-phone', 390); }
  // Every loss at ideal: the native ideal reply, drawn the same way.
  const ri = await ev(`window.sandbox.engine({}, 'ideal')`, 60000);
  const ni = natFor('cutaway', {}, true);
  const ei = ri.state !== 'ran' ? `state ${ri.state}` : !ni ? 'no native line' : close(ri.cut, ni);
  check('every_loss_at_ideal_draws_the_native_ideal_design', !ei && ri.drawn.rows === ri.cut.compressor.stages
        && rel(ri.drawn.flameT, ri.flame.t) && await ev(`document.getElementById('eng-ideal').getAttribute('aria-pressed')`) === 'true', ei || JSON.stringify(ri.drawn));
  // RUNG 113: the rotors, weighed: the native reply for the opening design on two shafts and on one and with the three
  // knobs moved; never the ideal twin's; and the model's own words where there is nothing to weigh.
  const rotorsNow = () => ev(`(() => { const h = i => document.getElementById(i).hidden; return { w: window.sandbox.engRotors(), box: h('eng-rotors-box'), why: h('eng-rotors-why'),
    text: document.getElementById('eng-rotors-why').textContent, cols: document.querySelectorAll('#eng-rotors thead th').length, rows: document.querySelectorAll('#eng-rotors tbody tr').length, body: document.getElementById('eng-rotors').textContent }; })()`);
  const idealR = await rotorsNow();
  const natR = d => natFind(q => q.op === 'rotors' && q.settings && ['cooling', 'pi_f', 'alpha', 'rotor_exit_mach', 'rotor_hub_tip', 'rotor_safety']
    .every(k => (q.settings[k] ?? pageDefaults[k]) === ({ ...pageDefaults, cooling: 1, ...d }[k])));
  const offR = [];
  for (const [d, cols, nrows] of [[{}, 3, 10], [{ pi_f: 1 }, 2, 12], [{ rotor_exit_mach: 0.5, rotor_hub_tip: 0.8, rotor_safety: 1.5 }, 3, 10]]) {
    await ev(`window.sandbox.engine(${JSON.stringify({ cooling: 1, ...d })})`, 60000);
    const q = await rotorsNow(), n = natR(d), e = n ? close(q.w, n) : 'no native line';
    if (e || q.box || !q.why || q.cols !== cols || q.rows !== nrows || /NaN|undefined/.test(q.body)) offR.push([d, e, q]);
  }
  check('the_engines_rotors_are_the_native_ones_on_one_shaft_and_two', offR.length === 0, JSON.stringify(offR));
  await ev(`window.sandbox.engine({cooling: 0})`, 60000); const uncooledR = await rotorsNow();
  await ev(`window.sandbox.engine({cooling: 1, alpha: 6})`, 60000); const fanR = await rotorsNow(), eFanR = close(fanR.w, natR({ alpha: 6 }));
  check('a_turbofans_rotors_are_weighed_and_name_the_fan', !eFanR && !fanR.box && fanR.cols === 3 && /Fan's shaft/.test(fanR.body) && !/NaN|undefined/.test(fanR.body), eFanR || JSON.stringify(fanR));
  check('an_engine_that_cannot_be_weighed_is_drawn_and_says_why', idealR.box && /ideal twin/.test(idealR.text) && uncooledR.box && /no stages to weigh/.test(uncooledR.text)
        && await ev(`window.sandbox.state === 'ran' && !document.getElementById('eng-card').hidden`), JSON.stringify([idealR.text, uncooledR.text]));
  // A flame request that fails INSIDE the model (the equilibrium burner, on a design whose own gas runs -- the first such
  // case of tests/sandbox_cutaway.rs's survey): the engine is still drawn, with no flame and the reason in words.
  const engRf = await ev(`window.sandbox.engine({gas: 'perfect', pi_c: 1.5, Tt4: 2400, M0: 0, mdot: 1})`, 60000);
  const engRfNote = await ev(`[document.getElementById('eng-note').hidden, document.getElementById('eng-note').textContent]`);
  check('a_flame_the_model_cannot_make_leaves_the_engine_drawn_without_it',
        engRf.state === 'ran' && engRf.flame.t === null && engRf.drawn.flameT === null && engRfNote[0] === false && engRfNote[1].length > 40, JSON.stringify([engRf.state, engRf.flame, engRfNote]));
  // Roadmap A11: two turbofans and two lit afterburners (turbojet::sandbox_cutaway::fan_check_designs / ab_check_designs —
  // the same designs). Each is drawn as the model computes it: the fan's rows, its shaft's turn rate, its size over the
  // core's, the share of parcels around the core (to one parcel), the bypass air's temperatures and speeds; the
  // afterburner's exit temperature and the nozzle throat's radius. tests/sandbox_cutaway.rs measures that each pair moves
  // every one of those; here the DRAWN values must move too.
  const fanDesigns = [{ alpha: 1 }, { alpha: 6, pi_f: 2.2, pi_c: 25, mdot: 60, M0: 0.6, Tt4: 1650 }];
  const abDesigns = [{ afterburner: 1 }, { afterburner: 1, Tt7: 1800, nozzle: 'convergent', M0: 1.6 }];
  const fanSeen = [], abSeen = [];
  for (const [kind, list, seen] of [['fan', fanDesigns, fanSeen], ['ab', abDesigns, abSeen]]) {
    for (const [i, d] of list.entries()) {
      const r = await ev(`window.sandbox.engine(${JSON.stringify(d)})`, 60000);
      const nat = natFor('cutaway', d), natF = natFor('cutaway_flame', d);
      const e = r.state !== 'ran' ? `state ${r.state}` : !nat || !natF ? 'no native line' : close(r.cut, nat);
      const c = r.cut, dr = r.drawn, st = l => c && c.run.stations.find(x => x.label === l);
      const tiles = await ev(`document.getElementById('eng-readouts').children.length`);
      const hubText = await ev(`document.getElementById('eng-fan-hub').textContent`);
      const conv = c && c.run.settings.nozzle === 'convergent';
      const off = !dr || !c ? ['no drawing'] : [['rows', dr.rows === c.compressor.stages], ['turn rate', rel(dr.rps * 60 * dr.slow, c.compressor.rpm)],
        ['throat', conv ? dr.throatT === null : rel(dr.throatT, c.throat.t)], ['v9', rel(dr.speeds.v9, c.speeds.v9)],
        ['tiles', tiles === c.run.stations.length],
        // The hub sentence is THIS design's (the reply's second sizing), and only with a fan.
        ['hub sentence', kind === 'fan' ? hubText.includes(`at ${c.fan.typical_hub.h} this fan would be`) : hubText === ''],
        ...(kind === 'fan' ? [
          ['stations', JSON.stringify(dr.stations) === '["0","2","13","3","19","4","5","9"]'],
          ['fan rows', dr.fan.rows === c.fan.stages], ['fan turn rate', rel(dr.fan.rps * 60 * dr.slow, c.fan.rpm)],
          ['fan size', rel(dr.fan.ratio, c.fan.radius_ratio)],
          ['share', Math.abs(dr.fan.share - c.fan.bypass_share) <= 0.5 / dr.fan.parcels + 1e-12],
          ['Tt13', rel(dr.fan.T13, st('13').Tt)], ['fan throat', rel(dr.fan.throatT, c.fan.throat.t)],
          ['T19', rel(dr.fan.T19, c.run.fan.T19)], ['fan vx', rel(dr.fan.vx, c.fan.vx)], ['V19', rel(dr.fan.v19, c.run.fan.V19)],
          ['core vx', rel(dr.speeds.vx, c.speeds.vx)]] : [
          ['stations', JSON.stringify(dr.stations) === '["0","2","3","4","5","7","9"]'],
          ['Tt7', rel(dr.ab.T7, st('7').Tt)], ['nozzle size', rel(dr.ab.scale, c.ab_throat_scale)]])
      ].filter(([, ok]) => !ok).map(([k]) => k);
      check(`the_engine_draws_${kind}_check_design_${i}_as_the_model_computes_it`, !e && off.length === 0,
            `${e || ''} off: ${JSON.stringify(off)} drawn ${JSON.stringify(dr)} reply ${JSON.stringify([c?.fan, c?.ab_throat_scale, c?.throat])}`);
      seen.push(dr);
      // The crowded case (a big fan over the π_c 25 core, labels 13 and 19 beside 2 and 3) and the lit engine: look at both.
      if (process.env.SANDBOX_SHOTS && kind === 'fan' && i === 1) { await shot('engine-fan-crowded'); await shot('engine-fan-dark', 1280, true); await shot('engine-fan-phone', 390); }
      if (process.env.SANDBOX_SHOTS && kind === 'ab' && i === 0) { await shot('engine-afterburner'); await shot('engine-afterburner-dark', 1280, true); await shot('engine-afterburner-phone', 390); }
    }
  }
  // Rung 115: a mixed exhaust, dry on the opening gas and lit on another with the cooling air charged. The lip divides the
  // pipe by the model's areas, both streams leave 6A at its temperature, and nothing of a second nozzle is drawn or named.
  for (const [i, d] of [{ alpha: 2, pi_f: 2.25, mixed: 1 }, { alpha: 2, pi_f: 2.25, mixed: 1, afterburner: 1, cooling: 1, gas: 'thermally_perfect' }].entries()) {
    const nat = natFor('cutaway', d), r = await ev(`window.sandbox.engine(${JSON.stringify(d)})`, 60000), c = r.cut, dr = r.drawn;
    const e = r.state !== 'ran' ? `state ${r.state}` : !nat ? 'no native line' : close(c, nat);
    const T = l => c.run.stations.find(x => x.label === l).Tt;
    const off = e ? [] : [['stations', JSON.stringify(dr.stations) === (i ? '["0","2","13","25","3","4","41","45","5","16","6A","7","9"]' : '["0","2","13","3","4","5","16","6A","9"]')],
      ['tiles', await ev(`document.getElementById('eng-readouts').children.length`) === c.run.stations.length],
      ['area', rel(dr.mix.area, c.run.mixer.area_ratio)], ['core at 6A', rel(dr.mix.T6A, T('6A'))], ['bypass at 6A', rel(dr.mix.by6A, T('6A'))],
      ['one exit', JSON.stringify(dr.mix.exitBy) === JSON.stringify(dr.mix.exitCore)], ['Tt13', rel(dr.fan.T13, T('13'))],
      ['fan rows', dr.fan.rows === c.fan.stages], ['v9', rel(dr.speeds.v9, c.speeds.v9)], ['throat', rel(dr.throatT, c.throat.t)],
      ...(i ? [['Tt7', rel(dr.ab.T7, T('7'))], ['nozzle size', rel(dr.ab.scale, c.ab_throat_scale)]] : []),
      // Without losses the same fan is too weak for the mixer: the twin's button is off, and the page says why.
      ...(i ? [] : [['twin refused in words', await ev(`document.getElementById('eng-ideal').disabled && !document.getElementById('eng-ideal-why').hidden
        && /drive it back up the duct/.test(document.getElementById('eng-ideal-why').textContent)`)]]),
      ['words', await ev(`(t => /cowl's lip/.test(t) && !/Fan jet speed/.test(t))(document.getElementById('eng-computed').textContent)`)]
    ].filter(([, ok]) => !ok).map(([k]) => k);
    check(`the_engine_draws_mixed_check_design_${i}_as_the_model_computes_it`, !e && off.length === 0, `${e || ''} off: ${JSON.stringify(off)} drawn ${JSON.stringify(dr)}`);
    if (process.env.SANDBOX_SHOTS) { await shot(`engine-mixed-${i}`); await shot(`engine-mixed-${i}-dark`, 1280, true); await shot(`engine-mixed-${i}-phone`, 390); }
  }
  const fanMoves = ['rows', 'rps', 'ratio', 'share', 'T13', 'throatT', 'T19', 'vx', 'v19']
    .filter(k => new Set(fanSeen.map(x => x && x.fan && x.fan[k])).size < 2);
  const abMoves = ['T7', 'scale'].filter(k => new Set(abSeen.map(x => x && x.ab && x.ab[k])).size < 2);
  check('the_fan_and_afterburner_check_designs_move_every_drawn_number', fanMoves.length === 0 && abMoves.length === 0,
        JSON.stringify([fanMoves, abMoves]));
  if (process.env.SANDBOX_SHOTS) { await ev(`window.sandbox.engine({alpha: 12, pi_f: 1.5})`, 60000); await shot('engine-fan-high-bypass'); }
  // The fan's shaft is worded by THIS design's two speeds: over a low-pressure-ratio core at a small bypass ratio it turns
  // FASTER than the compressor (tests/sandbox_cutaway.rs: the_fan_shaft_is_slower_on_most_designs_and_faster_on_some).
  const fastFan = await ev(`window.sandbox.engine({gas: 'perfect', pi_c: 2, Tt4: 1200, M0: 0, alpha: 0.1, pi_f: 1.5})`, 60000);
  const shaftRow = await ev(`[...document.querySelectorAll('#eng-computed tbody tr')].map(r => r.textContent).find(t => t.startsWith('Fan shaft speed')) || ''`);
  check('a_fan_faster_than_its_compressor_is_worded_so', fastFan.state === 'ran' && fastFan.cut.fan.rpm >= fastFan.cut.compressor.rpm
        && /here faster than the compressor/.test(shaftRow), JSON.stringify([fastFan.state, fastFan.cut?.fan?.rpm, fastFan.cut?.compressor?.rpm, shaftRow]));
  // A fan WITH the afterburner is not modelled: the Design run's own refusal, in its words, and nothing drawn.
  const rt = await ev(`window.sandbox.engine({alpha: 1, afterburner: 1})`, 60000);
  const rtText = await ev(`document.getElementById('bad-plain').textContent`);
  const rtNat = natFor('cutaway', { alpha: 1, afterburner: 1 });
  check('a_fan_with_the_afterburner_is_the_models_refusal', rt.state === 'does-not-run' && !!rtNat && rtNat.ok === 0
        && rtText === rtNat.reason && await ev(`document.getElementById('eng-card').hidden`) === true, JSON.stringify([rt.state, rtText, rtNat]));
  // RUNG 112: the cooling air charged (turbojet::sandbox_cutaway::cooled_check_designs -- the same designs). The drawing has
  // the charged design's own rows, split between the two shafts, each low-pressure one turning at its shaft's one rate; one
  // stream per row that takes air, from the stage the model taps, as wide as its share; the gas's temperatures inside the turbine.
  const coolDesigns = [{ pi_f: 1 }, {}, { alpha: 6, Tt4: 1650, cool_stages: 4 }, { afterburner: 1, Tt4: 1400 }, { Tt4: 950 }, { pi_c: 25, pi_f: 3 }].map(d => ({ cooling: 1, ...d }));
  const coolSeen = [];
  for (const [i, d] of coolDesigns.entries()) {
    const r = await ev(`window.sandbox.engine(${JSON.stringify(d)})`, 60000);
    const nat = natFor('cutaway', d), natF = natFor('cutaway_flame', d);
    const e = r.state !== 'ran' ? `state ${r.state}` : !nat || !natF ? 'no native line' : close(r.cut, nat);
    const c = r.cut, dr = r.drawn, q = dr && dr.cool, lp = c && c.lp_compressor, ca = c && c.run.cooling;
    const st = l => { const x = c.run.stations.find(y => y.label === l); return x ? x.Tt : null; };
    const same = (a, b) => a === null || b === null ? a === b : rel(a, b);
    const tiles = await ev(`document.getElementById('eng-readouts').children.length`);
    const takes = ca ? ca.rows.filter(x => x.share > 0) : [];
    const off = !q ? ['no cooled drawing'] : [
      ['compressor rows', dr.rows === c.compressor.stages + (lp ? lp.stages : 0) && q.lpRows === (lp ? lp.stages : 0)],
      ['turbine rows', dr.turbineRows === ca.stages && q.lpTurbineRows === (ca.turbine[1] ?? 0)],
      ['front shaft', rel(dr.rps * 60 * dr.slow, c.compressor.rpm)],
      ['low-pressure shaft', lp ? rel(q.lpRps * 60 * dr.slow, (c.fan || lp).rpm) : q.lpRps === null],
      ['air speeds', rel(dr.speeds.vx, c.speeds.vx) && rel(q.vxH, c.compressor.vx)],
      ['streams', q.streams.length === takes.length && takes.every((x, j) => { const y = q.streams[j]; return y.stage === x.stage && y.row === x.row
        && y.T === x.air_Tt && (y.share === null || rel(y.share, x.share)) && y.from === (x.tap === null ? null : (lp ? lp.stages : 0) + x.tap - 1); })],
      ['one stream wide enough to read', takes.length === 0 || q.streams.some(y => y.share !== null)],
      ['gas inside', same(q.T25, st('25')) && same(q.T41, st('41')) && same(q.T45, st('45'))],
      ['tiles', tiles === c.run.stations.length && JSON.stringify([...dr.stations].sort()) === JSON.stringify(c.run.stations.map(x => x.label).sort())],
    ].filter(([, ok]) => !ok).map(([k]) => k);
    check(`the_engine_draws_cooled_check_design_${i}_as_the_model_computes_it`, !e && off.length === 0,
          `${e || ''} off: ${JSON.stringify(off)} drawn ${JSON.stringify(dr)}`);
    coolSeen.push([q && q.streams.length, q && q.lpTurbineRows, q && q.lpRows, dr && q && dr.rows - q.lpRows, q && q.vxH]);
    if (process.env.SANDBOX_SHOTS) { await shot(`engine-cooled-${i}`); if (i === 2) { await shot('engine-cooled-dark', 1280, true); await shot('engine-cooled-phone', 390); } }
  }
  check('the_cooled_check_designs_move_the_streams_and_the_stages', [0, 1, 3, 4].every(k => new Set(coolSeen.map(x => x[k])).size > 1)
        && new Set(coolSeen.map(x => x[2]).filter(n => n > 0)).size > 1, JSON.stringify(coolSeen));
  const coolIdeal = await ev(`window.sandbox.engine(${JSON.stringify(coolDesigns[0])}, 'ideal')`, 60000);
  check('every_loss_at_ideal_draws_no_cooling_air', coolIdeal.state === 'ran' && coolIdeal.drawn.cool === null && !close(coolIdeal.cut, natFor('cutaway', coolDesigns[0], true)),
        JSON.stringify(coolIdeal.state));
  const engBack = await ev(`window.sandbox.engine({})`, 60000);
  check('the_engine_returns_to_the_opening_design', engBack.state === 'ran' && !close(engBack.cut, natFor('cutaway', {})), JSON.stringify(engBack.state));
  await ev(`window.sandbox.design()`);

  // 17g. RUNG 112: the cooling air charged on Design -- through its own switch; the run is the native one, its card and
  // knobs show; a turbofan's best and chart arrive after it; the charge goes along to Fly it and survives in the shared
  // link; the Burner view says it does not count it; off restores the opening run exactly.
  const natRun = d => { const l = readFileSync(nativeTxt, 'utf8').split(/\r?\n/).filter(x => x.startsWith('{"op":"run"')).map(x => x.split('\t')).map(([q, r]) => [JSON.parse(q).settings, r])
    .find(([q]) => { const want = { ...opening, ...d }; return ['gas', 'nozzle', 'pi_c', 'mdot', 'M0', 'Tt4', 'T0', 'p0', 'alpha', 'pi_f', 'afterburner', 'cooling', 'cool_stages', 'cool_loading', 'cool_pre_swirl']
      .every(k => (q[k] ?? pageDefaults[k]) === (want[k] ?? pageDefaults[k])); }); return l ? JSON.parse(l[1]) : null; };
  await ev(`document.getElementById('cooling-on').click()`);
  const onRan = await waitFor(`window.sandbox.last && window.sandbox.last.cooling && !document.getElementById('fly-cool-card').hidden`);
  const onGap = close(await ev('window.sandbox.last'), natRun({ cooling: 1 }));
  const onCard = await ev(`[document.getElementById('cool-air-box').hidden, document.getElementById('fly-cool-table').tBodies[0].rows.length,
    document.getElementById('fly-cool-sum').textContent, document.getElementById('stations').tBodies[0].textContent.includes('41 ·'), document.getElementById('pi_f-note').textContent]`);
  check('the_design_charged_for_its_cooling_air_matches_native_and_shows_it', onRan && !onGap && onCard[0] === false && onCard[1] === 6
        && /% less thrust, with .* % less fuel/.test(onCard[2]) && onCard[3] && /changes with it/.test(onCard[4]), JSON.stringify([onGap, onCard]));
  if (process.env.SANDBOX_SHOTS) { await shot('design-cooled'); await shot('design-cooled-phone', 390); }
  await ev(`window.sandbox.set({alpha: 6, gas: 'perfect'})`, 60000);
  const chartDone = await waitFor(`window.sandbox.fanState === 'done'`, 90000);
  const fanCooled = await ev(`[window.sandbox.last.fan.chart.length, window.sandbox.last.fan.chart.filter(c => c.best).length, document.getElementById('d-fan-best').textContent, document.getElementById('fan-chart').innerHTML.includes('fbest')]`);
  const natPoint = readFileSync(nativeTxt, 'utf8').split(/\r?\n/).filter(x => x.startsWith('{"op":"cooled_fan_point"')).map(x => JSON.parse(x.split('\t')[1])).find(x => x.alpha === 6);
  const pt6 = await ev(`window.sandbox.last.fan.chart.find(c => c.alpha === 6)`);
  check('the_cooled_turbofans_chart_fills_in_as_the_model_computes_it', chartDone && fanCooled[0] === 13 && fanCooled[1] === 12 && fanCooled[3]
        && /fuel per thrust|yours is the best/.test(fanCooled[2]) && !!pt6 && !close(pt6, { alpha: 6, current: natPoint.current, best: natPoint.best }), JSON.stringify([chartDone, fanCooled, pt6]));
  await ev(`window.sandbox.set({alpha: 0, cool_stages: 4})`, 60000);
  const flewOn = await ev(`window.sandbox.fly({})`, 60000);
  const flewCard = await ev(`[document.getElementById('fly-cooling').value, document.getElementById('fly-cool-table').tBodies[0].rows.length, window.sandbox.last.nu ?? window.sandbox.last.two.nu_hp]`);
  check('a_charged_design_flies_charged_with_its_own_stages', flewOn === 'ran' && flewCard[0] === 'reset' && flewCard[1] === 8 && Math.abs(flewCard[2] - 1) < 1e-6, JSON.stringify([flewOn, flewCard]));
  await ev(`window.sandbox.design()`);
  const linkD = await ev(`(async () => { document.getElementById('copy-link').click(); await new Promise(r => setTimeout(r, 400)); return JSON.parse(decodeURIComponent(location.hash.slice(1))).design; })()`);
  check('the_shared_link_carries_the_charge', linkD && linkD.cooling === 1 && linkD.cool_stages === 4, JSON.stringify(linkD));
  await ev(`window.sandbox.burner({})`, 60000);
  const bnCool = await ev(`({ run: window.sandbox.bnLast, flow: document.getElementById('v-bflow').textContent, says: document.getElementById('bn-inlet').textContent,
    note: !document.getElementById('bn-nozzle-cool').hidden, rows: document.getElementById('bn-nozzle').tBodies[0].rows.length })`);
  check('the_burner_view_counts_the_charge', bnCool.run.air && bnCool.run.air.ok === 1 && bnCool.run.air.air_share > 0.03 && bnCool.note && bnCool.rows === 7
    && Math.abs(bnCool.run.air.fuel_flow / (bnCool.run.inlet.fuel_flow * (1 - bnCool.run.air.air_share)) - 1) < 1e-9
    && Math.abs(parseFloat(bnCool.flow) / (bnCool.run.ei_total * bnCool.run.air.fuel_flow) - 1) < 1e-3 && /cooling takes/.test(bnCool.says), JSON.stringify([bnCool.run.air, bnCool.flow, bnCool.says]));
  if (process.env.SANDBOX_SHOTS) { await shot('burner-cooled'); await shot('burner-cooled-phone', 390); }
  // Pinned uncooled, then charged: each column reads its own engine's flow. A cooled design that is refused leaves the burner standing.
  await ev(`window.sandbox.design()`);
  await ev(`window.sandbox.set({cooling: 0})`, 60000); await ev(`window.sandbox.burner({})`, 60000);
  await ev(`document.getElementById('pin').click()`);
  await ev(`window.sandbox.design()`);
  await ev(`window.sandbox.set({cooling: 1})`, 60000); await ev(`window.sandbox.burner({})`, 60000);
  const bnPin = await ev(`({ air: window.sandbox.bnLast.air.air_share, change: document.getElementById('d-bflow').textContent, ei: document.getElementById('d-bei').textContent,
    row: [...document.getElementById('bn-table').tBodies[0].rows].find(r => r.cells[0].textContent.startsWith('NOx flow')).innerText.split('\\t'),
    nz: document.getElementById('bn-nozzle').tBodies[0].rows[0].innerText.split('\\t') })`);
  check('a_pinned_uncooled_burner_keeps_its_own_airflow', Math.abs(parseFloat(bnPin.row[1]) / parseFloat(bnPin.row[2]) - (1 - bnPin.air)) < 1e-3
    && /^−/.test(bnPin.change) && !/^[−+]/.test(bnPin.ei) && parseFloat(bnPin.nz[1]) < parseFloat(bnPin.nz[2]), JSON.stringify(bnPin));
  await ev(`document.getElementById('unpin').click()`);
  await ev(`window.sandbox.design()`);
  await ev(`window.sandbox.set({cool_stages: 1})`, 60000);
  const bnNo = await ev(`window.sandbox.burner({}).then(r => ({ state: r.state, ei: document.getElementById('v-bei').textContent, flow: document.getElementById('v-bflow').textContent,
    says: document.getElementById('bn-inlet').textContent, nz: document.getElementById('bn-nozzle').innerText, note: document.getElementById('bn-nozzle-cool').hidden }))`, 60000);
  check('a_refused_cooled_design_leaves_the_burner_standing', bnNo.state === 'ran' && parseFloat(bnNo.ei) > 1 && bnNo.flow === '–' && /one turbine stage on each shaft/.test(bnNo.says)
    && /one turbine stage on each shaft/.test(bnNo.nz) && bnNo.note, JSON.stringify(bnNo));
  await ev(`window.sandbox.design()`);
  await ev(`window.sandbox.set({cool_stages: 4})`, 60000);
  // Lit AND charged: the Design view runs it, Fly it says in words that it cannot yet.
  await ev(`window.sandbox.design()`);
  const litOn = await ev(`window.sandbox.set({afterburner: 1})`, 60000), litOnFly = await ev(`window.sandbox.fly({})`, 60000);
  const coolLit = await ev(`(({afterburner: a, cooling: c}) => ({mode: a && a.mode, fab: a && a.f_ab, air: c && c.total, box: !document.getElementById('fly-cool-card').hidden}))(window.sandbox.last)`);
  check('a_charged_afterburner_runs_on_design_and_on_fly_it', litOn === 'ran' && litOnFly === 'ran'
        && coolLit.mode === 'lit' && coolLit.fab > 0 && coolLit.air > 0 && coolLit.box, JSON.stringify([litOn, litOnFly, coolLit]));
  // The tiles stand beside the same engine unlit: held at its dry size the lit engine makes less thrust, by the rule more, and the rows' air is shown.
  const litRead = async p => { await ev(`window.sandbox.fly(${JSON.stringify(p)})`, 60000);
    return ev(`(() => { const r = window.sandbox.last, a = r.afterburner; return a ? [r.thrust / a.dry.thrust, a.a8_ratio, document.getElementById('v-ab-a8').textContent,
      r.stations.some(x => x.label === '7'), document.querySelector('#out').textContent.includes('NaN')] : null; })()`); };
  const litHeld = await litRead({ab: 'lit', a8_match: 0, a8_ratio: 1}), litRule = await litRead({ab: 'lit', a8_match: 1});
  check('a_cooled_afterburner_needs_its_nozzle_opened', litHeld && litRule && litHeld[0] < 1 && litRule[0] > 1.2 && litHeld[1] === 1 && litRule[1] > 1.1
        && litRule[2] === String(+litRule[1].toFixed(3)) && litRule[3] && !litRule[4], JSON.stringify([litHeld, litRule]));
  if (process.env.SANDBOX_SHOTS) { await shot('fly-cooled-lit'); await shot('fly-cooled-lit-phone', 390); }
  await ev(`window.sandbox.design()`);
  await ev(`window.sandbox.set({afterburner: 0})`, 60000);
  await ev(`window.sandbox.design()`);
  await ev(`window.sandbox.set({cooling: 0, cool_stages: 3, gas: ${JSON.stringify(first.settings.gas)}})`, 60000);
  check('switching_the_charge_off_restores_the_opening_design', JSON.stringify(await ev('window.sandbox.last')) === JSON.stringify(first)
        && await ev(`document.getElementById('fly-cool-card').hidden && document.getElementById('bn-nozzle-cool').hidden`), 'differs');

  // 17b. RUNG 112: the cooling air charged on Fly it (one shaft, then the opening two), and D46 -- on the equilibrium gas the chosen point only,
  // the whole line when it is asked for, that line on its own worker, stopped when the choice goes back.
  await ev(`window.sandbox.set({pi_f: 1})`);
  const coolState = await ev(`window.sandbox.fly({cooling: 'reset', gas: 'perfect', Tt4: 1300})`, 60000);
  const [coolNat, cool2Nat] = [true, false].map(one => readFileSync(nativeTxt, 'utf8').split(/\r?\n/).map(l => l.split('\t')).filter(l => l.length === 2)
    .map(([q, r]) => [JSON.parse(q), r]).find(([q]) => q.op === 'fly' && q.fly.cooling === 'reset' && q.fly.gas === 'perfect' && q.fly.Tt4 === 1300
                                                  && (q.fly.design.pi_f === 1) === one));
  const coolGap = coolNat ? close(await ev('window.sandbox.last'), JSON.parse(coolNat[1])) : 'no native reply';
  const coolCard = await ev(`[document.getElementById('fly-cool-card').hidden, document.getElementById('fly-cool-table').tBodies[0].rows.length, document.getElementById('fly-cool-line-row').hidden]`);
  check('the_cooled_engine_flies_and_shows_every_row', coolState === 'ran' && !coolGap && JSON.stringify(coolCard) === '[false,6,true]',
        JSON.stringify([coolState, coolGap, coolCard]));
  const prog = `document.getElementById('map-progress').textContent`;
  await ev(`window.sandbox.fly({gas: 'equilibrium'})`, 60000);
  const pointOnly = await waitFor(`/no running line/.test(${prog})`);
  const pointChoice = await ev(`[document.getElementById('fly-cool-line-row').hidden, document.getElementById('fly-cool_line').value]`);
  check('on_the_equilibrium_gas_the_cooled_engine_shows_its_point_only', pointOnly && JSON.stringify(pointChoice) === '[false,"point"]',
        JSON.stringify([await ev(prog), pointChoice]));
  await ev(`(e => { e.value = 'full'; e.dispatchEvent(new Event('change')); })(document.getElementById('fly-cool_line'))`);
  const lineRuns = await waitFor(`/running line: ([2-9]|1[0-7]) of 17/.test(${prog})`, 90000);
  await ev(`(e => { e.value = 'point'; e.dispatchEvent(new Event('change')); })(document.getElementById('fly-cool_line'))`);
  check('the_whole_line_runs_when_chosen_and_stops_when_not', lineRuns && await waitFor(`/no running line/.test(${prog})`, 60000), await ev(prog));
  await ev(`window.sandbox.design()`);
  await ev(`window.sandbox.set({pi_f: ${piF0}})`);
  const cool2State = await ev(`window.sandbox.fly({cooling: 'reset', gas: 'perfect', Tt4: 1300})`, 60000);
  const cool2Gap = cool2Nat ? close(await ev('window.sandbox.last'), JSON.parse(cool2Nat[1])) : 'no native reply';
  const cool2Card = await ev(`[document.getElementById('fly-cool-card').hidden, document.getElementById('fly-cool-table').tBodies[0].rows.length, document.getElementById('fly-cool-two').hidden, document.getElementById('fly-cooling').disabled]`);
  check('the_cooled_two_shaft_engine_flies_and_shows_every_row', cool2State === 'ran' && !cool2Gap && JSON.stringify(cool2Card) === '[false,6,false,false]',
        JSON.stringify([cool2State, cool2Gap, cool2Card]));
  // 17h. RUNG 112 part 6: the slam on the cooled engine -- both modes match native on two shafts and on one; re-set air holds
  // the metal, the two cooling quantities draw, and they go away with the switch.
  const natSlam = (piF1, m) => { const l = readFileSync(nativeTxt, 'utf8').split(/\r?\n/).filter(x => x.startsWith('{"op":"slam"')).map(x => x.split('\t')).map(([q, r]) => [JSON.parse(q).slam, r])
    .find(([q]) => q.fly && q.fly.cooling === 'reset' && q.fly.gas === 'thermally_perfect' && q.from === 1100 && q.to === 1500 && q.mode === m && (q.fly.design.pi_f === 1) === piF1);
    return l ? JSON.parse(l[1]) : null; };
  const coolSlam = async piF1 => {
    await ev(`window.sandbox.fly({gas: 'thermally_perfect', cooling: 'reset', Tt4: 1500})`, 60000);
    await ev(`window.sandbox.slam({from: 1100, ramp: 0.5, settle: 1, mode: 'both'})`, 120000);
    const runs = await ev('window.sandbox.slamRuns()');
    return [close(runs.temperature, natSlam(piF1, 'temperature')), close(runs.fuel, natSlam(piF1, 'fuel')),
            Math.max(...runs.fuel.Tt4) > 1550, Math.max(...runs.fuel.cooling.over) < 0.1, runs.fuel.cooling.air.length === runs.fuel.s.length];
  };
  const slam2 = await coolSlam(false);
  await ev(`document.getElementById('q-over').click()`);
  const slamCard = await ev(`[document.getElementById('q-air').hidden, document.getElementById('slam-cool-note').hidden, document.getElementById('slam-chart').innerHTML.includes("metal's limit"),
    document.getElementById('slam-chart').innerHTML.includes('NaN') || /0\\.0\\d</.test(document.getElementById('slam-chart').innerHTML), /Most cooling air taken/.test(document.getElementById('slam-table').textContent), /at its limit/.test(document.getElementById('slam-table').textContent)]`);
  check('the_cooled_two_shaft_slam_matches_native_and_shows_its_air_and_metal', JSON.stringify(slam2) === '[null,null,true,true,true]' && JSON.stringify(slamCard) === '[false,false,true,false,true,true]',
        JSON.stringify([slam2, slamCard]));
  if (process.env.SANDBOX_SHOTS) { await shot('slam-cooled'); await shot('slam-cooled-phone', 390); }
  // RUNG 113: the rotors of the engine that slam marched, against the native reply; one τ in seconds on the axis, in the
  // table and in words; the shaft weights set to each its own (the native run at the derived ratio); a pin keeps its own τ.
  const isTwoF = f => f && f.gas === 'thermally_perfect' && f.design.pi_f === undefined;
  const natW = natFind(q => q.op === 'rotors' && isTwoF(q.fly) && q.fly.cooling === 'reset');
  const seen113 = () => ev(`(() => { const T = document.getElementById('slam-table').textContent, C = document.getElementById('slam-chart').innerHTML; return {
    w: window.sandbox.slamRotors(), ticks: document.querySelectorAll('#slam-chart .secs').length, chart: C.includes('in seconds'), cells: (T.match(/\\d \\(\\d[\\d.]* s\\)/g) || []).length,
    note: document.getElementById('slam-clock').textContent, knobs: document.getElementById('slam-in-seconds').textContent, row: document.getElementById('slam-weights-row').hidden }; })()`);
  // Three seconds cells, not six (two shafts and, since rung 114, the thrust): this run is 1.5 τ long, and with the temperature
  // commanded none of them reaches 90 % in it.
  const w1 = await seen113(), eW = natW ? close(w1.w, natW) : 'no native line';
  check('the_slams_rotors_match_native_and_its_time_reads_in_seconds', !eW && w1.ticks >= 3 && w1.chart && w1.cells === 3 && /One τ is 0\.372 s/.test(w1.note)
        && /with the shaft weights set to equal/.test(w1.note) && /real engines answer more slowly/.test(w1.note) && /τ is 0\.372 s/.test(w1.knobs) && w1.row === false, JSON.stringify([eW, w1]));
  await ev(`document.getElementById('pin').click()`);
  await ev(`window.sandbox.slam({weights: 'rotors'})`, 120000);
  const ownRuns = await ev('window.sandbox.slamRuns()');
  const natOwn = m => natFind(q => q.op === 'slam' && q.slam.weights === 'rotors' && isTwoF(q.slam.fly) && q.slam.fly.cooling === 'reset' && (q.slam.mode ?? 'temperature') === m);
  const eOwn = ['temperature', 'fuel'].map(m => { const n = natOwn(m); return n ? close(ownRuns[m], n) : 'no native line'; });
  const w2 = await seen113();
  check('the_shaft_weights_switch_runs_each_shaft_at_its_own_and_matches_native', JSON.stringify(eOwn) === '[null,null]' && ownRuns.fuel.two.rho === w1.w.rho && ownRuns.fuel.two.rho > 1.7
        && /runs at its own weight/.test(w2.note) && await ev(`document.getElementById('slam-weights').value === 'rotors' && window.sandbox.pins().slam.clock === window.sandbox.slamRotors().clock
          && document.getElementById('slam-chart').innerHTML.includes("low-pressure shaft's: 1.75 τ")`), JSON.stringify([eOwn, ownRuns.fuel.two && ownRuns.fuel.two.rho, w2.note]));
  if (process.env.SANDBOX_SHOTS) { await shot('slam-weights'); await shot('slam-weights-phone', 390); }
  await ev(`document.getElementById('unpin').click()`);
  await ev(`window.sandbox.slam({weights: 'equal'})`, 120000);
  await ev(`window.sandbox.fly({cooling: 'off'})`, 60000);
  check('the_cooling_quantities_leave_with_the_switch', await ev(`document.getElementById('q-air').hidden && document.getElementById('q-over').hidden && document.getElementById('slam-cool-note').hidden
    && document.getElementById('q-Tt4').getAttribute('aria-pressed') === 'true'`), 'still shown');
  await ev(`window.sandbox.design()`);
  await ev(`window.sandbox.set({pi_f: 1})`);
  await ev(`window.sandbox.fly({})`, 60000);
  const slam1 = await coolSlam(true);
  check('the_cooled_one_shaft_slam_matches_native', JSON.stringify(slam1) === '[null,null,true,true,true]', JSON.stringify(slam1));
  await ev(`window.sandbox.design()`);
  await ev(`window.sandbox.set({pi_f: ${piF0}})`);
  await ev(`window.sandbox.fly({cooling: 'reset', gas: 'equilibrium'})`, 60000);
  const line2 = await waitFor(`/K runs/.test(${prog})`, 90000);
  check('the_cooled_two_shaft_line_draws_itself_on_the_equilibrium_gas', line2 && await ev(`document.getElementById('fly-cool-line-row').hidden`), await ev(prog));
  await ev(`window.sandbox.design()`);

  // 17h. RUNG 112 (D14): THE PAGE OPENS CHARGED. On the bare address every view that can charge the cooling air opens doing
  // so, on the native run; Reset all brings that back; a link names its switch, and one that does not opens with it off.
  const goTo = async (hash, ready, ms = 120000) => {
    await s.send('Page.navigate', { url: 'about:blank' }); await sleep(200);
    const t = Date.now();
    await s.send('Page.navigate', { url: pathToFileURL(page).href + (hash ? '#' + encodeURIComponent(hash) : '') });
    const ok = await waitFor(`window.sandbox && window.sandbox.view && saveAddress.ready && window.sandbox.last && (${ready})`, ms);
    return ok ? Date.now() - t : 0;
  };
  const natAll = readFileSync(nativeTxt, 'utf8').split(/\r?\n/).filter(l => l.startsWith('{')).map(l => l.split('\t'));
  // The native reply to the page's own opening request: every key the native one names has the page's value, its cooling switch
  // included (what it leaves out is the model's default, as on the page's opening).
  const natLike = (op, key, want) => { const l = natAll.find(([q]) => { if (!q.startsWith(`{"op":"${op}"`)) return false;
    const r = JSON.parse(q)[key]; return !!r && r.cooling === want.cooling && !close(want, r); }); return l ? JSON.parse(l[1]) : null; };
  const times = {};
  times.design = await goTo('', `window.sandbox.state === 'ran'`);
  const oD = await ev('window.sandbox.last'), oHash = await ev('location.hash');
  check('the_page_opens_with_the_cooling_air_charged_and_a_plain_address', times.design > 0 && !close(oD, natRun({ cooling: 1 })) && oHash === ''
        && await ev(`document.getElementById('cooling-on').checked`), JSON.stringify([close(oD, natRun({ cooling: 1 })), oHash]));
  await ev(`window.sandbox.set({cooling: 0, pi_c: 12})`, 30000); await ev(`document.getElementById('reset').click()`);
  await waitFor(`window.sandbox.state === 'ran' && window.sandbox.last.settings.pi_c === 10`);
  check('reset_brings_back_the_charged_opening', JSON.stringify(await ev('window.sandbox.last')) === JSON.stringify(oD), 'differs');
  const enter = async (v, ready) => { const t = Date.now(); await ev(`document.getElementById('mode-${v}').click()`);
    const ok = await waitFor(`window.sandbox.view() === '${v}' && (${ready})`, 120000); times[v] = ok ? Date.now() - t : 0; return ok; };
  const oE = await enter('engine', `window.sandbox.engState === 'done'`) && await ev(`engCut.real`);
  await enter('burner', `window.sandbox.bnLast`);
  const oB = await waitFor(`window.sandbox.bnLast && window.sandbox.bnLast.air`, 60000) && await ev('window.sandbox.bnLast.air');
  const oBn = natLike('burner_air', 'settings', await ev('S'));
  await ev(`window.sandbox.design()`);
  const oF = await enter('fly', `window.sandbox.state === 'ran' && window.sandbox.last.two && window.sandbox.slamState === 'done'`)
    && await ev(`[F.cooling, window.sandbox.last.two.nu_fan, window.sandbox.last.cooling.total, !!window.sandbox.slamRuns().fuel.cooling, window.sandbox.last.cooling.design_total]`);
  const oFl = await ev('window.sandbox.last');
  const oFn = natLike('fly', 'fly', await ev('F'));
  const oS = await enter('blades', `window.sandbox.state === 'ran' && window.sandbox.last.lp && window.sandbox.lever === 9`) && await ev('window.sandbox.last');
  const oSn = natLike('blade_size', 'blades', await ev('B'));
  const oC = await enter('controls', `window.sandbox.ctlState === 'done' && window.sandbox.last.controls`) && await ev('window.sandbox.last');
  const oEn = natFor('cutaway', { cooling: 1 });
  check('every_view_opens_charged', oE && oE.run.cooling && !!oEn && !close(oE, oEn) && !!oB && !!oBn && !close(oB, oBn.air ?? oBn)
        && oF && oF[0] === 'reset' && Math.abs(oF[1] - 1) < 1e-5 && Math.abs(oF[2] - oF[4]) < 1e-5 && oF[3] && !!oFn && !close(oFl, oFn)
        && !!oSn && !close(oS, oSn) && !close(oC, ctlCooled.reply),
        JSON.stringify([oEn ? close(oE, oEn) : 'no native cutaway', oB, oBn && close(oB, oBn.air ?? oBn), oF, oFn ? close(oFl, oFn) : 'no native fly', oSn && close(oS, oSn), close(oC, ctlCooled.reply)]));
  console.log('  openings, ms: ' + JSON.stringify(times));
  // Links. An old one names no switch: off, and the numbers are that setup's (a Design link used to show the opening's).
  const says = [];
  for (const [v, body, ready, read] of [
    ['design', { design: { pi_c: 20 } }, `window.sandbox.state === 'ran'`, `[window.sandbox.last.settings.pi_c === 20, !window.sandbox.last.cooling, S.cooling === 0]`],
    ['engine', { design: { pi_c: 20 } }, `window.sandbox.view() === 'engine' && window.sandbox.engState === 'done'`, `[Math.abs(engCut.real.run.settings.pi_c - 20) < 1e-9, !engCut.real.run.cooling, S.cooling === 0]`],
    ['burner', { burner: { phi_p: 1.5 } }, `window.sandbox.bnLast && window.sandbox.bnLast.burner.phi_p === 1.5`, `[!window.sandbox.bnLast.air, S.cooling === 0]`],
    ['fly', { fly: { Tt4: 1300 } }, `window.sandbox.last.fly && window.sandbox.last.fly.Tt4 === 1300`, `[!window.sandbox.last.cooling, F.cooling === 'off', F.design.cooling === 0]`],
    ['blades', { blades: { Tt4: 1450 } }, `window.sandbox.last.lp && window.sandbox.last.blades.Tt4 === 1450`, `[!window.sandbox.last.cooling, B.cooling === 'off', S.cooling === 1]`],
    ['controls', { controls: { ramp: 1 } }, `window.sandbox.ctlState === 'done' && window.sandbox.last.controls.ramp === 1`, `[!window.sandbox.last.cooling, C.cooling === 'off', S.cooling === 1]`],
  ]) {
    const ok = await goTo(JSON.stringify({ view: v, ...body }), `window.sandbox.view() === '${v}' && ${ready}`);
    const got = ok && await ev(read), hash = ok && await ev(`(async () => { document.getElementById('copy-link').click(); await new Promise(r => setTimeout(r, 300)); return decodeURIComponent(location.hash.slice(1)); })()`);
    const key = ['blades', 'controls'].includes(v) ? v : 'design', named = hash && (JSON.parse(hash)[key] || {}).cooling;
    if (!ok || !got.every(x => x) || !(named === 0 || named === 'off')) says.push([v, ok, got, hash]);
  }
  check('an_old_link_opens_cooled_for_free_in_every_view', says.length === 0, JSON.stringify(says));
  // A link made now to a view with its own engine leaves the Design engine at its opening: charged.
  const kept = await goTo('{"view":"controls","controls":{"ramp":1,"cooling":"reset"}}', `window.sandbox.view() === 'controls' && window.sandbox.ctlState === 'done' && window.sandbox.last.controls.ramp === 1`);
  const keptC = await ev(`[!!window.sandbox.last.cooling, S.cooling]`); await ev(`window.sandbox.design()`);
  check('a_new_controls_link_leaves_the_design_charged', kept && JSON.stringify(keptC) === '[true,1]', JSON.stringify(keptC));

  // 18. Nothing threw on the page along the way.
  const thrown = s.events.filter(e => e.method === 'Runtime.exceptionThrown').map(e => e.params.exceptionDetails?.exception?.description || e.params.exceptionDetails?.text);
  check('no_uncaught_errors_on_the_page', thrown.length === 0, thrown.join(' | ').slice(0, 400));

  s.ws.close();
} catch (e) {
  check('browser_session', false, e.message);
} finally {
  // Close through its OWN port, on success AND failure.
  if (version) {
    try { const b = session(version.webSocketDebuggerUrl); await b.opened; b.send('Browser.close'); } catch {}
  }
}
for (let i = 0; i < 30 && chrome.exitCode === null; i++) await sleep(100);
if (chrome.exitCode === null) {
  console.log(`Chrome survived Browser.close; taskkill by its PID ${chrome.pid}`);
  try { execFileSync('taskkill', ['/F', '/PID', String(chrome.pid), '/T']); } catch {}
}
// The launcher PID can exit while the browser it started lives on (seen 2026-10-06), so the exit
// code alone proves nothing. Look for any process still carrying THIS run's unique profile path.
// It is never killed here: it is reported, loudly, for a person to close by its PID.
// Chrome's helpers drain AFTER the browser process exits, and under the full gate's load that
// took longer than a fixed 0.5 s (2026-10-07: eleven helpers listed, all gone a minute later). So
// look until the list is empty, and fail only if it is still not empty after 15 s.
let leftovers = '';
for (let t = 0; t < 15000; t += 500) {
  await sleep(500);
  try {
    leftovers = execFileSync('powershell', ['-NoProfile', '-Command',
      `Get-CimInstance Win32_Process -Filter "Name='chrome.exe'" | Where-Object { $_.CommandLine -like '*${PROFILE.split('\\').pop()}*' } | ForEach-Object { $_.ProcessId }`],
      { encoding: 'utf8' }).trim();
  } catch (e) { leftovers = 'could not list processes: ' + e.message; }
  if (leftovers === '') break;
}
check('chrome_left_nothing_running', leftovers === '', `still running with this run's profile, PIDs: ${leftovers.replace(/\s+/g, ' ')}`);
console.log(`test result: ${failed ? 'FAILED' : 'ok'}. ${passed} passed; ${failed} failed; 0 ignored`);
process.exit(failed ? 1 : 0);
