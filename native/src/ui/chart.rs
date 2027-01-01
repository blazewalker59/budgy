//! Months as bars, side by side: a finger along them picks one.

use rune::{Color, Drag, El, Phase, Shape, Tx, canvas, col, el, row};

use super::Frame;
use crate::state::State;

pub struct Bar {
    /// From the bottom up, each in its own colour.
    pub parts: Vec<(i64, Color)>,
}

/// `line` is a mark across all of them: a Target, or the pay. `picked` stands out from the rest.
pub fn bars(key: &str, label: String, all: Vec<Bar>, line: Option<(i64, Color)>, picked: usize, h: f32, f: Frame) -> El {
    let n = all.len();
    let size = |b: &Bar| b.parts.iter().map(|p| p.0.max(0)).sum::<i64>();
    let most = all.iter().map(size).chain(line.map(|l| l.0)).max().unwrap_or(0).max(1) as f32;
    let gap = if n > 14 { 3.0 } else { 6.0 };
    let mut r = row().w_full().h_full().gap(gap).items_end();
    for (i, b) in all.into_iter().enumerate() {
        let mut c = col().key(format!("bar-{i}")).w(0.0).grow(1.0).h_full().justify_end();
        let mut stack = col().key("stack").w_full().h_frac((size(&b) as f32 / most).max(0.012)).clip_rounded(if n > 14 { 3.0 } else { 5.0 });
        if size(&b) <= 0 {
            stack = stack.fill(f.t.border);
        }
        for (amount, ink) in b.parts.into_iter().rev().filter(|p| p.0 > 0) {
            let ink = if i == picked { ink } else { ink.alpha(if f.t.dark { 0.42 } else { 0.34 }) };
            stack = stack.child(el().w_full().h(0.0).grow(amount as f32).fill(ink));
        }
        c = c.child(stack);
        r = r.child(c);
    }
    let mut chart = el().key(key.to_string()).role("img").label(label).w_full().h(h).child(r);
    if let Some((at, ink)) = line {
        chart = chart.child(el().key("line").absolute_frac(0.0, 1.0 - at as f32 / most).w_full().h(2.0).mt(-1.0).radius(1.0).fill(ink).inert());
    }
    chart.claims_drag_axis(true).on_drag(move |s: &mut State, d: &mut Drag, tx: &mut Tx| {
        if n > 0 && matches!(d.phase, Phase::Down | Phase::Move) && !d.cancelled() {
            s.pick(((d.x / d.w.max(1.0) * n as f32).max(0.0) as usize).min(n - 1), tx);
        }
    })
}

/// One bar across, its parts side by side and the rest of it left open.
pub fn split(parts: &[(f32, Color)], h: f32, f: Frame) -> El {
    let all: f32 = parts.iter().map(|p| p.0.max(0.0)).sum();
    let whole = all.max(1.0);
    let mut r = row().w_full().h(h).clip_rounded(h / 2.0).fill(f.t.border).a11y_hidden();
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
        let mut under = points.clone();
        under.extend([[points[n - 1][0], h], [points[0][0], h]]);
        shape = shape.fill(under, ink.alpha(if f.t.dark { 0.14 } else { 0.1 })).stroke(points.clone(), 2.5, ink);
    }
    let on = held.unwrap_or(n.saturating_sub(1)).min(n.saturating_sub(1));
    let mut chart = el().key(key.to_string()).role("img").label(label).w_full().h(h).child(canvas(shape).absolute(0.0, 0.0).size(w, h).inert());
    if let Some([x, y]) = points.get(on).copied() {
        if held.is_some() {
            chart = chart.child(el().absolute(x - 0.75, 0.0).size(1.5, h).fill(f.t.border).inert());
        }
        chart = chart.child(el().absolute(x - 5.5, y - 5.5).size(11.0, 11.0).radius(5.5).fill(ink).inert());
    }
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
