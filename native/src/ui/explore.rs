//! Spending's upper half: what the purchases under it come to, and a chart of them by Category, Account, Store or
//! month. Every bar is a filter for both halves.

use rune::{Color, El, Phase, ScrollSpec, Transition, Tx, col, el, row, text};

use super::parts::{wide, words};
use super::theme::space::EDGE;
use super::theme::{motion, rule, *};
use super::{Frame, TOUCH, figure, icons, slide};
use crate::explore::{Chart, Size};
use crate::model::{Period, Spend, dollars, month_name, month_title};
use crate::state::State;

/// A bar and its name.
const ROW: f32 = 34.0;
/// The same with the name over the bar, where it's too narrow for both.
const ROW_TWO: f32 = 50.0;
/// The handle between the halves, and what the list under it is.
pub const HANDLE: f32 = TOUCH;
/// Under the last bar, so it clears the fade.
const TAIL: f32 = 14.0;

/// Where the screen divides, on this phone.
#[derive(Clone, Copy)]
pub struct Split {
    half: f32,
    small: f32,
    shut: f32,
    /// No room for the chart to scroll by itself: all of the upper half does.
    one: bool,
}

impl Split {
    /// `line` is a purchase's height: three of them always show.
    pub fn of(s: &State, f: Frame, line: f32) -> Split {
        let room = f.height - f.top - f.over_bar();
        let most = room - HANDLE - 3.0 * line;
        let over = TOUCH + figures_h(s, f);
        let (fixed, bar) = (over + TOUCH, bar_h(f));
        let half = (room / 2.0).min(most).max(TOUCH);
        if half - fixed < 2.2 * bar {
            // With very large text, two purchases and the start of a third, so the first bars show.
            let half = half.max((room - HANDLE - 2.2 * line).min(fixed + 2.5 * bar)).max(TOUCH);
            return Split { half, small: half, shut: over.min(half), one: true };
        }
        // Two Accounts don't need half a screen: the list has the rest.
        let half = bars_n(s).map_or(half, |n| half.min(fixed + n as f32 * bar + TAIL));
        if bars_n(s).is_some_and(|n| half >= fixed + n as f32 * bar) {
            return Split { half, small: half.min(fixed + 3.1 * bar), shut: over, one: false };
        }
        // A bar cut in two says there are more under it.
        let cut = |h: f32| fixed + (((h - fixed) / bar - 0.5).floor().max(1.0) + 0.5) * bar;
        Split { half: cut(half), small: cut(fixed + 2.6 * bar), shut: over, one: false }
    }

    fn at(&self, size: Size) -> f32 {
        match size {
            Size::Half => self.half,
            Size::Small => self.small,
            Size::Shut => self.shut,
        }
    }

    /// How tall the upper half is now.
    fn now(&self, s: &State) -> f32 {
        s.explore.held.unwrap_or(self.at(s.explore.size)).clamp(self.shut.min(self.half), self.half)
    }

    fn nearest(&self, h: f32) -> Size {
        Size::ALL.map(|x| x.0).into_iter().min_by(|a, b| (self.at(*a) - h).abs().total_cmp(&(self.at(*b) - h).abs())).unwrap_or_default()
    }
}

fn bar_h(f: Frame) -> f32 {
    if f.narrow() { ROW_TWO } else { ROW }
}

/// How many bars there are, one under another.
fn bars_n(s: &State) -> Option<usize> {
    let (x, _) = s.spend()?;
    let n = match s.explore.chart {
        Chart::Categories => x.categories.len(),
        Chart::Accounts => x.sources.len(),
        Chart::Stores => x.stores.len(),
        Chart::Months => return None,
    };
    Some(n.max(3))
}

fn figures_h(s: &State, f: Frame) -> f32 {
    if f.tight() { 36.0 + 19.0 * beside(s, f).len().max(1) as f32 } else { 42.0 }
}

