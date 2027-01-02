//! RUNG 118, the chart alone — A COMPRESSOR CHART MADE OF READINGS, in place of rung 32's formula.
//!
//! Anchor: `docs/plans/rung118-anchor-measured-charts.md`. An engine reads it through
//! `ComponentMap::try_read` (the two-shaft steady engines) and, in a slam, through `crate::chart_forward`, which reads it along its lines.
//!
//! # The equations
//!
//! Rung 32's coordinates, each referred to one reading on the fastest line (the reading the engine's design point is put at):
//!
//! ```text
//! m = flow / flow_ref       n = speed / speed_ref       φ = m/n
//! ψ = (τ−1)/(τ−1)_ref / n²                              blades turning n times as fast do n² times the work
//! δη = η − η_ref                                        the engine keeps its own design efficiency
//! ```
//!
//! A line is its readings in order, from stall (`β` = 0) to the last one (`β` = 1), joined by straight pieces; `β` is the
//! distance along the line, each axis scaled by the line's own range. Between two lines everything is straight in `n` at equal
//! `β`: equal `φ` will not do, because one line may already have ended there.
//!
//! # The inversion
//!
//! An engine hands over a flow `m` and a rise `ψn²` and asks for the speed. In one cell (two neighbouring lines, one piece of
//! `β`) the chart at a given `n` is a straight segment, and the point `(m/n, rise/n²)` is on it where a cross product is zero:
//! a search in `n` alone, which a vertical (choked) line does not upset. [`MeasuredChart::places`] returns EVERY answer;
//! [`MeasuredChart::find`] refuses, in words, unless there is exactly one. The fan never has two. 74A has two in one corner, the last
//! 6 % of its lines between 95 and 100 % speed, where the digitised readings step back by about the plot's own reading error.
//!
//! # Nothing outside the tests
//!
//! Slower than the slowest line, faster than the fastest, left of stall or past a line's last reading there is no answer, only
//! the name of the edge that was crossed.
//!
//! An engine's search passes through points that are not its answer, and some lie outside. For those alone
//! [`MeasuredChart::trial`] has a stand-in that joins the chart's edge without a step; the finished point is asked of
//! [`MeasuredChart::find`] again, so a stand-in is never an answer.

use std::sync::OnceLock;

use crate::gas::Abort;

/// Room at the chart's edges for rounding.
const EDGE: f64 = 1e-7;
/// Room beyond the fastest line, where every engine's design point sits: the cooled engine's own loops close it only to 2e-6.
const TOP: f64 = 1e-5;
/// Room beyond the fastest line for a slam's instants, the line's shape kept: how far apart the speeds of one line's own readings are (the
/// fan's "100 %" line was read at 100.1 to 100.4 %).
const OVER: f64 = 0.003;
/// Steps per cell in [`zeros`].
const CUTS: usize = 8;

/// One reading, in the chart's own coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Node {
    pub beta: f64,
    pub phi: f64,
    pub psi: f64,
    pub deta: f64,
}

/// The readings of one speed, from stall to the last one.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub n: f64,
    pub nodes: Vec<Node>,
}

/// A point of the chart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub n: f64,
    pub beta: f64,
    pub phi: f64,
    pub psi: f64,
    pub deta: f64,
}

impl Place {
    /// The flow, over the reference reading's.
    pub fn m(&self) -> f64 { self.phi * self.n }
    /// `(τ−1)/(τ−1)_ref`.
    pub fn rise(&self) -> f64 { self.psi * self.n * self.n }
}

/// How 74A's efficiency readings (a second plot) are matched to its pressure readings (D5).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pairing {
    /// The shipped one: the same flow, the same order along the line, and the same length along it where flow cannot tell readings
    /// apart (the vertical end). See [`pair`].
    Both,
    /// By length along the line alone: the anchor's first choice, dropped because it pairs readings up to 1.4 kg/s apart.
    Length,
    /// By flow alone: nothing tells the readings of a vertical end apart.
    Flow,
}

/// What one reading is before it is referred to anything.
#[derive(Clone, Copy, Debug)]
struct Raw { speed: f64, flow: f64, rise: f64, eta: f64 }

