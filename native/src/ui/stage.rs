//! What's drawn and moves by itself: the light on the tab bar, and Overview's charts. Each has a place here with its
//! drawing (a `LiveShape`), so a frame of motion draws it again and nothing else is built. Springs, so a new target
//! takes over from wherever it is. Nothing here runs once it's all at rest.

use std::cell::RefCell;
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::time::Duration;

use rune::{Color, El, Live, LiveShape, Shape, Tx, canvas_live};

use super::theme::Theme;
use crate::model::{Flow, Pace, Rings, Tag};

/// Quick and without a bounce.
const SNAP: (f32, f32) = (420.0, 41.0);
/// A chart growing in.
const GROW: (f32, f32) = (76.0, 17.4);

#[derive(Clone, Copy, Default)]
struct Spring {
    x: f32,
    v: f32,
}

impl Spring {
    fn at(x: f32) -> Spring {
        Spring { x, v: 0.0 }
    }

    /// A step towards `to`; whether it's still on its way. `near` is as good as there.
    fn step(&mut self, to: f32, dt: f32, (k, c): (f32, f32), near: f32) -> bool {
        if self.x == to && self.v == 0.0 {
            return false;
        }
        let n = (dt / 0.004).ceil().max(1.0);
        let h = dt / n;
        for _ in 0..n as usize {
            self.v += ((to - self.x) * k - self.v * c) * h;
            self.x += self.v * h;
        }
        if (to - self.x).abs() < near && self.v.abs() < near * 10.0 {
            *self = Spring::at(to);
            return false;
        }
        true
    }
}

pub fn hex(c: &str) -> Color {
    Color::srgb(u32::from_str_radix(c.trim_start_matches('#'), 16).unwrap_or(0x8a_8f93))
}

// ------------------------------------------------------------ The tab bar's light

#[derive(Default)]
struct Pill {
    drawing: LiveShape,
    l: Spring,
    r: Spring,
    /// How far it swells under a finger.
    swell: Spring,
    /// Where it's going, in keys; between two while a finger has it.
    to: f32,
    held: bool,
    cell: f32,
    h: f32,
    ink: Option<[Color; 2]>,
}

impl Pill {
    fn step(&mut self, dt: f32, still: bool) -> bool {
        let (l, r) = (self.to * self.cell, (self.to + 1.0) * self.cell);
        if still {
            (self.l, self.r, self.swell) = (Spring::at(l), Spring::at(r), Spring::at(0.0));
            self.draw();
            return false;
        }
        // The end in front is quick and the one behind it isn't, so it stretches on its way.
        let (quick, slow) = ((620.0, 46.0), (260.0, 30.0));
        let (a, b) = if self.held { (quick, quick) } else if l > self.l.x { (slow, quick) } else { (quick, slow) };
        let on = [self.l.step(l, dt, a, 0.15), self.r.step(r, dt, b, 0.15), self.swell.step(if self.held { 1.0 } else { 0.0 }, dt, SNAP, 0.01)];
        let on = on.contains(&true);
        self.draw();
        on
    }

    fn draw(&self) {
        let Some([face, rim]) = self.ink else { return };
        let grown = self.swell.x * 3.0;
        let (x, y, w, h) = (self.l.x - grown, 5.0 - grown, self.r.x - self.l.x + 2.0 * grown, self.h - 10.0 + 2.0 * grown);
        self.drawing.update(|s| s.rounded_rect([x, y, w, h], h / 2.0, rim).rounded_rect([x + 0.75, y + 0.75, w - 1.5, h - 1.5], h / 2.0 - 0.75, face));
    }
}

/// The light on the `to`th key. Keys are `cell` wide on a bar `h` tall.
pub fn pill(cell: f32, count: usize, h: f32, to: usize, ink: [Color; 2]) -> El {
    with(|st| {
        let p = &mut st.pill;
        let again = p.cell != cell || p.h != h;
        let inked = p.ink != Some(ink);
        (p.cell, p.h, p.ink) = (cell, h, Some(ink));
        if !p.held {
            p.to = to as f32;
        }
        if again {
            (p.l, p.r) = (Spring::at(p.to * cell), Spring::at((p.to + 1.0) * cell));
        }
        if again || inked {
            p.draw();
        }
        canvas_live(&p.drawing).key("bar-light").absolute(0.0, 0.0).size(cell * count as f32, h).inert().a11y_hidden()
    })
}