pub fn view(s: &State, split: Split, f: Frame) -> El {
    let h = split.now(s);
    let shut = s.explore.size == Size::Shut && s.explore.held.is_none();
    let top = col().w_full().px(EDGE).child(tools(s, f)).child(figures(s, f));
    let c = col().key("charts").role("group").label("Charts").w_full().h(h).clip_rounded(0.0);
    // Sideways anywhere on it moves along the charts; up and down scrolls the one there is.
    let (width, still) = (f.width, f.still);
    let c = if shut { c } else {
        c.claims_drag_axis(true)
            .on_drag(move |s: &mut State, d: &mut rune::Drag, tx: &mut Tx| match d.phase {
                Phase::Down => s.charts_down(width, tx),
                Phase::Move => {
                    if !still {
                        s.explore.slide.moved(s.explore.chart as usize, d.dx, width);
                    }
                    tx.live_only();
                }
                Phase::Up => s.charts_up(d.dx, d.velocity()[0], d.cancelled(), width, still, tx),
            })
    };
    let pages = |room: Option<f32>| {
        slide::pages(&s.explore.slide, s.explore.chart as usize, width, still, |i| {
            let by = Chart::ALL[i].0;
            let inside = chart(s, by, room, f);
            match (room, by) {
                (None, _) => col().px(EDGE).child(inside),
                (Some(room), Chart::Months) => col().h(room).px(EDGE).child(inside),
                // Its own place for each: going back finds it where it was left.
                (Some(room), _) => col().h(room).child(col().key(format!("chart-{i}-scroll")).w_full().h_full().child(col().w_full().px(EDGE).pb(TAIL).child(inside)).scroll(ScrollSpec::default()).clip_fade(0.0, 0.0, 0.0, 10.0).on_scroll_offset({
                    let top = s.explore.tops[i].clone();
                    move |p: rune::ScrollPos| top.store_quiet(p.offset[1] as f32)
                })),
            }
        })
    };
    if split.one {
        let inside = if shut { top } else { col().w_full().child(top.child(switch(s, f))).child(pages(None)).pb(TAIL) };
        return c.child(col().key("charts-scroll").w_full().h_full().child(inside).scroll(ScrollSpec::default()).clip_fade(0.0, 0.0, 0.0, 10.0));
    }
    if shut {
        return c.child(top);
    }
    let room = (h - TOUCH * 2.0 - figures_h(s, f)).max(0.0);
    c.child(top.child(switch(s, f))).child(pages(Some(room)))
}

// ------------------------------------------------------------ What it's of

/// One row: what it's narrowed to, the way to Rules, and the months.
fn tools(s: &State, f: Frame) -> El {
    let t = f.t;
    let open = |s: &mut State, tx: &mut Tx| {
        tx.blur();
        s.lens_form(false);
    };
    let (on, said) = (s.lens.filters(), s.query.text.trim().to_string());
    let icon_only = || super::parts::round("filter", "Filter", &icons::FILTER, 20.0, t.accent).w(TOUCH).ml(-12.0).on_press(open);
    let months = s.asked_months().map(|_| {
        let e = &s.explore;
        // A month tapped in the chart is a chip; this stays what it was tapped in.
        let name = if e.period != Period::Month && (e.zoom.is_some() || f.narrow() && !s.lens.is_empty()) { period_words(s) } else if e.zoom.is_some() { month_title(e.month.as_deref().unwrap_or(&s.today[..7]), &s.today) } else { s.asked_words() };
        words("period", name.clone(), None, Some(&icons::DOWN), t.accent).label("Months").a11y_value(name).expanded(e.choosing).on_press(|s: &mut State, tx: &mut Tx| {
            tx.blur();
            s.explore.choosing = !s.explore.choosing;
        })
    });
    let r = row().w_full().h(TOUCH).gap(12.0).center_y();
    if on.is_empty() && said.is_empty() && s.explore.zoom.is_none() {
        let filter = if f.narrow() { icon_only() } else { super::parts::tool("filter", "Filter", Some(&icons::FILTER), f).on_press(open) };
        // Where what's categorized by itself is looked after.
        let rules = s.rules.is_some().then(|| words("open-rules", "Rules", None, None, t.accent).on_press(|s: &mut State, tx: &mut Tx| s.open_rules(tx)));
        return r.child(filter).children(rules).child(el().grow(1.0)).children(months);
    }
    let zoom = s.explore.zoom.as_ref().map(|m| {
        let m = m.clone();
        super::lens::chip(month_title(&m, &s.today), f).on_press(move |s: &mut State, tx: &mut Tx| {
            s.explore.zoom = None;
            tx.haptic(rune::Haptic::Selection);
            s.look_again(tx);
        })
    });
    let chips = row().key("chips").w(0.0).grow(1.0).min_w(0.0).h(TOUCH).child(super::lens::chips(s, on, said, false, f).children(zoom)).scroll_x();
    r.gap(8.0).child(icon_only()).child(chips).children(months)
}