/// A compressor chart read off a test. See the module's header.
#[derive(Clone, Debug, PartialEq)]
pub struct MeasuredChart {
    pub name: &'static str,
    /// Slowest first.
    pub lines: Vec<Line>,
    /// For each gap between two lines, every `β` at which either has a reading, with both lines there.
    cells: Vec<Vec<(f64, Node, Node)>>,
}

fn mix(a: f64, b: f64, w: f64) -> f64 { if w == 0.0 { a } else if w == 1.0 { b } else { a + w * (b - a) } }

/// Distance along a polyline from 0 to 1, each axis scaled by its own range.
fn along(x: &[f64], y: &[f64]) -> Vec<f64> {
    let range = |v: &[f64]| {
        let (lo, hi) = v.iter().fold((f64::MAX, f64::MIN), |(l, h), &a| (l.min(a), h.max(a)));
        if hi > lo { hi - lo } else { 1.0 }
    };
    let (rx, ry) = (range(x), range(y));
    let mut s = vec![0.0];
    for i in 1..x.len() {
        let (dx, dy) = ((x[i] - x[i - 1]) / rx, (y[i] - y[i - 1]) / ry);
        s.push(s[i - 1] + (dx * dx + dy * dy).sqrt());
    }
    let all = s[s.len() - 1];
    for v in s.iter_mut() { *v /= all; }
    s
}

/// Where each of `p`'s readings (flow, length) falls on the other plot's line, as a length along it: 74A's two plots show the same
/// test, so the flow must agree to the plots' reading error (0.1 kg/s). On the vertical end, where it always does, the length along
/// the line decides, loosely (0.1 of it). The places may not run backwards, so all are chosen together, over 1000 steps of the line.
fn pair(p: &[(f64, f64)], flow: &[f64], length: &[f64]) -> Vec<f64> {
    const STEPS: usize = 1000;
    let here: Vec<(f64, f64)> = (0..=STEPS).map(|j| j as f64 / STEPS as f64).map(|b| (b, straight(length, flow, b))).collect();
    // best[i][j]: the least total miss of readings 0..=i with reading i at step j or before, and the step that gives it.
    let mut best: Vec<Vec<(f64, usize)>> = Vec::new();
    for &(m, b) in p {
        let mut low = (f64::MAX, 0);
        let row = here.iter().enumerate().map(|(j, &(s, q))| {
            let before = best.last().map_or(0.0, |r: &Vec<(f64, usize)>| r[j].0);
            let miss = before + ((q - m) / 0.1).powi(2) + ((s - b) / 0.1).powi(2);
            if miss < low.0 { low = (miss, j); }
            low
        }).collect();
        best.push(row);
    }
    let mut j = STEPS;
    let mut out: Vec<f64> = best.iter().rev().map(|r| { j = r[j].1; here[j].0 }).collect();
    out.reverse();
    out
}

/// `y` at `x0` on straight pieces; held at the ends.
fn straight(x: &[f64], y: &[f64], x0: f64) -> f64 {
    if x0 <= x[0] { return y[0]; }
    for i in 1..x.len() {
        if x0 <= x[i] { return mix(y[i - 1], y[i], (x0 - x[i - 1]) / (x[i] - x[i - 1])); }
    }
    y[y.len() - 1]
}