/// A finger has the light at `to` keys along; None lets go of it.
pub fn hold_pill(to: Option<f32>, tx: &mut Tx) {
    with(|st| {
        st.pill.held = to.is_some();
        if let Some(to) = to {
            st.pill.to = to;
        }
    });
    wake(tx);
}

// ------------------------------------------------------------ The rings

struct Arc {
    name: String,
    tag: Tag,
    ink: Color,
    to: [f32; 2],
    a: Spring,
    b: Spring,
    /// Brought forward.
    lit: Spring,
}

#[derive(Default)]
struct Ring {
    drawing: LiveShape,
    size: f32,
    slices: Vec<Arc>,
    tags: Vec<Arc>,
    grow: Spring,
    grown: bool,
    /// The rest step back.
    dim: Spring,
    focus: Option<String>,
    seen: u64,
}

const GAP: f32 = 0.014;

fn sector(c: f32, r0: f32, r1: f32, a0: f32, a1: f32) -> Vec<[f32; 2]> {
    let n = (((a1 - a0).abs() / 0.045).ceil() as usize).clamp(2, 160);
    let at = |r: f32, a: f32| [c + r * (a - PI / 2.0).cos(), c + r * (a - PI / 2.0).sin()];
    let go = |i: usize| a0 + (a1 - a0) * i as f32 / n as f32;
    (0..=n).map(|i| at(r1, go(i))).chain((0..=n).rev().map(|i| at(r0, go(i)))).collect()
}

impl Ring {
    fn set(&mut self, rings: &Rings, focus: Option<&str>, t: &Theme) -> bool {
        let total = rings.total.max(1) as f32;
        let mut moved = self.focus.as_deref() != focus;
        self.focus = focus.map(Into::into);
        let mut lay = |old: &mut Vec<Arc>, new: Vec<(String, Tag, i64, Color)>| {
            let mut from = 0.0;
            let mut out = vec![];
            for (name, tag, value, ink) in new {
                let to = [from, from + value as f32 / total * TAU];
                from = to[1];
                let arc = match old.iter().position(|a| a.name == name) {
                    Some(i) => {
                        let was = old.remove(i);
                        moved |= was.to != to || was.ink != ink;
                        Arc { to, ink, tag, ..was }
                    }
                    None => {
                        moved = true;
                        Arc { name, tag, ink, to, a: Spring::at(to[0]), b: Spring::at(to[1]), lit: Spring::default() }
                    }
                };
                out.push(arc);
            }
            moved |= !old.is_empty();
            *old = out;
        };
        lay(&mut self.slices, rings.slices.iter().map(|s| (s.name.clone(), s.tag, s.value, hex(&s.color))).collect());
        lay(&mut self.tags, rings.tags.iter().map(|s| (s.tag.word().into(), s.tag, s.value, t.tag(s.tag))).collect());
        moved
    }

    fn step(&mut self, dt: f32, still: bool) -> bool {
        if still {
            self.grow = Spring::at(1.0);
        }
        let mut on = self.grow.step(1.0, dt, GROW, 0.001);
        let focus = self.focus.as_ref().and_then(|f| self.slices.iter().find(|s| s.name == *f)).map(|s| s.tag);
        let dim = if self.focus.is_some() { 1.0 } else { 0.0 };
        if still {
            self.dim = Spring::at(dim);
        }
        on |= self.dim.step(dim, dt, SNAP, 0.004);
        let named = self.focus.clone();
        for (arc, lit) in self.slices.iter_mut().map(|a| (named.as_ref() == Some(&a.name), a)).map(|(l, a)| (a, l)).chain(self.tags.iter_mut().map(|a| (focus == Some(a.tag), a)).map(|(l, a)| (a, l))) {
            let lit = if lit { 1.0 } else { 0.0 };
            if still {
                (arc.a, arc.b, arc.lit) = (Spring::at(arc.to[0]), Spring::at(arc.to[1]), Spring::at(lit));
            }
            on |= arc.a.step(arc.to[0], dt, SNAP, 0.001) | arc.b.step(arc.to[1], dt, SNAP, 0.001) | arc.lit.step(lit, dt, SNAP, 0.004);
        }
        self.draw();
        on
    }