fn period_words(s: &State) -> String {
    Period::ALL.iter().find(|p| p.0 == s.explore.period).map_or(String::new(), |p| p.1.into())
}

/// The spans and months to choose from, under their button.
pub fn periods(s: &State, f: Frame) -> Vec<El> {
    let e = &s.explore;
    if !e.choosing {
        return vec![];
    }
    let this = s.today.get(..7).unwrap_or("").to_string();
    let whole = [(Period::Three, "Last 3 months"), (Period::Six, "Last 6 months"), (Period::Twelve, "Last 12 months")];
    let mut all: Vec<(String, Period, Option<String>)> = whole.into_iter().map(|(p, name)| (name.to_string(), p, None)).collect();
    let mut months = s.months.clone();
    months.push(this.clone());
    months.extend(e.got.iter().flat_map(|(.., x)| x.every.iter().cloned()));
    months.sort();
    months.dedup();
    all.extend(months.into_iter().rev().map(|m| (if m == this { format!("{} so far", month_name(&m)) } else { month_title(&m, &s.today) }, Period::Month, Some(m))));
    let now = e.month.clone().unwrap_or(this);
    let all = all.into_iter().map(|(name, p, m)| {
        let on = p == e.period && m.as_ref().is_none_or(|m| *m == now);
        (name, on, move |s: &mut State, tx: &mut Tx| s.use_span(p, m.clone(), tx))
    });
    super::spending::menu("periods", "Months", "period", rune::Align::End, all, |s: &mut State| s.explore.choosing = false, f)
}

fn percent(part: i64, all: i64) -> i64 {
    if all > 0 { (part as f64 / all as f64 * 100.0).round() as i64 } else { 0 }
}

/// After the sum: how much of everyone's, and of the Targets, and whether that's over.
fn beside(s: &State, f: Frame) -> Vec<(String, bool)> {
    let Some(x) = s.figures() else { return vec![] };
    let mut out = vec![];
    if let Some(all) = x.of {
        out.push((format!("{}% of everyday spending", percent(x.spent, all)), false));
    }
    if x.target > 0 {
        let target = dollars(x.target, false);
        let of = if x.one { format!("its {target} Target") } else { format!("{target} in Targets") };
        // A filter's part of every Target isn't over by itself.
        out.push((format!("{}% of {of}", percent(x.spent, x.target)), x.spent > x.target && (x.one || x.of.is_none())));
    }
    // With very large text there's room for one: how it stands.
    if f.narrow() && f.tight() && out.len() > 1 {
        out.remove(0);
    }
    out
}

/// What it comes to a month, and how that stands.
fn figures(s: &State, f: Frame) -> El {
    let t = f.t;
    let r = if f.tight() { col().min_h(figures_h(s, f)) } else { row().h(figures_h(s, f)).center_y().justify_between().gap(12.0) }.key("figures").w_full();
    let Some(x) = s.figures() else { return r };
    // Another filter's figures, with no way to this one's.
    if !x.fresh && s.live.offline {
        return r.child(text("No connection").role("status").font(SMALL).color(t.muted).wrap());
    }
    let over = x.target > 0 && x.spent > x.target && (x.one || x.of.is_none());
    let unit = if s.asked_months().is_none_or(|(a, b)| a != b) { "a month" } else if s.asked_months().is_some_and(|(a, _)| s.today.starts_with(&a)) { "so far" } else { "spent" };
    let sum = row().gap(6.0).items_baseline().child(figure("spend", dollars(x.spent, false), TITLE, if over { t.over } else { t.ink }, f)).child(text(unit).font(SMALL).color(t.muted));
    let lines = beside(s, f).into_iter().map(|(words, over)| text(words).font(FINE).color(if over { t.over } else { t.muted }).truncate());
    let lines = col().gap(1.0).children(lines);
    let lines = if f.tight() { lines.w_full() } else { lines.items_end().shrink().min_w(0.0) };
    let aloud = std::iter::once(format!("{} {unit}", dollars(x.spent, false))).chain(beside(s, f).into_iter().map(|b| b.0)).collect::<Vec<_>>().join(", ");
    r.role("status").label(aloud).child(sum.a11y_hidden()).child(lines.a11y_hidden()).opacity(if x.fresh { 1.0 } else { 0.45 })
}

