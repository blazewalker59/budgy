//! Months as bars, side by side: a finger along them picks one.

use rune::{Color, Drag, El, Phase, Shape, Tx, canvas, col, el, row, text};

use super::Frame;
use super::theme::*;
use crate::state::State;

pub struct Bar {
    /// The month it's for, "2026-12"; its letter goes under it.
    pub month: String,
    /// From the bottom up, each in its own colour.
    pub parts: Vec<(i64, Color)>,
}

/// `line` is a mark across all of them: a Target, or the pay. `picked` stands out from the rest.
pub fn bars(key: &str, label: String, all: Vec<Bar>, line: Option<(i64, Color)>, picked: usize, h: f32, f: Frame) -> El {
    let n = all.len();
    let size = |b: &Bar| b.parts.iter().map(|p| p.0.max(0)).sum::<i64>();
    let most = all.iter().map(size).chain(line.map(|l| l.0)).max().unwrap_or(0).max(1) as f32;
    let gap = if n > 14 { 3.0 } else { 6.0 };
    let mut letters = row().w_full().h(22.0).gap(gap).items_end().a11y_hidden();
    let mut r = row().w_full().h_full().gap(gap).items_end();
    for (i, b) in all.into_iter().enumerate() {
        let letter = b.month.get(5..7).and_then(|m| m.parse::<usize>().ok()).and_then(|m| "JFMAMJJASOND".get(m.checked_sub(1)?..m)).unwrap_or("");
        let here = i == picked;
        letters = letters.child(row().w(0.0).grow(1.0).justify_center().child(text(letter).font(if here { FINE_BOLD } else { FINE }).color(if here { f.t.accent } else { f.t.muted })));
        let mut c = col().key(format!("bar-{i}")).w(0.0).grow(1.0).h_full().justify_end();
        let mut stack = col().key("stack").w_full().h_frac((size(&b) as f32 / most).max(0.012)).clip_rounded(if n > 14 { 3.0 } else { 5.0 });
        if size(&b) <= 0 {
            stack = stack.fill(f.t.border);
        }
        for (amount, ink) in b.parts.into_iter().rev().filter(|p| p.0 > 0) {
            let ink = if i == picked { ink } else if ink == f.t.accent { f.t.bar.alpha(0.6) } else { ink.alpha(if f.t.dark { 0.42 } else { 0.34 }) };
            stack = stack.child(el().w_full().h(0.0).grow(amount as f32).fill(ink));
        }
        c = c.child(stack);
        r = r.child(c);
    }
    let mut plot = el().w_full().h(h).child(r);
    if let Some((at, ink)) = line {
        plot = plot.child(el().key("line").absolute_frac(0.0, 1.0 - at as f32 / most).mt(-1.0).inert().child(dashes(f.width - 2.0 * space::EDGE, ink)));
    }
    let chart = col().key(key.to_string()).role("img").label(label).w_full().child(plot);
    let chart = if n > 14 { chart } else { chart.child(letters) };
    chart.claims_drag_axis(true).on_drag(move |s: &mut State, d: &mut Drag, tx: &mut Tx| {
        if n > 0 && matches!(d.phase, Phase::Down | Phase::Move) && !d.cancelled() {
            s.pick(((d.x / d.w.max(1.0) * n as f32).max(0.0) as usize).min(n - 1), tx);
        }
    })
}

/// A mark to measure against: broken, so it isn't taken for the line under a part's name.
pub(super) fn dashes(w: f32, ink: Color) -> El {
    let (dash, gap) = (6.0, 4.0);
    let mut shape = Shape::new();
    for i in 0..(w / (dash + gap)).ceil() as usize {
        let x = i as f32 * (dash + gap);
        shape = shape.rect([x, 0.0, dash.min(w - x), 2.0], ink);
    }
    canvas(shape).size(w, 2.0)
}

/// One bar across, its parts side by side and the rest of it left open.
pub fn split(parts: &[(f32, Color)], h: f32, f: Frame) -> El {
    let all: f32 = parts.iter().map(|p| p.0.max(0.0)).sum();
    let whole = all.max(1.0);
    let mut r = row().w_full().h(h).gap(2.0).clip_rounded(h / 2.0).fill(f.t.border).a11y_hidden();
    for (i, (share, ink)) in parts.iter().enumerate() {
        r = r.child(el().key(format!("part-{i}")).h_full().w_frac(share.max(0.0) / whole).fill(*ink));
    }
    r
}