    fn draw(&self) {
        let (c, g) = (self.size / 2.0, self.grow.x.clamp(0.0, 1.05));
        // Room at the rim for the one that comes forward.
        let r = c - 5.0;
        self.drawing.update(|mut s| {
            let faded = |a: &Arc| a.ink.alpha(1.0 - self.dim.x.clamp(0.0, 1.0) * (1.0 - a.lit.x.clamp(0.0, 1.0)) * 0.74);
            for a in &self.slices {
                let (from, to) = (a.a.x * g, a.b.x * g);
                let gap = (GAP / 2.0).min((to - from) / 4.0);
                let out = a.lit.x * 0.035;
                s = s.fill(sector(c, r * (0.58 - out * 0.4) * (0.9 + 0.1 * g), r * (0.87 + out), from + gap, to - gap), faded(a));
            }
            for a in &self.tags {
                let (from, to) = (a.a.x * g, a.b.x * g);
                let gap = (GAP / 2.0).min((to - from) / 4.0);
                s = s.fill(sector(c, r * 0.935, r * (1.0 + a.lit.x * 0.02), from + gap, to - gap), faded(a));
            }
            s
        });
    }
}

/// The rings for one month, `focus` brought forward. `grows` the first time it's seen.
pub fn ring(key: &str, rings: &Rings, focus: Option<&str>, size: f32, grows: bool, t: &Theme) -> El {
    with(|st| {
        st.seen += 1;
        let seen = st.seen;
        let x = st.rings.entry(key.into()).or_default();
        x.seen = seen;
        if !x.grown {
            (x.grown, x.grow) = (true, Spring::at(if grows { 0.0 } else { 1.0 }));
        }
        let moved = x.set(rings, focus, t) | (x.size != size);
        x.size = size;
        if moved {
            // A change to the drawing brings the next frame, and that the rest of the way.
            x.step(0.001, false);
        }
        let el = canvas_live(&x.drawing).key("ring").size(size, size).inert().a11y_hidden();
        st.forget();
        el
    })
}

/// Which slice is under a finger at `x`, `y` of a ring `size` across: None in its middle or well outside it.
pub fn slice_at(rings: &Rings, size: f32, x: f32, y: f32, sweeping: bool) -> Option<usize> {
    let c = size / 2.0;
    let far = ((x - c).powi(2) + (y - c).powi(2)).sqrt() / (c - 5.0);
    // Once it's sweeping round, a finger that strays still has hold of it.
    if !(if sweeping { 0.12..3.0 } else { 0.5..1.12 }).contains(&far) {
        return None;
    }
    let turn = ((y - c).atan2(x - c) + PI / 2.0).rem_euclid(TAU) / TAU * rings.total.max(1) as f32;
    let mut sum = 0.0;
    for (i, s) in rings.slices.iter().enumerate() {
        sum += s.value as f32;
        if turn < sum {
            return Some(i);
        }
    }
    rings.slices.len().checked_sub(1)
}

// ------------------------------------------------------------ Pace

/// What Pace is drawn from, in its own colours.
#[derive(Clone, PartialEq)]
pub struct PaceInk {
    pub line: Color,
    pub even: Color,
    pub muted: Color,
    pub ink: Color,
    pub grid: Color,
    pub bill: Color,
    pub ground: Color,
}

#[derive(Default)]
struct Pacing {
    drawing: LiveShape,
    size: [f32; 2],
    of: Option<(Pace, Vec<usize>, Vec<(usize, bool)>, PaceInk)>,
    grow: Spring,
    grown: bool,
    /// The day under the finger.
    day: Option<usize>,
    x: Spring,
    shown: Spring,
    seen: u64,
}

/// Round amounts up to the most there is, for the lines across: dollars in cents.
pub fn ticks(most: f64) -> Vec<f64> {
    let most = most.max(100.0);
    let rough = most / 3.0;
    let ten = 10f64.powf(rough.log10().floor());
    let step = [1.0, 2.0, 2.5, 5.0, 10.0].into_iter().map(|n| n * ten).find(|n| *n >= rough).unwrap_or(ten * 10.0);
    (1..=(most / step).ceil() as usize).map(|i| i as f64 * step).collect()
}

/// The most Pace's own drawing goes up to.
pub fn pace_most(p: &Pace) -> f64 {
    let most = p.total.iter().map(|x| *x as f64).chain(p.high.iter().flatten().copied()).chain([p.target as f64]).fold(0.0, f64::max);
    ticks(most).last().copied().unwrap_or(1.0)
}