/// Every zero of `g` on `[from, to]`, two close together included: where `g` dips towards zero without crossing between two steps,
/// the dip's own bottom is looked at.
fn zeros(g: impl Fn(f64) -> f64, from: f64, to: f64) -> Vec<f64> {
    let mut at: Vec<(f64, f64)> = (0..=CUTS).map(|i| from + (to - from) * i as f64 / CUTS as f64).map(|w| (w, g(w))).collect();
    let mut dips = Vec::new();
    for i in 0..at.len() {
        let (a, b) = (at[i.max(1) - 1], at[(i + 1).min(CUTS)]);
        let side = at[i].1.signum();
        if a.1 * side <= 0.0 || b.1 * side <= 0.0 || at[i].1.abs() > a.1.abs().min(b.1.abs()) { continue; }
        let (mut lo, mut hi) = (a.0, b.0);
        for _ in 0..60 {
            let (p, q) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
            if g(p) * side < g(q) * side { hi = q } else { lo = p }
        }
        let w = 0.5 * (lo + hi);
        if g(w) * side <= 0.0 { dips.push((w, g(w))); }
    }
    at.extend(dips);
    at.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<f64> = at.iter().filter(|a| a.1 == 0.0).map(|a| a.0).collect();
    for v in at.windows(2).filter(|v| v[0].1 * v[1].1 < 0.0) {
        let (mut lo, mut hi, side) = (v[0].0, v[1].0, v[0].1.signum());
        for _ in 0..60 {
            let mid = 0.5 * (lo + hi);
            if g(mid) * side > 0.0 { lo = mid } else { hi = mid }
        }
        out.push(0.5 * (lo + hi));
    }
    out
}

impl Line {
    /// The line at `β`.
    pub fn at(&self, beta: f64) -> Node {
        let k = self.nodes.partition_point(|a| a.beta < beta).clamp(1, self.nodes.len() - 1);
        let (a, b) = (self.nodes[k - 1], self.nodes[k]);
        let w = ((beta - a.beta) / (b.beta - a.beta)).clamp(0.0, 1.0);
        Node { beta, phi: mix(a.phi, b.phi, w), psi: mix(a.psi, b.psi, w), deta: mix(a.deta, b.deta, w) }
    }
}

impl MeasuredChart {
    /// A chart from `(n, readings)`, each reading `(φ, ψ, δη)` from stall on, slowest line first. Gate 5 samples a formula through it.
    pub fn from_lines(name: &'static str, lines: Vec<(f64, Vec<(f64, f64, f64)>)>) -> Self {
        let lines: Vec<Line> = lines.into_iter().map(|(n, pts)| {
            assert!(pts.len() >= 2, "{name}: a line needs two readings");
            let (x, y): (Vec<f64>, Vec<f64>) = pts.iter().map(|p| (p.0, p.1)).unzip();
            let nodes = along(&x, &y).into_iter().zip(&pts)
                .map(|(beta, p)| Node { beta, phi: p.0, psi: p.1, deta: p.2 }).collect();
            Line { n, nodes }
        }).collect();
        assert!(lines.len() >= 2 && lines.windows(2).all(|w| w[0].n < w[1].n), "{name}: two lines or more, slowest first");
        let cells = lines.windows(2).map(|w| {
            let mut betas: Vec<f64> = w[0].nodes.iter().chain(&w[1].nodes).map(|a| a.beta).collect();
            betas.sort_by(f64::total_cmp);
            betas.dedup();
            betas.into_iter().map(|b| (b, w[0].at(b), w[1].at(b))).collect()
        }).collect();
        Self { name, lines, cells }
    }

    /// Readings to coordinates. A reading's `φ` and `ψ` use its OWN speed; the line's `n` is its readings' mean, and the line
    /// holding the reference reading is `n` = 1, so that the reference sits exactly at (1, 1, 1).
    fn from_raw(name: &'static str, groups: &[Vec<Raw>], r: Raw) -> Self {
        let mut lines: Vec<(f64, Vec<(f64, f64, f64)>)> = groups.iter().map(|g| {
            let top = g.iter().any(|a| a.flow == r.flow && a.speed == r.speed);
            let n = if top { 1.0 } else { g.iter().map(|a| a.speed).sum::<f64>() / g.len() as f64 / r.speed };
            (n, g.iter().map(|a| {
                let s = a.speed / r.speed;
                (a.flow / r.flow / s, a.rise / r.rise / (s * s), a.eta - r.eta)
            }).collect())
        }).collect();
        lines.sort_by(|a, b| a.0.total_cmp(&b.0));
        Self::from_lines(name, lines)
    }