/// A line through time, filled down to its floor. A finger along it holds a day, and lets go of it.
pub fn line(key: &str, label: String, values: &[i64], ink: Color, held: Option<usize>, h: f32, f: Frame) -> El {
    let (w, n) = (f.width - 40.0, values.len());
    let (low, high) = (values.iter().min().copied().unwrap_or(0), values.iter().max().copied().unwrap_or(0));
    // Small changes beside a house still show; a flat line stays in the middle.
    let room = ((high - low) as f32).max(high.abs().max(low.abs()) as f32 * 0.01).max(1.0);
    let middle = (high + low) as f32 / 2.0;
    let at = |i: usize| [i as f32 / (n.max(2) - 1) as f32 * (w - 12.0) + 6.0, h / 2.0 - (values[i] as f32 - middle) / room * (h - 24.0)];
    let points: Vec<[f32; 2]> = (0..n).map(at).collect();
    let mut shape = Shape::new();
    if n > 1 {
        // The colour under the line is one fade from top to floor, covered above the line with the page.
        let mut above = points.clone();
        above.extend([[points[n - 1][0] + 1.0, points[n - 1][1]], [points[n - 1][0] + 1.0, 0.0], [points[0][0] - 1.0, 0.0], [points[0][0] - 1.0, points[0][1]]]);
        shape = shape.fill(above, f.t.background).stroke(points.clone(), 3.0, ink);
    }
    let top = points.iter().map(|p| p[1]).fold(h, f32::min);
    let strong = ink.alpha(if f.t.dark { 0.26 } else { 0.2 });
    let fade = (n > 1).then(|| el().absolute(6.0, top).size((w - 12.0).max(0.0), (h - top).max(0.0)).gradient(strong, ink.alpha(0.0)).inert());
    let on = held.unwrap_or(n.saturating_sub(1)).min(n.saturating_sub(1));
    let mut chart = el().key(key.to_string()).role("img").label(label).w_full().h(h).children(fade).child(canvas(shape).absolute(0.0, 0.0).size(w, h).inert());
    if let Some([x, y]) = points.get(on).copied() {
        if held.is_some() {
            chart = chart.child(el().absolute(x - 0.75, 0.0).size(1.5, h).fill(f.t.border).inert());
        }
        chart = chart.child(el().absolute(x - 5.5, y - 5.5).size(11.0, 11.0).radius(5.5).fill(ink).inert());
    }
    hold(chart, n)
}

/// A finger along it holds a day, and lets go of it.
fn hold(chart: El, n: usize) -> El {
    chart.claims_drag_axis(true).on_drag(move |s: &mut State, d: &mut Drag, tx: &mut Tx| {
        if n < 2 {
            return;
        }
        let to = match d.phase {
            _ if d.cancelled() => None,
            Phase::Up => None,
            _ => Some((((d.x - 6.0) / (d.w - 12.0).max(1.0) * (n - 1) as f32).round().max(0.0) as usize).min(n - 1)),
        };
        if s.held != to {
            s.held = to;
            if to.is_some() {
                tx.haptic(rune::Haptic::Selection);
            }
        }
    })
}

/// How several things moved from the first day: each line starts at the same place, `sum` of them all in ink.
pub fn lines(key: &str, label: String, all: &[(&[i64], Color)], sum: &[i64], held: Option<usize>, h: f32, f: Frame) -> El {
    let (w, n) = (f.width - 40.0, sum.len());
    let moved = |v: &[i64]| v.iter().map(|x| x - v[0]).collect::<Vec<i64>>();
    let mut each: Vec<(Vec<i64>, Color, f32)> = all.iter().map(|(v, ink)| (moved(v), *ink, 2.0)).collect();
    // With only one, the sum is it.
    if each.len() > 1 {
        each.push((moved(sum), f.t.ink, 3.0));
    }
    let every = || each.iter().flat_map(|e| &e.0).copied();
    let (low, high) = (every().min().unwrap_or(0).min(0) as f32, every().max().unwrap_or(0).max(0) as f32);
    let room = (high - low).max(1.0);
    let y = |v: i64| 8.0 + (high - v as f32) / room * (h - 16.0);
    let x = |i: usize| i as f32 / (n.max(2) - 1) as f32 * (w - 12.0) + 6.0;
    let mut shape = Shape::new().rect([0.0, y(0) - 0.5, w, 1.0], f.t.border);
    for (v, ink, thick) in &each {
        shape = shape.stroke(v.iter().enumerate().map(|(i, v)| [x(i), y(*v)]).collect::<Vec<_>>(), *thick, *ink);
    }
    let mut chart = el().key(key.to_string()).role("img").label(label).w_full().h(h).child(canvas(shape).absolute(0.0, 0.0).size(w, h).inert());
    if let Some(i) = held.filter(|i| *i < n) {
        chart = chart.child(el().absolute(x(i) - 0.75, 0.0).size(1.5, h).fill(f.t.border).inert());
        for (v, ink, _) in &each {
            chart = chart.child(el().absolute(x(i) - 4.0, y(v[i]) - 4.0).size(8.0, 8.0).radius(4.0).fill(*ink).inert());
        }
    }
    hold(chart, n)
}