impl Pacing {
    fn step(&mut self, dt: f32, still: bool) -> bool {
        if still {
            self.grow = Spring::at(1.0);
        }
        let on = self.grow.step(1.0, dt, GROW, 0.001);
        let n = self.of.as_ref().map_or(1, |o| o.0.daily.len().max(2));
        let to = self.day.map_or(self.x.x, |d| d as f32 / (n - 1) as f32);
        let shown = if self.day.is_some() { 1.0 } else { 0.0 };
        if still || self.shown.x == 0.0 {
            self.x = Spring::at(to);
        }
        if still {
            self.shown = Spring::at(shown);
        }
        let on = on | self.x.step(to, dt, (900.0, 60.0), 0.0005) | self.shown.step(shown, dt, SNAP, 0.01);
        self.draw();
        on
    }

    fn draw(&self) {
        let Some((p, paydays, bills, k)) = &self.of else { return };
        let ([w, h], n) = (self.size, p.daily.len().max(2));
        let most = pace_most(p);
        let floor = h - 5.0;
        let x = |i: f32| 2.0 + i / (n - 1) as f32 * (w - 8.0);
        let y = |v: f64| floor - (v / most) as f32 * (floor - 6.0);
        let g = self.grow.x.clamp(0.0, 1.0);
        self.drawing.update(|mut s| {
            for v in ticks(most) {
                s = s.rect([0.0, y(v) - 0.5, w, 1.0], k.grid);
            }
            s = s.rect([0.0, floor - 0.5, w, 1.0], k.grid);
            if let (Some(low), Some(high)) = (&p.low, &p.high) {
                let mut band: Vec<[f32; 2]> = high.iter().enumerate().map(|(i, v)| [x(i as f32), y(*v)]).collect();
                band.extend(low.iter().enumerate().rev().map(|(i, v)| [x(i as f32), y(*v)]));
                s = s.fill(band, k.muted.alpha(0.16 * g));
            }
            for d in paydays {
                s = s.rect([x(*d as f32) - 0.5, 6.0, 1.0, floor - 6.0], k.even.alpha(0.3 * g));
            }
            for (i, v) in p.daily.iter().enumerate().filter(|(i, v)| **v > 0 && *i as i64 <= p.today.unwrap_or(-1)) {
                let top = (floor - y(*v as f64)) * g;
                s = s.rect([x(i as f32) - 2.5, floor - top, 5.0, top], k.ink.alpha(0.16));
            }
            // Broken lines, so they aren't taken for what was spent.
            let broken = |mut s: Shape, pts: &[[f32; 2]], on: f32, off: f32, wide: f32, ink: Color| {
                let (mut left, mut draw) = (on, true);
                for w in pts.windows(2) {
                    let (mut a, b) = (w[0], w[1]);
                    loop {
                        let d = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
                        if d < 0.01 {
                            break;
                        }
                        let go = d.min(left);
                        let to = [a[0] + (b[0] - a[0]) * go / d, a[1] + (b[1] - a[1]) * go / d];
                        if draw {
                            s = s.stroke(vec![a, to], wide, ink);
                        }
                        left -= go;
                        a = to;
                        if left <= 0.01 {
                            draw = !draw;
                            left = if draw { on } else { off };
                        }
                    }
                }
                s
            };
            if let Some(usual) = &p.usual {
                let pts: Vec<[f32; 2]> = usual.iter().enumerate().map(|(i, v)| [x(i as f32), y(*v)]).collect();
                s = broken(s, &pts, 3.0, 3.0, 1.5, k.muted.alpha(0.75 * g));
            }
            if p.target > 0 {
                let pts = [[x(0.0), y(p.target as f64 / n as f64)], [x((n - 1) as f32), y(p.target as f64)]];
                s = broken(s, &pts, 6.0, 4.0, 1.5, k.even.alpha(0.85 * g));
            }
            let upto = p.today.unwrap_or(-1);
            if upto >= 0 {
                // It draws itself along, day by day.
                let end = upto as f32 * g;
                let at = |f: f32| {
                    let (i, part) = (f.floor() as usize, f64::from(f.fract()));
                    let (a, b) = (p.total[i.min(n - 1)] as f64, p.total[(i + 1).min(n - 1)] as f64);
                    [x(f), y(a + (b - a) * part)]
                };
                let mut pts: Vec<[f32; 2]> = (0..=end.floor() as usize).map(|i| at(i as f32)).collect();
                pts.push(at(end));
                let last = at(end);
                if pts.len() > 1 {
                    s = s.stroke(pts, 2.75, k.line);
                }
                s = s.fill(circle(last[0], last[1], 4.5), k.line);
            }
            for (d, paid) in bills {
                let c = x(*d as f32);
                s = s.fill(circle(c, floor, 4.25), k.bill);
                if !paid {
                    s = s.fill(circle(c, floor, 2.5), k.ground);
                }
            }
            let held = self.shown.x.clamp(0.0, 1.0);
            if held > 0.01 {
                let at = self.x.x * (n - 1) as f32;
                let i = at.round() as usize;
                let v = if i as i64 <= upto { p.total[i.min(n - 1)] as f64 } else { p.usual.as_ref().map_or(p.target as f64 * (at as f64 + 1.0) / n as f64, |u| u[i.min(n - 1)]) };
                s = s.rect([x(at) - 0.75, 0.0, 1.5, floor], k.ink.alpha(0.4 * held));
                s = s.fill(circle(x(at), y(v), 5.5 * held), k.ink);
            }
            s
        });
    }
}