    /// NASA's two-stage fan (TP-1493), tabulated. Design point at reading 1426.
    pub fn fan() -> &'static Self {
        static C: OnceLock<MeasuredChart> = OnceLock::new();
        C.get_or_init(|| {
            let mut groups: Vec<(String, Vec<Raw>)> = Vec::new();
            let mut r = None;
            for c in rows(include_str!("../data/nasa_two_stage_fan.tsv")) {
                let a = Raw { speed: num(c[6]), flow: num(c[5]), rise: num(c[3]) - 1.0, eta: num(c[4]) };
                if c[1] == "1426" { r = Some(a); }
                match groups.last_mut() {
                    Some(g) if g.0 == c[0] => g.1.push(a),
                    _ => groups.push((c[0].to_string(), vec![a])),
                }
            }
            let groups: Vec<Vec<Raw>> = groups.into_iter().map(|g| g.1).collect();
            Self::from_raw("NASA two-stage fan", &groups, r.expect("reading 1426"))
        })
    }

    /// The first three stages of NASA's 74A (TP-2597), digitised. Design point at 29.36 kg/s, pressure ratio 4.357.
    pub fn core() -> &'static Self {
        static C: OnceLock<MeasuredChart> = OnceLock::new();
        C.get_or_init(|| Self::core_paired(Pairing::Both))
    }

    /// [`Self::core`] under any pairing of its two plots.
    pub fn core_paired(pairing: Pairing) -> Self {
        // (speed, [flow, pressure ratio], [flow, efficiency])
        let mut by: Vec<(f64, [Vec<f64>; 2], [Vec<f64>; 2])> = Vec::new();
        let mut stall = Vec::new();
        for c in rows(include_str!("../data/nasa_74a_three_stage.tsv")) {
            let (speed, x, y) = (num(c[0]), num(c[2]), num(c[3]));
            if c[1] == "stall" { stall.push((speed, x, y)); continue; }
            if !by.iter().any(|g| g.0 == speed) { by.push((speed, Default::default(), Default::default())); }
            let g = by.iter_mut().find(|g| g.0 == speed).unwrap();
            let t = if c[1] == "pr" { &mut g.1 } else { &mut g.2 };
            t[0].push(x);
            t[1].push(y);
        }
        for (speed, x, y) in stall {
            let g = by.iter_mut().find(|g| g.0 == speed).expect("a stall row's own line");
            g.1[0].insert(0, x);
            g.1[1].insert(0, y);
        }
        let mut r = None;
        let groups: Vec<Vec<Raw>> = by.iter().map(|(speed, p, e)| {
            let eta: Vec<f64> = match pairing {
                Pairing::Both => {
                    let s = along(&e[0], &e[1]);
                    let p: Vec<(f64, f64)> = p[0].iter().copied().zip(along(&p[0], &p[1])).collect();
                    pair(&p, &e[0], &s).iter().map(|&b| straight(&s, &e[1], b)).collect()
                }
                Pairing::Length => {
                    let s = along(&e[0], &e[1]);
                    along(&p[0], &p[1]).iter().map(|&b| straight(&s, &e[1], b)).collect()
                }
                Pairing::Flow => {
                    let mut xy: Vec<(f64, f64)> = e[0].iter().copied().zip(e[1].iter().copied()).collect();
                    xy.sort_by(|a, b| a.0.total_cmp(&b.0));
                    let (x, y): (Vec<f64>, Vec<f64>) = xy.into_iter().unzip();
                    p[0].iter().map(|&m| straight(&x, &y, m)).collect()
                }
            };
            (0..eta.len()).map(|i| {
                // The report plots pressure, not temperature: the rise is the pressure's ideal rise over the efficiency, γ 1.4.
                let a = Raw { speed: *speed, flow: p[0][i], rise: (p[1][i].powf(0.4 / 1.4) - 1.0) / eta[i], eta: eta[i] };
                if *speed == 100.0 && p[0][i] == 29.36 { r = Some(a); }
                a
            }).collect()
        }).collect();
        Self::from_raw("NASA 74A, first three stages", &groups, r.expect("29.36 kg/s on the 100 % line"))
    }

    /// The slowest and the fastest speed tested.
    pub fn speeds(&self) -> (f64, f64) { (self.lines[0].n, self.lines[self.lines.len() - 1].n) }

    /// The chart at `(β, n)`.
    pub fn at(&self, beta: f64, n: f64) -> Result<Place, Abort> {
        let (lo, hi) = self.speeds();
        if !(n >= lo - EDGE) { return Err(self.outside(format!("slower than the slowest speed tested (n {n:.3}, tested from {lo:.3})"))); }
        if !(n <= hi + TOP) { return Err(self.outside(format!("faster than the fastest speed tested (n {n:.3}, tested to {hi:.3})"))); }
        if !(0.0..=1.0).contains(&beta) { return Err(self.outside(format!("off the line's ends (beta {beta:.3})"))); }
        let k = self.lines.partition_point(|l| l.n < n).clamp(1, self.lines.len() - 1);
        let (a, b) = (&self.lines[k - 1], &self.lines[k]);
        let w = (n - a.n) / (b.n - a.n);
        let (p, q) = (a.at(beta), b.at(beta));
        Ok(Place { n, beta, phi: mix(p.phi, q.phi, w), psi: mix(p.psi, q.psi, w), deta: mix(p.deta, q.deta, w) })
    }

    /// The stall line at a speed: what rung 36 typed as one number.
    pub fn stall(&self, n: f64) -> Result<Place, Abort> { self.at(0.0, n) }

    /// The largest `φ` the blades pass at a speed.
    pub fn largest_phi(&self, n: f64) -> Result<f64, Abort> {
        self.at(0.0, n)?;
        let k = self.lines.partition_point(|l| l.n < n).clamp(1, self.lines.len() - 1);
        let w = (n - self.lines[k - 1].n) / (self.lines[k].n - self.lines[k - 1].n);
        Ok(self.cells[k - 1].iter().map(|c| mix(c.1.phi, c.2.phi, w)).fold(f64::MIN, f64::max))
    }

    /// EVERY point of the chart with this flow and this rise, slowest first. More than one means the chart does not say which.
    pub fn places(&self, m: f64, rise: f64) -> Vec<Place> {
        let mut out: Vec<Place> = Vec::new();
        for (p, _) in self.hits(m, rise, true) {
            // Two cells share an edge: one answer, not two.
            if !out.iter().any(|o| (o.n - p.n).abs() < 1e-6 && (o.phi - p.phi).abs() < 1e-6 && (o.psi - p.psi).abs() < 1e-6) {
                out.push(p);
            }
        }
        out.sort_by(|a, b| a.n.total_cmp(&b.n));
        out
    }

    /// Each cell's answers, and how far outside its cell each one is (within [`EDGE`]), as a share of the cell. `held`: put back on
    /// the cell's own edge, as an answer is; else left where the cell's straight pieces carry on to, so that nothing steps.
    fn hits(&self, m: f64, rise: f64, held: bool) -> Vec<(Place, f64)> {
        let mut out: Vec<(Place, f64)> = Vec::new();
        for (k, cells) in self.cells.iter().enumerate() {
            let (n0, n1) = (self.lines[k].n, self.lines[k + 1].n);
            let room = EDGE / (n1 - n0);
            for c in cells.windows(2) {
                let ((b0, a0, a1), (b1, c0, c1)) = (c[0], c[1]);
                // Not in this cell's box: flow and rise both grow with n, φ and ψ.
                let least = |f: fn(&Node) -> f64| f(&a0).min(f(&a1)).min(f(&c0)).min(f(&c1));
                let most = |f: fn(&Node) -> f64| f(&a0).max(f(&a1)).max(f(&c0)).max(f(&c1));
                let pad = 1e-5;
                if m < n0 * least(|a| a.phi) - pad || m > n1 * most(|a| a.phi) + pad
                    || rise < n0 * n0 * least(|a| a.psi) - pad || rise > n1 * n1 * most(|a| a.psi) + pad { continue; }
                let seg = |w: f64| {
                    let n = n0 + w * (n1 - n0);
                    (n, mix(a0.phi, a1.phi, w), mix(a0.psi, a1.psi, w), mix(c0.phi, c1.phi, w), mix(c0.psi, c1.psi, w))
                };
                let g = |w: f64| {
                    let (n, px, py, qx, qy) = seg(w);
                    (m / n - px) * (qy - py) - (rise / (n * n) - py) * (qx - px)
                };
                let mut keep = |w: f64| {
                    let (n, px, py, qx, qy) = seg(w);
                    let (dx, dy) = (qx - px, qy - py);
                    let s = ((m / n - px) * dx + (rise / (n * n) - py) * dy) / (dx * dx + dy * dy);
                    let slack = EDGE / (dx * dx + dy * dy).sqrt();
                    if !(s >= -slack && s <= 1.0 + slack) { return; }
                    let off = f64::max((-s).max(s - 1.0), (-w).max(w - 1.0)).max(0.0);
                    let s = if held { s.clamp(0.0, 1.0) } else { s };
                    let p = Place {
                        n, beta: mix(b0, b1, s), phi: mix(px, qx, s), psi: mix(py, qy, s),
                        deta: mix(mix(a0.deta, a1.deta, w), mix(c0.deta, c1.deta, w), s),
                    };
                    out.push((p, off));
                };
                zeros(g, -room, 1.0 + room).into_iter().for_each(&mut keep);
            }
        }
        out
    }

    /// The one point with this flow and this rise (rung 32's inversion), or the reason there is none.
    pub fn find(&self, m: f64, rise: f64) -> Result<Place, Abort> {
        let all = self.places(m, rise);
        match all.as_slice() {
            [p] => Ok(*p),
            // Over the fastest line by an engine's rounding: the point on it, no more than `TOP` away.
            [] if self.trial(m, rise).n > self.speeds().1 && self.places(m * (1.0 - TOP), rise * (1.0 - 2.0 * TOP)).len() == 1 => Ok(self.trial(m, rise)),
            [] => Err(self.outside(format!("{} (flow {m:.3}, rise {rise:.3} of design)", self.edge(m, rise)))),
            _ => Err(Abort(format!("{}: {} speeds give flow {m:.3} and rise {rise:.3} of design (n {}): the test does not say which",
                self.name, all.len(), all.iter().map(|p| format!("{:.3}", p.n)).collect::<Vec<_>>().join(", ")))),
        }
    }

    /// The chart where it answers; outside it, a stand-in for a SEARCH's passing points (module header). Past stall or past the
    /// last reading: the line's end that gives this rise. Faster or slower than tested: the end line, its shape kept.
    pub fn trial(&self, m: f64, rise: f64) -> Place {
        // Smooth to rounding, edges and corners included: an engine's loops close to 1e-11, and its design point sits on a corner.
        let inside = self.hits(m, rise, false).into_iter().filter(|h| h.1 <= 1e-12).map(|h| h.0).min_by(|a, b| a.n.total_cmp(&b.n));
        if let Some(p) = inside { return p; }
        let (stall, last) = (self.end(0.0, rise), self.end(1.0, rise));
        if m <= stall.m() { return stall; }
        if m >= last.m() { return last; }
        // `φ = m/n`, `ψ = rise/n²`: as `n` moves, the point slides on `ψ = kφ²`; where that crosses the end line is its speed.
        let k = rise / (m * m);
        for (line, fast) in [(&self.lines[self.lines.len() - 1], true), (&self.lines[0], false)] {
            for w in line.nodes.windows(2) {
                let over = |b: f64| { let a = line.at(b); a.psi - k * a.phi * a.phi };
                let (mut lo, mut hi) = (w[0].beta, w[1].beta);
                let side = over(lo) > 0.0;
                if side == (over(hi) > 0.0) { continue; }
                for _ in 0..60 {
                    let mid = 0.5 * (lo + hi);
                    if (over(mid) > 0.0) == side { lo = mid } else { hi = mid }
                }
                let a = line.at(0.5 * (lo + hi));
                let n = m / a.phi;
                if (n > line.n) == fast { return Place { n, beta: a.beta, phi: a.phi, psi: a.psi, deta: a.deta }; }
            }
        }
        if m - stall.m() < last.m() - m { stall } else { last }
    }

    /// The chart read FORWARD, at a speed and a place on the line, carried on past its edges without a step for a search's passing points
    /// (`chart_forward`): `β` down to −1 (no flow, the stall end's rise), up to 2 (the last reading's flow, next to no rise); beyond the
    /// speeds tested the end line's shape.
    pub fn forward(&self, beta: f64, n: f64) -> Place {
        let (lo, hi) = self.speeds();
        let p = self.at(beta.clamp(0.0, 1.0), n.clamp(lo, hi)).unwrap();
        let (phi, psi) = if beta < 0.0 { (p.phi * (1.0 + beta), p.psi) } else if beta > 1.0 { (p.phi, p.psi * f64::max(2.0 - beta, 1e-3)) } else { (p.phi, p.psi) };
        Place { n, beta, phi, psi, deta: p.deta }
    }

    /// Whether a point read by [`Self::forward`] stands on the chart, or which edge it is beyond. Left of stall it has less flow than the
    /// stall end; past the last reading, less rise than that reading. A point of the chart has neither. Up to [`OVER`] above the fastest line
    /// counts as on it.
    pub fn within(&self, n: f64, phi: f64, rise: f64) -> Result<(), Abort> {
        let (top, held) = (self.speeds().1, f64::min(n, self.speeds().1));
        let held = if n <= top * (1.0 + OVER) { held } else { n };
        let (stall, last) = (self.at(0.0, held)?, self.at(1.0, held)?);
        let at = format!("(speed {n:.3}, flow {:.3}, rise {rise:.3} of design)", phi * n);
        if phi < stall.phi * (1.0 - EDGE) { return Err(self.outside(format!("past the stall line {at}"))); }
        if rise / (n * n) < last.psi * (1.0 - EDGE) { return Err(self.outside(format!("past the last reading, where the blades choke {at}"))); }
        Ok(())
    }

    /// Where a line's end (`β` 0 or 1) gives this rise, the end lines' shapes kept beyond the speeds tested.
    fn end(&self, beta: f64, rise: f64) -> Place {
        let (lo, hi) = self.speeds();
        let (a, b) = (self.at(beta, lo).unwrap(), self.at(beta, hi).unwrap());
        if rise <= a.rise() { return Place { n: (rise / a.psi).sqrt(), ..a }; }
        if rise >= b.rise() { return Place { n: (rise / b.psi).sqrt(), ..b }; }
        self.reach(beta, Place::rise, rise)
    }

    /// The speed at which a line's end reaches a value that grows with speed.
    fn reach(&self, beta: f64, f: fn(&Place) -> f64, v: f64) -> Place {
        let (mut a, mut b) = self.speeds();
        for _ in 0..60 {
            let n = 0.5 * (a + b);
            if f(&self.at(beta, n).unwrap()) < v { a = n } else { b = n }
        }
        self.at(beta, a).unwrap()
    }

    /// Which edge a point outside the chart is beyond.
    fn edge(&self, m: f64, rise: f64) -> &'static str {
        let (lo, hi) = self.speeds();
        let (end, stall) = (self.at(1.0, hi).unwrap(), self.at(0.0, hi).unwrap());
        let below = (self.at(0.0, lo).unwrap(), self.at(1.0, lo).unwrap());
        if m >= below.0.m() && m <= stall.m() && rise > self.reach(0.0, Place::m, m).rise() { return "past the stall line"; }
        if rise >= below.1.rise() && rise <= end.rise() && m > self.reach(1.0, Place::rise, rise).m() { return "past the last reading, where the blades choke"; }
        if rise > end.rise() && m > stall.m() || rise > stall.rise() { return "faster than the fastest speed tested"; }
        "slower than the slowest speed tested"
    }

    fn outside(&self, why: String) -> Abort { Abort(format!("outside NASA's test ({}): {why}", self.name)) }
}

/// The data rows of a committed table: no comments, no header.
fn rows(text: &'static str) -> Vec<Vec<&'static str>> {
    text.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()).skip(1).map(|l| l.trim_end().split('\t').collect()).collect()
}

fn num(s: &str) -> f64 { s.parse().unwrap_or_else(|_| panic!("not a number: {s}")) }