/// What the bars are, and what's drawn on them.
fn switch(s: &State, f: Frame) -> El {
    let t = f.t;
    let mut r = row().key("by").role("tablist").gap(if f.narrow() { 8.0 } else if f.width < 385.0 { 12.0 } else { 16.0 });
    // All four fit, even with the largest text on the narrowest phone.
    let (bold, plain) = if f.narrow() { (FINE_BOLD, FINE) } else { (SMALL_BOLD, SMALL) };
    let (line, width, still) = (slide::line(&s.explore.slide, f.width, t.accent), f.width, f.still);
    for (c, name) in Chart::ALL {
        let on = s.explore.chart == c;
        // As wide bold as not: the names don't move as the line comes to them.
        let words = el()
            .a11y_hidden()
            .child(text(name).font(bold).opacity(0.0))
            .child(text(name).absolute(0.0, 0.0).font(if on { bold } else { plain }).color(if on { t.ink } else { t.muted }));
        let under = (on && line.is_none()).then(|| el().pin(Some(0.0), None, Some(0.0), Some(7.0)).h(2.0).radius(1.0).fill(t.accent).inert().transition(Transition::none()));
        r = r.child(row().key(format!("of-{name}")).role("tab").label(format!("By {}", if name == "Categories" { "Category".into() } else { name.trim_end_matches('s').to_string() })).a11y_selected(on).focusable(true).h(TOUCH).center_y().press_scale(motion::PRESS_WORDS).child(words).children(under).on_press(move |s: &mut State, tx: &mut Tx| s.slide_to(c as usize, width, still, tx)));
    }
    // Where the names are is read once they're laid out, before one is first tapped.
    let r = match line {
        Some(line) => r.child(line),
        None => r.on_layout_tx(move |s: &mut State, _, tx: &mut Tx| {
            s.explore.slide.read(width, tx, State::slide);
            tx.live_only();
        }),
    };
    let key = key(s, f).filter(|_| f.width >= 360.0);
    row().w_full().h(TOUCH).center_y().justify_between().gap(8.0).child(r).children(key)
}

/// What the outline is, or whatever else the bars don't say.
fn key(s: &State, f: Frame) -> Option<El> {
    let t = f.t;
    let (x, _) = s.spend()?;
    let words = |w: &str| text(w.to_string()).font(FINE).color(t.muted);
    // The next one's takes its place at once: two at a time are a smudge.
    let r = row().key(format!("key-{}", s.explore.chart as u8)).gap(5.0).center_y().a11y_hidden().transition(Transition::none());
    Some(match s.explore.chart {
        Chart::Categories if x.categories.iter().any(|c| c.target.is_some_and(|x| x > 0)) => r.child(el().size(15.0, 11.0).radius(3.0).border(1.0, outline(&t))).child(words("Target")),
        Chart::Months if x.totals.target > 0 => r.children((0..2).map(|_| el().size(5.0, 1.5).fill(outline(&t)))).child(words("Targets")),
        // The others are a month; these are all of it.
        Chart::Stores if x.months.len() > 1 => r.child(words(&format!("{} months", x.months.len()))),
        _ => return None,
    })
}

fn outline(t: &Theme) -> Color {
    t.ink.alpha(0.6)
}

// ------------------------------------------------------------ The bars

/// From a bar, aloud: on to the chart on either side, without going back to their names.
fn beside_it(bar: El, by: Chart, f: Frame) -> El {
    let (at, width, still) = (by as usize, f.width, f.still);
    [at.checked_sub(1), Some(at + 1)].into_iter().flatten().filter_map(|i| Chart::ALL.get(i).map(|c| (i, c.1))).fold(bar, |bar, (i, name)| {
        bar.a11y_action(format!("chart-{i}"), format!("Show {name}"), move |s: &mut State, tx: &mut Tx| s.slide_to(i, width, still, tx))
    })
}

struct Bar {
    /// What a tap takes.
    id: String,
    name: String,
    amount: i64,
    /// Everyone's, behind it.
    all: Option<i64>,
    target: Option<i64>,
    ink: Color,
    on: bool,
    aloud: String,
}