fn circle(x: f32, y: f32, r: f32) -> Vec<[f32; 2]> {
    (0..24).map(|i| (i as f32 / 24.0 * TAU).sin_cos()).map(|(s, c)| [x + r * c, y + r * s]).collect()
}

/// A month's spending adding up. `paydays` and `bills` are days from 0; a bill says whether it's paid.
#[allow(clippy::too_many_arguments)]
pub fn pace(key: &str, p: &Pace, paydays: Vec<usize>, bills: Vec<(usize, bool)>, day: Option<usize>, size: [f32; 2], grows: bool, ink: PaceInk) -> El {
    with(|st| {
        st.seen += 1;
        let seen = st.seen;
        let c = st.paces.entry(key.into()).or_default();
        c.seen = seen;
        if !c.grown {
            (c.grown, c.grow) = (true, Spring::at(if grows { 0.0 } else { 1.0 }));
        }
        let of = Some((p.clone(), paydays, bills, ink));
        if c.of != of || c.size != size || c.day != day {
            (c.of, c.size, c.day) = (of, size, day);
            c.step(0.001, false);
        }
        let el = canvas_live(&c.drawing).key("pace").size(size[0], size[1]).inert().a11y_hidden();
        st.forget();
        el
    })
}

// ------------------------------------------------------------ Flow

/// A bar of Flow: where it stands, and its own room, which its name has too.
#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    pub x: f32,
    pub y: f32,
    pub h: f32,
    pub top: f32,
    pub room: f32,
}

/// A stream between two bars: by index, and its middle and width at either end.
#[derive(Clone, Debug, PartialEq)]
pub struct Stream {
    pub from: usize,
    pub to: usize,
    pub y: [f32; 2],
    pub w: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Laid {
    pub bars: Vec<Bar>,
    pub streams: Vec<Stream>,
}

pub const BAR: f32 = 10.0;

/// Where each bar stands: every one keeps at least `least` of room, for its name.
pub fn lay(flow: &Flow, size: [f32; 2], least: f32) -> Laid {
    let [w, h] = size;
    let first = flow.nodes.iter().map(|n| n.column).min().unwrap_or(0);
    let of = |c: usize| flow.nodes.iter().enumerate().filter(move |(_, n)| n.column == c);
    let need = |k: f32, c: usize| of(c).map(|(_, n)| (n.value as f32 * k + 4.0).max(least)).sum::<f32>();
    // One scale for all of it: the most that lets every column stand.
    let mut k = f32::MAX;
    for c in 0..3 {
        if of(c).next().is_none() {
            continue;
        }
        let (mut low, mut high) = (0.0, h / of(c).map(|(_, n)| n.value).max().unwrap_or(1).max(1) as f32);
        for _ in 0..40 {
            let mid = (low + high) / 2.0;
            if need(mid, c) <= h { low = mid } else { high = mid }
        }
        k = k.min(low);
    }
    let xs = if first == 0 { [0.0, w * 0.31, w * 0.66] } else { [0.0, 0.0, w * 0.55] };
    let mut bars = vec![Bar { x: 0.0, y: 0.0, h: 0.0, top: 0.0, room: 0.0 }; flow.nodes.len()];
    for c in 0..3 {
        let spare = ((h - need(k, c)) / (of(c).count().max(2) - 1) as f32).clamp(0.0, 14.0);
        let mut y = ((h - need(k, c) - spare * (of(c).count().max(1) - 1) as f32) / 2.0).max(0.0);
        for (i, n) in of(c) {
            let tall = (n.value as f32 * k).max(2.0);
            let room = (n.value as f32 * k + 4.0).max(least);
            bars[i] = Bar { x: xs[c], y: y + (room - tall) / 2.0, h: tall, top: y, room };
            y += room + spare;
        }
    }
    let (mut out, mut into) = (vec![0.0; bars.len()], vec![0.0; bars.len()]);
    let at = |id: &str| flow.nodes.iter().position(|n| n.id == id);
    let streams = flow
        .links
        .iter()
        .filter_map(|l| {
            let (a, b) = (at(&l.from)?, at(&l.to)?);
            let w = (l.value as f32 * k).max(1.0);
            let y = [bars[a].y + out[a] + w / 2.0, bars[b].y + into[b] + w / 2.0];
            (out[a], into[b]) = (out[a] + w, into[b] + w);
            Some(Stream { from: a, to: b, y, w })
        })
        .collect();
    Laid { bars, streams }
}

fn bend(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

impl Laid {
    /// The bar or stream under a finger: a bar, and its name, or else a stream.
    pub fn at(&self, x: f32, y: f32) -> Option<Touched> {
        let on = |b: &Bar| (b.x - 8.0..b.x + BAR + 8.0).contains(&x) && (b.top..b.top + b.room).contains(&y);
        if let Some(i) = self.bars.iter().position(on) {
            return Some(Touched::Bar(i));
        }
        let far = |s: &Stream| {
            let (a, b) = (self.bars[s.from].x + BAR, self.bars[s.to].x);
            if !(a..b).contains(&x) {
                return f32::MAX;
            }
            let mid = s.y[0] + (s.y[1] - s.y[0]) * bend((x - a) / (b - a));
            ((y - mid).abs() - s.w / 2.0).max(0.0)
        };
        let near = (0..self.streams.len()).min_by(|a, b| far(&self.streams[*a]).total_cmp(&far(&self.streams[*b])))?;
        if far(&self.streams[near]) < 14.0 {
            return Some(Touched::Stream(near));
        }
        // The names to the right of the last bars are theirs.
        let last = self.bars.iter().map(|b| b.x).fold(0.0, f32::max);
        self.bars.iter().position(|b| b.x == last && x > last && (b.top..b.top + b.room).contains(&y)).map(Touched::Bar)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touched {
    Bar(usize),
    Stream(usize),
}

#[derive(Default)]
struct Flowing {
    drawing: LiveShape,
    laid: Laid,
    inks: Vec<Color>,
    on: Option<Touched>,
    lit: Vec<Spring>,
    grow: Spring,
    grown: bool,
    seen: u64,
}

impl Flowing {
    fn lights(&self, i: usize) -> bool {
        let s = &self.laid.streams[i];
        match self.on {
            None => true,
            Some(Touched::Stream(x)) => x == i,
            Some(Touched::Bar(b)) => s.from == b || s.to == b,
        }
    }

    fn step(&mut self, dt: f32, still: bool) -> bool {
        if still {
            self.grow = Spring::at(1.0);
        }
        let mut on = self.grow.step(1.0, dt, GROW, 0.001);
        self.lit.resize(self.laid.streams.len(), Spring::at(1.0));
        for i in 0..self.lit.len() {
            let to = if self.lights(i) { 1.0 } else { 0.0 };
            if still {
                self.lit[i] = Spring::at(to);
            }
            on |= self.lit[i].step(to, dt, SNAP, 0.004);
        }
        self.draw();
        on
    }

    fn draw(&self) {
        let last = self.laid.bars.iter().map(|b| b.x).fold(1.0, f32::max);
        let front = self.grow.x.clamp(0.0, 1.0) * (last + BAR);
        let strong = self.on.is_some();
        self.drawing.update(|mut s| {
            for (i, l) in self.laid.streams.iter().enumerate() {
                let (a, b) = (self.laid.bars[l.from].x + BAR, self.laid.bars[l.to].x);
                let end = ((front - a) / (b - a)).clamp(0.0, 1.0);
                if end <= 0.0 {
                    continue;
                }
                let at = |t: f32| (a + (b - a) * t, l.y[0] + (l.y[1] - l.y[0]) * bend(t));
                let n = 24;
                let top = (0..=n).map(|j| at(end * j as f32 / n as f32)).map(|(x, y)| [x, y - l.w / 2.0]);
                let under = (0..=n).rev().map(|j| at(end * j as f32 / n as f32)).map(|(x, y)| [x, y + l.w / 2.0]);
                let lit = self.lit.get(i).map_or(1.0, |x| x.x.clamp(0.0, 1.0));
                let most = if strong { 0.6 } else { 0.3 };
                s = s.fill(top.chain(under).collect::<Vec<_>>(), self.inks[l.to].alpha(0.1 + (most - 0.1) * lit));
            }
            for (b, ink) in self.laid.bars.iter().zip(&self.inks) {
                let seen = ((front - b.x) / 24.0).clamp(0.0, 1.0);
                s = s.rounded_rect([b.x, b.y + b.h * (1.0 - seen) / 2.0, BAR, b.h * seen], 2.0f32.min(b.h / 2.0), *ink);
            }
            s
        });
    }
}

pub fn flow(key: &str, laid: &Laid, inks: Vec<Color>, on: Option<Touched>, size: [f32; 2], grows: bool) -> El {
    with(|st| {
        st.seen += 1;
        let seen = st.seen;
        let x = st.flows.entry(key.into()).or_default();
        x.seen = seen;
        if !x.grown {
            (x.grown, x.grow) = (true, Spring::at(if grows { 0.0 } else { 1.0 }));
        }
        if x.laid != *laid || x.inks != inks || x.on != on {
            (x.laid, x.inks, x.on) = (laid.clone(), inks, on);
            x.step(0.001, false);
        }
        let el = canvas_live(&x.drawing).key("flow").size(size[0], size[1]).inert().a11y_hidden();
        st.forget();
        el
    })
}

// ------------------------------------------------------------ All of it

/// Spending's row of tools: how far it has gone up out of the way.
#[derive(Default)]
struct Tuck {
    up: Option<Live<[f32; 2]>>,
    at: f32,
    was: f32,
}

#[derive(Default)]
struct Stage {
    now: f64,
    /// Counts the charts looked at, so the ones long gone can go.
    seen: u64,
    pill: Pill,
    rings: HashMap<String, Ring>,
    paces: HashMap<String, Pacing>,
    flows: HashMap<String, Flowing>,
    tuck: Tuck,
}

/// A few months' charts are kept.
const KEPT: u64 = 24;

impl Stage {
    fn forget(&mut self) {
        let old = self.seen.saturating_sub(KEPT);
        self.rings.retain(|_, x| x.seen >= old);
        self.paces.retain(|_, x| x.seen >= old);
        self.flows.retain(|_, x| x.seen >= old);
    }
}

thread_local! {
    static STAGE: RefCell<Stage> = RefCell::default();
}

fn with<R>(f: impl FnOnce(&mut Stage) -> R) -> R {
    STAGE.with(|s| f(&mut s.borrow_mut()))
}

/// A target changed: the next frame sets off towards it.
pub fn wake(tx: &mut Tx) {
    tx.wake_after(Duration::ZERO);
}

/// The chart grows in again, for a tab just chosen.
pub fn grow_again(tx: &mut Tx) {
    with(|st| {
        st.rings.values_mut().for_each(|x| x.grown = false);
        st.paces.values_mut().for_each(|x| x.grown = false);
        st.flows.values_mut().for_each(|x| x.grown = false);
    });
    wake(tx);
}

static STILL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Reduce Motion, as the screen was last built with: everything here is then where it's going at once.
pub fn set_still(on: bool) {
    STILL.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// A frame of whatever is on its way. Asks for the next only while something is.
pub fn poll(tx: &mut Tx) {
    let still = STILL.load(std::sync::atomic::Ordering::Relaxed);
    let now = tx.clock();
    let on = with(|st| {
        let dt = ((now - st.now) as f32).clamp(0.0, 0.034);
        st.now = now;
        let mut on = st.pill.ink.is_some() && st.pill.step(dt, still);
        for x in st.rings.values_mut() {
            on |= x.step(dt, still);
        }
        for x in st.paces.values_mut() {
            on |= x.step(dt, still);
        }
        for x in st.flows.values_mut() {
            on |= x.step(dt, still);
        }
        on
    });
    if on {
        wake(tx);
    }
}

/// How far up the tools are, for what they're drawn in.
pub fn tuck() -> Live<[f32; 2]> {
    with(|st| st.tuck.up.get_or_insert_with(|| Live::new([0.0; 2])).clone())
}

/// They go up as the list goes down it, and come back with the first move the other way. `by` is as far as they go.
pub fn tucked(offset: f32, max: f32, by: f32) {
    with(|st| {
        let t = &mut st.tuck;
        // What springs back at either end isn't anyone scrolling.
        let here = offset.clamp(0.0, max.max(0.0));
        t.at = if here <= 0.0 { 0.0 } else { (t.at + here - t.was).clamp(0.0, by.min(here)) };
        t.was = here;
        let at = t.at;
        if let Some(up) = &t.up {
            up.set([0.0, -at]);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::State;

    #[test]
    fn a_finger_anywhere_on_the_ring_finds_the_slice_drawn_there() {
        let s = State::demo();
        let r = &s.this_month().unwrap().rings;
        assert_eq!(r.slices.iter().map(|x| x.value).sum::<i64>(), r.total);
        let mut from = 0.0;
        for (i, x) in r.slices.iter().enumerate() {
            let mid = (from + x.value as f32 / 2.0) / r.total as f32 * TAU - PI / 2.0;
            from += x.value as f32;
            let at = |far: f32| (100.0 + 95.0 * far * mid.cos(), 100.0 + 95.0 * far * mid.sin());
            let (a, b) = at(0.75);
            assert_eq!(slice_at(r, 200.0, a, b, false), Some(i), "{}", x.name);
            let (a, b) = at(1.6);
            assert_eq!((slice_at(r, 200.0, a, b, false), slice_at(r, 200.0, a, b, true)), (None, Some(i)));
        }
        assert_eq!(slice_at(r, 200.0, 100.0, 100.0, false), None, "its middle is none of them");
    }

    #[test]
    fn every_bar_of_flow_has_room_for_its_name_and_its_streams_fill_it() {
        let s = State::demo();
        for o in s.views.values() {
            for size in [[280.0, 300.0], [362.0, 280.0]] {
                let l = lay(&o.flow, size, 30.0);
                for c in 0..3 {
                    let mut bars: Vec<&Bar> = o.flow.nodes.iter().zip(&l.bars).filter(|(n, _)| n.column == c).map(|(_, b)| b).collect();
                    bars.sort_by(|a, b| a.top.total_cmp(&b.top));
                    assert!(bars.windows(2).all(|w| w[0].top + w[0].room <= w[1].top + 0.01));
                    assert!(bars.iter().all(|b| b.room >= 30.0 && b.top >= -0.01 && b.top + b.room <= size[1] + 0.5), "{bars:?}");
                }
                for (i, b) in l.bars.iter().enumerate() {
                    assert_eq!(l.at(b.x + 5.0, b.y + b.h / 2.0), Some(Touched::Bar(i)));
                }
            }
        }
    }

    #[test]
    fn the_lines_across_are_round_and_reach_over_the_most() {
        for (most, top) in [(197_500.0, 300_000.0), (90_000.0, 100_000.0), (100.0, 100.0), (2_000_000.0, 3_000_000.0)] {
            let t = ticks(most);
            assert!(*t.last().unwrap() >= most && *t.last().unwrap() <= top && t.len() <= 4, "{most} {t:?}");
        }
    }

    #[test]
    fn it_all_comes_to_rest() {
        let s = State::demo();
        let o = s.this_month().unwrap();
        let t = crate::ui::theme::theme(true);
        let _ = ring("rest", &o.rings, Some(&o.rings.slices[0].name), 200.0, true, &t);
        let mut frames = 0;
        for i in 1..600 {
            let now = f64::from(i) / 120.0;
            let on = with(|st| {
                st.now = now;
                st.rings.values_mut().fold(false, |on, r| r.step(1.0 / 120.0, false) | on)
            });
            if !on {
                break;
            }
            frames = i;
        }
        assert!((20..180).contains(&frames), "{frames} frames");
    }

    #[test]
    fn the_tools_go_up_with_the_list_and_come_back_at_once() {
        let up = tuck();
        let at = || up.get()[1];
        tucked(0.0, 900.0, 44.0);
        tucked(30.0, 900.0, 44.0);
        assert_eq!(at(), -30.0);
        tucked(300.0, 900.0, 44.0);
        assert_eq!(at(), -44.0);
        tucked(290.0, 900.0, 44.0);
        assert_eq!(at(), -34.0);
        tucked(100.0, 900.0, 44.0);
        assert_eq!(at(), 0.0);
        // Pulled past the top, and springing back from past the end.
        tucked(-60.0, 900.0, 44.0);
        assert_eq!(at(), 0.0);
        tucked(900.0, 900.0, 44.0);
        tucked(960.0, 900.0, 44.0);
        tucked(900.0, 900.0, 44.0);
        assert_eq!(at(), -44.0);
    }
}