fn chart(s: &State, by: Chart, room: Option<f32>, f: Frame) -> El {
    let t = f.t;
    let Some((x, fresh)) = s.spend_by(by) else {
        return match s.unexplored() {
            Some(code) => missed(code, f),
            None => row().w_full().h(TOUCH * 2.0).center().child(text(if s.live.offline { "No connection" } else { "Getting these…" }).role("status").font(SMALL).color(t.muted)),
        };
    };
    let late = (!fresh).then(|| s.unexplored().map(|code| missed(code, f))).flatten();
    let inside = if by == Chart::Months { months(s, x, room.unwrap_or(150.0), f) } else { bars(s, by, x, f) };
    col().w_full().children(late).child(inside.opacity(if fresh { 1.0 } else { 0.45 }))
}

/// It couldn't be had, and the way to ask again.
pub fn missed(code: &str, f: Frame) -> El {
    row()
        .key("missed")
        .w_full()
        .min_h(TOUCH)
        .gap(12.0)
        .center_y()
        .child(text(format!("Didn't load. Code {code}")).role("status").font(SMALL).color(f.t.nice).wrap().w(0.0).grow(1.0).min_w(0.0))
        .child(words("try-again", "Try again", None, None, f.t.accent).on_press(|s: &mut State, tx: &mut Tx| s.try_again(tx)))
}

fn bars(s: &State, by: Chart, x: &Spend, f: Frame) -> El {
    let t = f.t;
    let some = x.selecting;
    let per = if x.months.len() > 1 { " a month" } else { "" };
    let all: Vec<Bar> = match by {
        Chart::Accounts => x
            .sources
            .iter()
            .map(|a| {
                let name = s.account(&a.account).map_or(a.account.clone(), |h| h.shown().to_string());
                let amount = if some { a.part.unwrap_or(a.amount) } else { a.amount };
                Bar { id: a.account.clone(), aloud: format!("{name}, {}{per}", dollars(amount, false)), name, amount, all: (some && a.part.is_some()).then_some(a.amount), target: None, ink: t.accent, on: s.lens.accounts.contains(&a.account) }
            })
            .collect(),
        Chart::Stores => x
            .stores
            .iter()
            .map(|a| Bar { id: a.store.clone(), name: a.store.clone(), amount: a.amount, all: None, target: None, ink: t.accent, on: s.lens.stores.contains(&a.store), aloud: format!("{}, {} in {} purchase{}", a.store, dollars(a.amount, false), a.purchases, if a.purchases == 1 { "" } else { "s" }) })
            .collect(),
        _ => x
            .categories
            .iter()
            .map(|c| {
                let (amount, target) = (if some { c.selected } else { c.total }, c.target.filter(|x| *x > 0));
                let over = target.filter(|x| !some && amount > *x).map(|x| amount - x);
                let of = match (target, over) {
                    (Some(x), Some(by)) => format!(" of {}, {} over", dollars(x, false), dollars(by, false)),
                    (Some(x), None) => format!(" of {}", dollars(x, false)),
                    _ => ", no Target".into(),
                };
                let everyone = if some { format!(". Everyone, {}", dollars(c.total, false)) } else { String::new() };
                Bar { id: c.name.clone(), name: c.name.clone(), amount, all: some.then_some(c.total), target, ink: if over.is_some() { t.over } else { t.accent }, on: s.lens.categories.contains(&c.name), aloud: format!("{}, {}{per}{of}{everyone}", c.name, dollars(amount, false)) }
            })
            .collect(),
    };
    if all.is_empty() {
        return row().w_full().h(TOUCH * 2.0).center().child(text("Nothing spent").font(SMALL).color(t.muted));
    }
    let most = all.iter().flat_map(|b| [Some(b.amount), b.all, b.target]).flatten().max().unwrap_or(1).max(1);
    let across = f.width - 2.0 * EDGE;
    let money = all.iter().map(|b| wide(&dollars(b.amount, false), SMALL.size)).fold(0.0, f32::max) * 1.06 + 4.0;
    let names = (all.iter().map(|b| wide(&b.name, SMALL_BOLD.size)).fold(0.0, f32::max) + 6.0).min(across * if f.tight() { 0.36 } else { 0.34 });
    let any = all.iter().any(|b| b.on);
    col().key("bars").role("group").label("Bars").w_full().children(all.into_iter().map(|b| beside_it(bar(b, most, [names, money], any, f), by, f)))
}

fn bar(b: Bar, most: i64, [names, money]: [f32; 2], any: bool, f: Frame) -> El {
    let t = f.t;
    let dim = any && !b.on;
    let share = |x: i64| (x as f32 / most as f32).clamp(0.0, 1.0);
    // Ordinary ones are grey: the blue is for the one that's chosen.
    let seen = |ink: Color| {
        let ink = if ink == t.accent && !b.on { t.bar } else { ink };
        if dim { ink.alpha(0.3) } else { ink }
    };
    let part = |key: &'static str, x: i64, ink: Color| el().key(key).absolute(0.0, 4.0).h(13.0).min_w(if x > 0 { 2.0 } else { 0.0 }).w_frac(share(x)).radius(3.0).fill(ink);
    let track = el()
        .h(21.0)
        .a11y_hidden()
        .children(b.all.map(|x| part("all", x, t.muted.alpha(if dim { 0.14 } else { 0.35 }))))
        .child(part("fill", b.amount, seen(b.ink)))
        .children(b.target.map(|x| el().key("target").absolute(0.0, 0.0).h(21.0).w_frac(share(x)).radius(4.0).border(1.0, outline(&t).alpha(if dim { 0.22 } else { 0.6 }))));
    let ink = if b.on { t.accent } else if dim { t.muted } else { t.ink };
    let name = text(b.name.clone()).font(if b.on { SMALL_BOLD } else { SMALL }).color(ink).truncate().a11y_hidden();
    let sum = text(dollars(b.amount, false)).font(if b.on { SMALL_BOLD } else { SMALL }).color(if b.ink == t.over && !dim { t.over } else { ink }).a11y_hidden();
    let r = if f.narrow() {
        col().gap(1.0).justify_center().child(row().w_full().gap(8.0).child(name.w(0.0).grow(1.0).min_w(0.0)).child(sum)).child(track.w_full())
    } else {
        row().gap(8.0).center_y().child(name.w(names)).child(track.w(0.0).grow(1.0)).child(row().w(money).justify_end().child(sum))
    };
    let id = b.id.clone();
    r.key(format!("by-{}", b.id))
        .role("button")
        .label(b.aloud)
        .checked(b.on)
        .description("Shows only its purchases")
        .focusable(true)
        .w_full()
        .h(bar_h(f))
        .press_scale(motion::PRESS_ROW)
        .on_press(move |s: &mut State, tx: &mut Tx| s.tap_bar(&id, tx))
}

/// Month by month, standing: the charts' own in full, the ones before them for the shape.
fn months(s: &State, x: &Spend, room: f32, f: Frame) -> El {
    let t = f.t;
    let n = &x.totals;
    if x.trend.is_empty() {
        return row().w_full().h(TOUCH * 2.0).center().child(text("Nothing spent").font(SMALL).color(t.muted));
    }
    let gap = if x.trend.len() > 8 { 4.0 } else { 8.0 };
    let each = (f.width - 2.0 * EDGE + gap) / x.trend.len() as f32 - gap;
    let says = each > 27.0;
    let (over, under) = (if says { 18.0 } else { 4.0 }, 20.0);
    let plot = (room - over - under - 6.0).max(40.0);
    let most = x.trend.iter().map(|m| m.total).max().unwrap_or(0).max(n.target).max(1);
    let tall = |v: i64| (v as f32 / most as f32 * plot).clamp(2.0, plot);
    let when = s.lens.from.as_ref().zip(s.lens.to.as_ref());
    let one = |m: &String| s.explore.zoom.as_ref() == Some(m) || when.is_some_and(|(a, b)| a.starts_with(m.as_str()) && b.starts_with(m.as_str()));
    let any = x.trend.iter().any(|m| one(&m.month));
    let mut sums = vec![];
    let cols: Vec<El> = x.trend.iter().map(|m| {
        let on = one(&m.month);
        let lit = if any { on } else { x.months.contains(&m.month) };
        let seen = |ink: Color| if lit { ink } else { ink.alpha(0.3) };
        let amount = if x.selecting { m.selected } else { m.total };
        let past = !x.selecting && n.target > 0 && m.total > n.target;
        let ink = if past { t.over } else if on { t.accent } else { t.bar };
        let words = if on { t.accent } else if lit { t.ink } else { t.muted };
        let name = month_name(&format!("{}-01", m.month));
        let of = if x.selecting { format!(" of {}", dollars(m.total, false)) } else if n.target > 0 { format!(", Targets {}", dollars(n.target, false)) } else { String::new() };
        let behind = x.selecting.then(|| el().key("ground").pin(Some(0.0), None, Some(0.0), Some(0.0)).h(tall(m.total)).radius(4.0).fill(t.muted.alpha(if lit { 0.35 } else { 0.14 })));
        let fill = el().key("fill").pin(Some(0.0), None, Some(0.0), Some(0.0)).h(tall(amount)).radius(4.0).fill(seen(ink));
        // Over its own part. On ground of its own where the Targets' line could cross it; everyone's bar is that already.
        let ground = if x.selecting { Color::TRANSPARENT } else { t.background };
        sums.push(el().w(0.0).grow(1.0).h_full().child(row().pin(Some(-3.0), None, Some(-3.0), Some(under + tall(amount) + 2.0)).justify_center().child(text(if each < 34.0 { super::charts::short(amount).replace('$', "") } else { super::charts::short(amount) }).font(AXIS_BOLD).color(if past && lit { t.over } else { words }).fill(ground).px(2.0))));
        let id = m.month.clone();
        let bar = col()
            .key(format!("by-{}", m.month))
            .role("button")
            .label(format!("{}, {}{of}", month_title(&m.month, &s.today), dollars(amount, false)))
            .checked(on)
            .description("Shows only its purchases")
            .focusable(true)
            .w(0.0)
            .grow(1.0)
            .h(room - 6.0)
            .justify_end()
            .press_scale(motion::PRESS_ROW)
            .child(el().w_full().h(plot).children(behind).child(fill).a11y_hidden())
            .child(row().h(under).w_full().center().child(text(if each > 24.0 { &name[..3] } else { &name[..1] }).font(if on { AXIS_BOLD } else { AXIS }).color(words).a11y_hidden()))
            .on_press(move |s: &mut State, tx: &mut Tx| s.tap_bar(&id, tx));
        beside_it(bar, Chart::Months, f)
    }).collect();
    let sums = says.then(|| row().absolute(0.0, 0.0).w_full().h(room - 6.0).gap(gap).inert().a11y_hidden().children(sums));
    let line = (n.target > 0).then(|| el().key("line").pin(Some(0.0), None, Some(0.0), Some(6.0 + under + tall(n.target))).inert().child(super::chart::dashes(f.width - 2.0 * EDGE, outline(&t))));
    el().key("months").role("group").label("Months").w_full().h(room).child(row().w_full().h(room - 6.0).gap(gap).items_end().children(cols)).children(line).children(sums)
}

// ------------------------------------------------------------ Between the halves

/// What the charts' months come to in the list: said only where it isn't the figure above already, over more than a month
/// or with the bills and the housing that everyday spending leaves out.
fn listed_sum(s: &State) -> Option<String> {
    let (n, sum) = s.listed;
    let x = s.figures().filter(|x| n > 0 && x.fresh)?;
    let months = s.spend_months() as i64;
    let more = sum - x.spent * months;
    (months > 1 || more.abs() > 100).then(|| format!("{}{}", dollars(sum, false), if more > 100 * months { " with bills" } else { "" }))
}

/// What's listed under it, how it's ordered, and the handle: dragged, or tapped for the next size.
pub fn handle(s: &State, split: Split, f: Frame) -> El {
    let t = f.t;
    let size = s.explore.size;
    let (n, parted) = (s.lines.len(), s.lines.first().is_some_and(|l| l.head.is_some()));
    let count = if n == 0 { "No purchases".to_string() } else { format!("{} purchase{}", commas(n), if n == 1 { "" } else { "s" }) };
    // In more than one part, each says its own.
    let all = (!parted).then(|| listed_sum(s)).flatten().filter(|w| wide(&count, SMALL_BOLD.size) + wide(w, SMALL.size) + 20.0 < f.width - 2.0 * EDGE - if f.width < 340.0 { 52.0 } else { 120.0 });
    let said = row()
        .key("found")
        .role("status")
        .label(all.as_ref().map_or(count.clone(), |w| format!("{count}, {w}")))
        .w(0.0)
        .grow(1.0)
        .min_w(0.0)
        .gap(7.0)
        .items_baseline()
        .child(text(count).font(SMALL_BOLD).color(t.ink).truncate())
        .children(all.map(|w| text(w).font(SMALL).color(t.muted).truncate()));
    let order = if f.width < 340.0 { super::parts::round("order", "Sort", &icons::ORDER, 20.0, t.accent).mr(-9.0) } else { words("order", s.order.name(), Some(&icons::ORDER), None, t.accent).label("Sort") };
    let order = order.a11y_value(s.order.name()).expanded(s.ordering).on_press(|s: &mut State, tx: &mut Tx| {
        s.ordering = !s.ordering;
        tx.blur();
    });
    let at = Size::ALL.iter().position(|x| x.0 == size).unwrap_or(0);
    let next = move |s: &mut State, tx: &mut Tx| {
        let mut i = at;
        // One that looks the same here is passed over.
        for _ in 0..Size::ALL.len() {
            i = (i + 1) % Size::ALL.len();
            if (split.at(Size::ALL[i].0) - split.at(size)).abs() > 1.0 {
                break;
            }
        }
        s.use_size(Size::ALL[i].0, tx)
    };
    let grip = el().key("grip").role("button").label("Size of the charts").a11y_value(Size::ALL[at].1).focusable(true).size(TOUCH * 2.0, TOUCH).child(el().absolute((TOUCH * 2.0 - 36.0) / 2.0, 6.0).size(36.0, 4.5).radius(2.25).fill(t.rim)).on_press(next);
    let now = split.now(s);
    row()
        .key("handle")
        .w_full()
        .h(HANDLE)
        .px(EDGE)
        .gap(8.0)
        .center_y()
        .fill(t.background)
        .border_sides([rule::ROW, 0.0, 0.0, 0.0], t.rim)
        .child(said)
        .child(order)
        .child(el().pin(Some((f.width - TOUCH * 2.0) / 2.0), Some(0.0), None, None).child(grip))
        .claims_drag_axis(false)
        .on_drag(move |s: &mut State, d: &mut rune::Drag, tx: &mut Tx| match d.phase {
            Phase::Down => d.data = now,
            Phase::Move => {
                if d.dy.abs() > 4.0 || s.explore.held.is_some() {
                    s.explore.held = Some((d.data + d.dy).clamp(split.shut, split.half));
                    tx.instant();
                }
            }
            Phase::Up => {
                let Some(h) = s.explore.held else { return };
                // A throw goes on a little.
                let to = if d.cancelled() { s.explore.size } else { split.nearest(h + d.velocity()[1] * 0.12) };
                s.use_size(to, tx);
            }
        })
}

pub fn commas(n: usize) -> String {
    dollars(n as i64 * 100, false).trim_start_matches('$').to_string()
}

/// At the list's end: the ones the charts' months leave out.
pub fn others(s: &State, f: Frame) -> El {
    let n = s.others;
    // Whole months up to the last leave out only what came before.
    let before = s.explore.period != Period::Month && s.explore.zoom.is_none();
    let name = format!("Show {} {}", commas(n), if before { "from before" } else { "from other months" });
    row().w_full().h(64.0).center().child(words("show-others", name, None, Some(&icons::DOWN), f.t.accent).on_press(|s: &mut State, tx: &mut Tx| s.show_others(tx)))
}

/// Over a part of the list.
pub fn head(s: &State, h: crate::state::Head, f: Frame) -> El {
    use crate::state::Head;
    let t = f.t;
    let (name, end) = match h {
        Head::Now(sum) => (format!("{} so far", month_name(&s.today)), Some(dollars(sum, false))),
        Head::Asked => (s.asked_words(), listed_sum(s)),
        Head::Others if s.listed.0 == 0 && s.lines[0].head == Some(h) => (format!("None in {}", s.asked_words()), None),
        Head::Others => ("Other months".into(), None),
    };
    row()
        .w_full()
        .h(super::spending::HEAD_H)
        .px(EDGE)
        .gap(10.0)
        .center_y()
        .justify_between()
        .fill(t.sunken)
        .child(text(name).role("heading").font(SMALL_BOLD).color(t.ink))
        .children(end.map(|e| text(e).font(FINE).color(t.muted)))
}
