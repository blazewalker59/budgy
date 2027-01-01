//! Overview's charts, one at a time in one card: Pace, Where it went, Day by day and Flow. What a finger reads shows
//! at the card's top, where the finger isn't.

use rune::{Color, Drag, El, Phase, Transition, Tx, col, el, row, text};

use super::parts::words;
use super::stage::{self, PaceInk, Touched};
use super::theme::space::EDGE;
use super::theme::{motion, rule, shape, *};
use super::{Frame, TOUCH, figure, icons, slide, tiles};
use crate::card::TABS;
use crate::model::{Overview, Purchase, Tag, day, day_named, dollars, month_shape, weekday};
use crate::state::State;

const IN: f32 = 14.0;
/// The line over every chart: its answer, or what a finger is on.
const READ: f32 = 34.0;

pub fn view(s: &State, o: &Overview, f: Frame) -> El {
    let t = f.t;
    let w = f.width - 2.0 * (EDGE + IN);
    let at = s.card.tab.min(TABS.len() - 1);
    let (wide, still, front) = (f.width - 2.0 * EDGE, f.still, i_first(s, o));
    // Another month's, beside this one, has only the chart it's on.
    let line = front.then(|| slide::line(&s.card_slide, wide, t.accent)).flatten();
    let mut tabs = row().key("card-tabs").role("tablist").w_full().h(TOUCH).gap(12.0).justify_between();
    if TABS.iter().map(|x| super::parts::wide(x.1, WORDS.size) * 1.05 + 12.0).sum::<f32>() > w + 12.0 {
        tabs = tabs.h(TOUCH * 2.0).flex_wrap();
    }
    for (i, (key, name)) in TABS.into_iter().enumerate() {
        let on = i == at;
        let mut tab = col().key(format!("card-{key}")).role("tab").label(name).checked(on).focusable(true).h(TOUCH).justify_center().press_scale(motion::PRESS_WORDS).child(text(name).font(WORDS).color(if on { t.ink } else { t.muted }));
        if on && line.is_none() {
            tab = tab.child(el().key("card-line").pin(Some(0.0), None, Some(0.0), Some(4.0)).h(rule::TAB).radius(1.5).fill(t.accent).transition(Transition::none()));
        }
        tabs = tabs.child(tab.on_press(move |s: &mut State, tx: &mut Tx| s.slide_card(i, wide, still, tx)));
    }
    let tabs = match line {
        Some(line) => tabs.child(line),
        None if front => tabs.on_layout_tx(move |s: &mut State, _, tx: &mut Tx| {
            s.card_slide.read(wide, tx, State::card_slide);
            tx.live_only();
        }),
        None => tabs,
    };
    let page = |i: usize| {
        col().px(IN).child(match i {
            0 => pace(s, o, w, f),
            1 => went(s, o, w, f),
            2 => days(s, o, w, f),
            _ => flow(s, o, w, f),
        })
    };
    let pages = if front { slide::pages(&s.card_slide, at, wide, still, page) } else { page(at).w(wide) };
    let card = col().key("charts").role("group").label("This month in charts").w_full().pt(2.0).pb(IN).radius(shape::FRONT).fill(t.surface).border(1.0, t.border);
    // A swipe over what doesn't read a finger moves along the charts.
    t.lift(card).child(col().w_full().px(IN).child(tabs)).child(pages).clip_rounded(shape::FRONT).claims_drag_axis(true).on_drag(move |s: &mut State, d: &mut Drag, tx: &mut Tx| match d.phase {
        Phase::Down => s.card_down(wide, tx),
        Phase::Move => {
            s.card_slide.moved(s.card.tab, d.dx, wide);
            tx.live_only();
        }
        Phase::Up => s.card_up(d.dx, d.velocity()[0], d.cancelled(), wide, still, tx),
    })
}

/// The line over a chart: what matters in it, strong, then the rest.
fn read(strong: String, ink: Color, rest: String, f: Frame) -> El {
    let said = format!("{strong} {rest}");
    row()
        .key("read")
        .role("status")
        .label(said.trim().to_string())
        .w_full()
        .min_h(READ)
        .gap(7.0)
        .center_y()
        .child(text(strong).font(SMALL_BOLD).color(ink).a11y_hidden())
        .child(text(rest).font(SMALL).color(f.t.muted).a11y_hidden().truncate().w(0.0).grow(1.0).min_w(0.0))
}

fn date(o: &Overview, i: usize) -> String {
    format!("{}-{:02}", o.month, i + 1)
}

fn index(date: &str) -> Option<usize> {
    date.get(8..10)?.parse::<usize>().ok()?.checked_sub(1)
}

fn names(all: &[&Purchase]) -> String {
    all.iter().take(3).map(|p| format!("{} {}", p.store, dollars(p.amount, false))).collect::<Vec<_>>().join(", ")
}

// ------------------------------------------------------------ Pace

/// Over or under, in words and the colour for it.
fn against(by: i64, what: &str, t: &Theme) -> (String, Color) {
    if by > 0 { (format!("{} over {what}", dollars(by, false)), t.over) } else { (format!("{} under {what}", dollars(-by, false)), t.accent) }
}

fn pace(s: &State, o: &Overview, w: f32, f: Frame) -> El {
    let (t, p) = (f.t, &o.pace);
    let n = p.daily.len();
    let on = s.card.day.filter(|i| *i < n);
    let bills: Vec<(usize, bool)> = o.due.iter().filter_map(|d| Some((index(&d.due)?, d.paid.is_some()))).collect();
    let paydays: Vec<usize> = o.paydays.iter().filter_map(|d| index(d)).collect();
    let upto = p.today.unwrap_or(-1);
    // Large text: how it compares with usual has a line of its own.
    let mut apart = None;
    let (first, second) = if let Some(i) = on {
        let d = date(o, i);
        let gone = i as i64 <= upto;
        let mut with: Vec<String> = o.due.iter().filter(|x| x.due == d).map(|x| format!("{} {} {}", x.name, dollars(x.amount, false), if x.paid.is_some() { "paid" } else { "due" })).collect();
        if o.paydays.contains(&d) {
            with.insert(0, "payday".into());
        }
        let bought = names(&s.on_day(o, &d));
        if !bought.is_empty() {
            with.push(bought);
        }
        let strong = if gone { format!("{} · {}", day_named(&d), dollars(p.daily[i], false)) } else { day_named(&d) };
        let mut by = vec![];
        if gone {
            by.push(format!("{} so far", dollars(p.total[i], false)));
        }
        if let Some(u) = &p.usual {
            by.push(format!("usually {}", dollars(u[i].round() as i64, false)));
        }
        if p.target > 0 {
            by.push(format!("even pace {}", dollars((p.target as f64 * (i + 1) as f64 / n as f64).round() as i64, false)));
        }
        (read(strong, t.ink, with.join(", "), f).min_h(22.0), text(by.join(" · ")).font(SMALL).color(t.ink).truncate())
    } else {
        // What's spent is the screen's own figure already: here it's how that compares.
        let mut usual = p.vs_usual.map(|x| against(x.round() as i64, "usual", &t).0);
        if f.tight() && p.target > 0 && upto >= 0 {
            apart = usual.take().map(|u| text(u).font(SMALL).color(t.muted));
        }
        let line = if p.target > 0 && upto >= 0 {
            let (words, ink) = against(p.over_pace, "even pace", &t);
            read(words, ink, usual.map_or(String::new(), |u| format!("· {u}")), f)
        } else {
            read(usual.unwrap_or_else(|| "Day by day".into()), t.ink, String::new(), f)
        };
        (line.min_h(22.0), text("").font(SMALL))
    };
    let second = if on.is_some() { row().w_full().h(20.0).center_y().child(second) } else { key(p.usual.is_some(), p.target > 0, !bills.is_empty(), !paydays.is_empty(), f) };
    let second = col().w_full().children(apart).child(second);
    let h = 132.0;
    let most = stage::pace_most(p);
    let ink = PaceInk { line: if p.over_pace > 0 && p.target > 0 { t.over } else { t.accent }, even: t.accent, muted: t.muted, ink: t.ink, grid: t.border, bill: t.planned, ground: t.surface };
    let mut plot = el()
        .key("pace-chart")
        .role("img")
        .label(format!("{} spent by now{}", dollars(o.everyday.spent, false), if p.target > 0 { format!(", {}", against(p.over_pace, "even pace", &t).0) } else { String::new() }))
        .size(w, h)
        .child(stage::pace(&o.month, p, paydays, bills, on, [w, h], grows(s, o), ink));
    for v in stage::ticks(most) {
        let y = (h - 5.0) - (v / most) as f32 * (h - 11.0);
        plot = plot.child(el().absolute(0.0, y).inert().a11y_hidden().child(text(short(v as i64)).font(AXIS).color(t.muted)));
    }
    let plot = plot.claims_drag_axis(true).on_drag(move |s: &mut State, d: &mut Drag, tx: &mut Tx| {
        let to = match d.phase {
            _ if d.cancelled() => None,
            Phase::Up => None,
            _ => Some((((d.x - 2.0) / (d.w - 8.0).max(1.0) * (n.max(2) - 1) as f32).round().max(0.0) as usize).min(n.saturating_sub(1))),
        };
        if s.card.day != to {
            s.card.day = to;
            stage::wake(tx);
            if to.is_some() {
                tx.haptic(rune::Haptic::Selection);
            }
        }
    });
    let mut marks = el().w_full().h(15.0).a11y_hidden();
    for i in (0..n).step_by(7) {
        marks = marks.child(row().absolute((2.0 + i as f32 / (n.max(2) - 1) as f32 * (w - 8.0) - 12.0).clamp(0.0, w - 24.0), 2.0).w(24.0).justify_center().child(text((i + 1).to_string()).font(AXIS).color(t.muted)));
    }
    col().child(first).child(second).child(plot.mt(8.0)).child(marks)
}

/// The month in front.
fn i_first(s: &State, o: &Overview) -> bool {
    s.months.get(s.at) == Some(&o.month)
}

/// A chart grows in as Overview opens on it. One that slides in is whole already.
fn grows(s: &State, o: &Overview) -> bool {
    i_first(s, o) && !s.card_slide.turning()
}

pub(super) fn short(cents: i64) -> String {
    let d = (cents as f64 / 100.0).round() as i64;
    if d >= 10_000 || (d >= 1000 && d % 1000 == 0) {
        format!("${}k", d / 1000)
    } else if d >= 1000 {
        format!("${:.1}k", d as f64 / 1000.0)
    } else {
        format!("${d}")
    }
}

/// What Pace's other marks are.
fn key(usual: bool, even: bool, bills: bool, pays: bool, f: Frame) -> El {
    let t = f.t;
    let dashes = |on: f32, off: f32, n: usize, ink: Color| row().gap(off).children((0..n).map(|_| el().size(on, 2.0).fill(ink)));
    let one = |mark: El, name: &'static str| row().gap(5.0).center_y().child(mark).child(text(name).font(FINE).color(t.muted));
    let all = [
        usual.then(|| one(dashes(3.0, 2.0, 4, t.muted), "Usual")),
        even.then(|| one(dashes(6.0, 3.0, 2, t.accent), "Even pace")),
        pays.then(|| one(el().size(1.5, 12.0).fill(t.accent.alpha(0.5)), "Payday")),
        bills.then(|| one(el().size(8.0, 8.0).radius(4.0).border(2.0, t.planned), "Bill")),
    ];
    row().w_full().min_h(20.0).gap(13.0).center_y().flex_wrap().a11y_hidden().children(all.into_iter().flatten())
}

// ------------------------------------------------------------ Where it went

fn percent(part: i64, all: i64) -> String {
    format!("{}%", if all > 0 { (part as f64 / all as f64 * 100.0).round() as i64 } else { 0 })
}

/// Rows of a slice's list before "more".
const ROWS: usize = 4;

fn went(s: &State, o: &Overview, w: f32, f: Frame) -> El {
    let (t, r) = (f.t, &o.rings);
    if r.total <= 0 {
        return col().child(text("Nothing spent yet").font(BODY).color(t.muted).py(40.0));
    }
    let stacked = f.tight();
    let size = if stacked { w.min(220.0) } else { (w * 0.55).clamp(150.0, 200.0) };
    let (slice, category, store) = (s.card.slice(o), s.card.category(o), s.card.store(o));
    // In the middle: all of it, or what's in front.
    let (name, value) = match (store, category, slice) {
        (Some(x), ..) => (x.store.clone(), x.amount),
        (_, Some(c), _) => (c.name.clone(), c.spent),
        (_, _, Some(x)) => (x.name.clone(), x.value),
        // The screen's own figure. A ring can't show less than nothing, so it leaves out a Category that got back more
        // than it spent; the list has those as Refunds, and comes to this.
        _ => ("Everyday".into(), o.everyday.spent),
    };
    let money = dollars(value, false);
    let middle = col()
        .absolute(0.0, 0.0)
        .size(size, size)
        .px(size * 0.23)
        .center()
        .inert()
        .child(text(name.clone()).font(FINE).color(t.muted).truncate().max_w_full())
        .child(figure("ring-money", money.clone(), HEAD, t.ink, f))
        .child(text(if slice.is_some() { percent(value, r.total) } else { String::new() }).font(FINE).color(t.muted));
    let rings = r.clone();
    let ring = el()
        .key("rings")
        .role("img")
        .label(format!("{name}, {money}. {}", r.tags.iter().map(|x| format!("{} {}", x.tag.word(), percent(x.value, r.total))).collect::<Vec<_>>().join(", ")))
        .size(size, size)
        .child(stage::ring(&o.month, r, s.card.open.as_deref(), size, grows(s, o), &t))
        .child(middle)
        // Side to side it goes round the ring; up and down, the page.
        .claims_drag_axis(true)
        .on_drag(move |s: &mut State, d: &mut Drag, tx: &mut Tx| {
            let moved = d.dx.hypot(d.dy) > 7.0;
            if moved {
                d.data = 1.0;
            }
            if d.cancelled() {
                return;
            }
            match d.phase {
                Phase::Move if d.data > 0.0 => {
                    if let Some(i) = stage::slice_at(&rings, d.w, d.x, d.y, true) {
                        s.sweep_slice(&rings.slices[i].name, tx);
                    }
                }
                Phase::Up if d.data == 0.0 => {
                    let to = stage::slice_at(&rings, d.w, d.x, d.y, false).map(|i| rings.slices[i].name.clone());
                    s.open_slice(to, tx);
                }
                _ => {}
            }
        });
    let top = if let Some(x) = slice {
        let up = match (store, &s.card.inner) {
            (Some(_), _) => category.map_or(x.name.clone(), |c| c.name.clone()),
            (None, Some(_)) => x.name.clone(),
            _ => "All".into(),
        };
        let lens = s.card_lens(o);
        let n = match (store, category) {
            (Some(x), _) => x.ids.len() as u32,
            (_, Some(c)) => c.purchases,
            _ => x.holds.iter().filter_map(|h| o.categories.iter().find(|c| c.name == *h)).map(|c| c.purchases).sum(),
        };
        let all = words("card-show", format!("{n} purchase{}", if n == 1 { "" } else { "s" }), None, Some(&icons::RIGHT), t.accent).description("Shows them in Spending").on_press(move |s: &mut State, tx: &mut Tx| s.find_only(lens.clone(), tx));
        let back = words("card-back", up, Some(&icons::LEFT), None, t.accent).on_press(|s: &mut State, tx: &mut Tx| s.card_back(tx));
        row().key("went-in").w_full().h(READ).center_y().gap(12.0).justify_between().child(back).child(all)
    } else {
        // The outer ring.
        let mut tags = row().key("went-tags").w_full().h(READ).center_y().gap(14.0).clip_x();
        for x in &r.tags {
            tags = tags.child(row().gap(5.0).center_y().child(el().size(8.0, 8.0).radius(4.0).fill(t.tag(x.tag))).child(text(x.tag.word()).font(FINE).color(t.muted)).child(text(percent(x.value, r.total)).font(FINE_BOLD).color(t.ink)));
        }
        tags
    };
    let list = list(s, o, size, f);
    let body = if stacked { col().w_full().gap(12.0).items_center().child(ring).child(list.w_full()) } else { row().w_full().gap(IN).items_start().child(ring).child(list.w(0.0).grow(1.0).min_w(0.0)) };
    col().child(top).child(body.pt(4.0))
}

/// Beside the ring: every slice by size, or what's in the one in front.
/// What Categories that got back more than they spent come to, and which: the ring has no slice for them.
fn refunds(o: &Overview) -> (i64, Vec<String>) {
    let all: Vec<_> = o.categories.iter().filter(|c| c.spent < 0).collect();
    (all.iter().map(|c| c.spent).sum(), all.into_iter().map(|c| c.name.clone()).collect())
}

fn list(s: &State, o: &Overview, h: f32, f: Frame) -> El {
    let t = f.t;
    let Some(slice) = s.card.slice(o) else {
        let mut all: Vec<_> = o.rings.slices.iter().collect();
        all.sort_by_key(|x| std::cmp::Reverse(x.value));
        let (back, from) = refunds(o);
        let each = (h / (all.len() + usize::from(back < 0)).max(1) as f32).clamp(19.0, if f.tight() { TOUCH } else { 30.0 });
        let mut c = col().key("slices");
        for x in all {
            let name = x.name.clone();
            c = c.child(
                row()
                    .key(format!("slice-{name}"))
                    .role("button")
                    .label(format!("{name}, {}", dollars(x.value, false)))
                    .focusable(true)
                    .w_full()
                    .h(each)
                    .gap(6.0)
                    .center_y()
                    .press_scale(motion::PRESS_ROW)
                    .child(el().size(8.0, 8.0).radius(2.5).fill(stage::hex(&x.color)))
                    .child(text(x.name.clone()).font(FINE).color(t.ink).truncate().w(0.0).grow(1.0).min_w(0.0))
                    .child(text(dollars(x.value, false)).font(FINE_BOLD).color(t.ink))
                    .on_press(move |s: &mut State, tx: &mut Tx| s.open_slice(Some(name.clone()), tx)),
            );
        }
        if back < 0 {
            let lens = s.in_month(o, crate::lens::Lens { categories: from.clone(), ..Default::default() });
            c = c.child(
                row()
                    .key("slice-refunds")
                    .role("button")
                    .label(format!("Refunds, {}, in {}", dollars(back, false), from.join(", ")))
                    .description("Shows them in Spending")
                    .focusable(true)
                    .w_full()
                    .h(each)
                    .gap(6.0)
                    .center_y()
                    .press_scale(motion::PRESS_ROW)
                    .child(el().size(8.0, 8.0).radius(2.5).border(1.0, t.muted))
                    .child(text("Refunds").font(FINE).color(t.muted).truncate().w(0.0).grow(1.0).min_w(0.0))
                    .child(text(dollars(back, false)).font(FINE_BOLD).color(t.muted))
                    .on_press(move |s: &mut State, tx: &mut Tx| s.find_only(lens.clone(), tx)),
            );
        }
        return c;
    };
    let ink = stage::hex(&slice.color);
    let mut all: Vec<El> = vec![];
    let key;
    if let Some(x) = s.card.store(o) {
        key = format!("at-{}", x.store);
        for p in x.ids.iter().filter_map(|id| s.purchase(id)) {
            let id = p.id.clone();
            all.push(
                row()
                    .key(format!("bought-{id}"))
                    .role("button")
                    .label(format!("{}, {}", day_named(&p.date), dollars(p.amount, true)))
                    .focusable(true)
                    .w_full()
                    .h(TOUCH)
                    .gap(8.0)
                    .center_y()
                    .justify_between()
                    .press_scale(motion::PRESS_ROW)
                    .child(text(day_named(&p.date)).font(SMALL).color(t.muted))
                    .child(text(dollars(p.amount, true)).font(SMALL_BOLD).color(t.ink))
                    .on_press(move |s: &mut State, tx: &mut Tx| s.open_sheet(&id, tx)),
            );
        }
    } else {
        // A Category's Stores, or the Categories of several together.
        let lines: Vec<(String, i64)> = match s.card.category(o) {
            Some(c) => c.stores.iter().map(|x| (x.store.clone(), x.amount)).collect(),
            None => slice.holds.iter().filter_map(|h| o.categories.iter().find(|c| c.name == *h)).map(|c| (c.name.clone(), c.spent)).collect(),
        };
        let into = s.card.category(o).is_none();
        key = format!("in-{}", s.card.category(o).map_or(&slice.name, |c| &c.name));
        let most = lines.iter().map(|x| x.1).max().unwrap_or(1);
        for (i, (name, amount)) in lines.into_iter().enumerate() {
            let to = name.clone();
            all.push(
                col()
                    // By place, so the bars slide from one Category's to the next's.
                    .key(format!("went-{i}"))
                    .role("button")
                    .label(format!("{name}, {}", dollars(amount, false)))
                    .focusable(true)
                    .w_full()
                    .h(TOUCH)
                    .gap(5.0)
                    .justify_center()
                    .press_scale(motion::PRESS_ROW)
                    .child(row().w_full().gap(8.0).child(text(name).font(SMALL).color(t.ink).truncate().w(0.0).grow(1.0).min_w(0.0)).child(text(dollars(amount, false)).font(SMALL_BOLD).color(t.ink)))
                    .child(tiles::bar(amount.max(0), most.max(1), ink, 5.0, t.border))
                    .on_press(move |s: &mut State, tx: &mut Tx| {
                        if into { s.card.inner = Some(to.clone()) } else { s.card.store = Some(to.clone()) }
                        s.card.all = false;
                        tx.haptic(rune::Haptic::Selection);
                    }),
            );
        }
    }
    let n = all.len();
    let mut c = col().key("in-slice").label(key);
    if n > ROWS + 1 && !s.card.all {
        all.truncate(ROWS);
        all.push(words("card-more", format!("{} more", n - ROWS), None, Some(&icons::DOWN), t.accent).on_press(|s: &mut State| s.card.all = true));
    }
    c = c.min_h(if f.tight() { 0.0 } else { h });
    c.children(all)
}

// ------------------------------------------------------------ Day by day

fn heat(level: u8, t: &Theme) -> Color {
    let all = if t.dark { [0x1b2c27, 0x1b3b33, 0x1c4c40, 0x1d5f4e, 0x1f755e] } else { [0xd3e9e1, 0xb8dccf, 0x9dccbb, 0x73b39d, 0x4a9a80] };
    match level {
        0 => t.sunken,
        n => Color::srgb(all[(n as usize - 1).min(4)]),
    }
}

fn days(s: &State, o: &Overview, w: f32, f: Frame) -> El {
    let (t, p) = (f.t, &o.pace);
    let (from, n) = month_shape(&o.month);
    let n = n as usize;
    let gap = 4.0;
    let (cw, ch) = ((w - 6.0 * gap) / 7.0, 40.0);
    let picked = s.card.picked.filter(|i| *i < n);
    let first = if let Some(i) = picked {
        let d = date(o, i);
        read(format!("{}, {}", weekday(&d), day_named(&d)), t.ink, if o.paydays.contains(&d) { "Payday".into() } else { String::new() }, f).child(text(dollars(p.daily.get(i).copied().unwrap_or(0), true)).font(SMALL_BOLD).color(t.ink))
    } else {
        match p.daily.iter().enumerate().max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(&a.0))).filter(|x| *x.1 > 0) {
            Some((i, x)) => read(format!("Biggest day {}", day_named(&date(o, i))), t.ink, dollars(*x, false), f),
            None => read("Nothing spent yet".into(), t.muted, String::new(), f),
        }
    };
    let mut head = row().w_full().gap(gap).h(17.0).a11y_hidden();
    for d in ["S", "M", "T", "W", "T", "F", "S"] {
        head = head.child(row().w(cw).justify_center().child(text(d).font(AXIS).color(t.muted)));
    }
    let mut c = col().gap(gap).child(head);
    let weeks = (from + n).div_ceil(7);
    for week in 0..weeks {
        let mut r = row().w_full().gap(gap);
        for d in 0..7 {
            let i = (week * 7 + d).checked_sub(from).filter(|i| *i < n);
            r = r.child(i.map_or_else(|| el().size(cw, ch), |i| cell(o, i, picked == Some(i), [cw, ch], f)));
        }
        c = c.child(r);
    }
    let mut all = col().child(first).child(c);
    if let Some(i) = picked {
        let d = date(o, i);
        let bought = s.on_day(o, &d);
        let mut under = col().key(format!("on-{d}")).w_full().pt(6.0).transition(Transition::opacity());
        for x in o.due.iter().filter(|x| x.due == d) {
            under = under.child(
                row().w_full().min_h(34.0).gap(8.0).center_y().child(text(format!("{}, {}", x.name, if x.paid.is_some() { "paid" } else { "due" })).font(SMALL).color(t.planned).truncate().w(0.0).grow(1.0).min_w(0.0)).child(text(dollars(x.amount, false)).font(SMALL_BOLD).color(t.planned)),
            );
        }
        for p in bought {
            let id = p.id.clone();
            under = under.child(
                row()
                    .key(format!("day-{id}"))
                    .role("button")
                    .label(format!("{}, {}, {}", p.store, p.category, dollars(p.amount, true)))
                    .focusable(true)
                    .w_full()
                    .h(TOUCH)
                    .gap(8.0)
                    .center_y()
                    .press_scale(motion::PRESS_ROW)
                    .child(super::parts::mark(super::glyphs::mark(s, &p.category, &t), 18.0))
                    .child(text(p.store.clone()).font(WORDS).color(t.ink).truncate().shrink().min_w(0.0))
                    .child(text(p.category.clone()).font(SMALL).color(t.muted).truncate().w(0.0).grow(1.0).min_w(0.0))
                    .child(text(dollars(p.amount, true)).font(WORDS).color(t.ink))
                    .on_press(move |s: &mut State, tx: &mut Tx| s.open_sheet(&id, tx)),
            );
        }
        all = all.child(under);
    }
    all
}

/// A day: its date, what it spent, and a mark for a payday or a bill.
fn cell(o: &Overview, i: usize, picked: bool, [w, h]: [f32; 2], f: Frame) -> El {
    let (t, p) = (f.t, &o.pace);
    let d = date(o, i);
    let amount = p.daily.get(i).copied().unwrap_or(0);
    let ahead = d.as_str() > o.today.as_str();
    let due: Vec<_> = o.due.iter().filter(|x| x.due == d).collect();
    let pay = o.paydays.contains(&d);
    let mut said = vec![day_named(&d)];
    if amount != 0 {
        said.push(dollars(amount, false));
    } else if !ahead {
        said.push("nothing spent".into());
    }
    if pay {
        said.push("payday".into());
    }
    said.extend(due.iter().map(|x| format!("{} {}", x.name, if x.paid.is_some() { "paid" } else { "due" })));
    let mut marks = row().gap(2.0).center_y();
    if pay {
        marks = marks.child(row().h(11.0).px(3.0).center().radius(5.5).fill(t.accent).child(text("$").font(rune::TextStyle::new(8.5, 700.0)).color(t.on_accent)));
    }
    for x in due.iter().take(2) {
        let dot = el().size(7.0, 7.0).radius(3.5).border(1.5, t.planned);
        marks = marks.child(if x.paid.is_some() { dot.fill(t.planned) } else { dot.fill(t.surface) });
    }
    let (wide, ring) = if picked { (2.0, t.accent) } else if d == o.today { (1.5, t.ink) } else if ahead { (1.0, t.border) } else { (1.0, Color::TRANSPARENT) };
    col()
        .key(format!("cell-{}", i + 1))
        .role("button")
        .label(said.join(", "))
        .checked(picked)
        .focusable(true)
        .size(w, h)
        .px(4.0)
        .py(3.0)
        .justify_between()
        .radius(7.0)
        .fill(if ahead { t.surface } else { heat(p.levels.get(i).copied().unwrap_or(0), &t) })
        .border(wide, ring)
        .press_scale(motion::PRESS_ICON)
        .child(row().w_full().justify_between().center_y().child(text((i + 1).to_string()).font(AXIS_BOLD).color(if ahead { t.muted } else { t.ink })).child(marks))
        .children((amount > 0).then(|| text(short(amount)).font(AXIS).color(t.ink)))
        .on_press(move |s: &mut State, tx: &mut Tx| {
            s.card.picked = (s.card.picked != Some(i)).then_some(i);
            tx.haptic(rune::Haptic::Selection);
        })
}

// ------------------------------------------------------------ Flow

fn flow(s: &State, o: &Overview, w: f32, f: Frame) -> El {
    let (t, fl) = (f.t, &o.flow);
    if fl.nodes.is_empty() {
        return col().child(text("Nothing spent yet").font(BODY).color(t.muted).py(40.0));
    }
    let inks: Vec<Color> = fl
        .nodes
        .iter()
        .map(|n| match n.kind.as_str() {
            "pay" | "left" => t.accent,
            "beyond" => t.over,
            "housing" => t.need,
            "planned" => t.planned,
            "everyday" => t.ink,
            "need" => t.tag(Tag::Need),
            "nice" => t.tag(Tag::Nice),
            "fluff" => t.tag(Tag::Fluff),
            _ => t.muted,
        })
        .collect();
    let h = if f.tight() { 300.0 } else { 236.0 };
    let laid = stage::lay(fl, [w, h], 32.0);
    let worth = |id: &str| fl.nodes.iter().find(|n| n.id == id).map(|n| n.value);
    let label = |id: &str| fl.nodes.iter().find(|n| n.id == id).map_or("", |n| n.label.as_str());
    let first = match s.card.flow {
        Some(Touched::Stream(i)) if i < fl.links.len() => {
            let l = &fl.links[i];
            read(dollars(l.value, false), t.ink, format!("{} to {}", label(&l.from), label(&l.to)), f)
        }
        Some(Touched::Bar(i)) if i < fl.nodes.len() => {
            let n = &fl.nodes[i];
            let all = worth("pay").filter(|_| n.column == 1).or_else(|| worth("everyday").filter(|_| n.column == 2));
            read(dollars(n.value, false), t.ink, format!("{}{}", n.label, all.map_or(String::new(), |a| format!(", {} of {}", percent(n.value, a), if n.column == 1 { "take-home" } else { "everyday" }))), f)
        }
        _ => match (worth("left"), worth("beyond")) {
            (Some(x), _) => read(format!("{} not spent", dollars(x, false)), t.accent, "so far".into(), f),
            (_, Some(x)) => read(format!("{} beyond take-home", dollars(x, false)), t.over, String::new(), f),
            _ => read(dollars(o.everyday.spent, false), t.ink, "where it went".into(), f),
        },
    };
    let mut plot = el().key("flow-chart").role("img").label(said(o)).size(w, h).child(stage::flow(&o.month, &laid, inks, s.card.flow, [w, h], grows(s, o)));
    for (n, b) in fl.nodes.iter().zip(&laid.bars) {
        let to = laid.bars.iter().map(|x| x.x).filter(|x| *x > b.x).fold(w, f32::min);
        plot = plot.child(
            col()
                .absolute(b.x + stage::BAR + 5.0, b.top)
                .size((to - b.x - stage::BAR - 8.0).max(0.0), b.room)
                .justify_center()
                .inert()
                .a11y_hidden()
                .child(text(n.label.clone()).font(AXIS_BOLD).color(t.ink).truncate())
                .child(text(dollars(n.value, false)).font(AXIS).color(t.ink)),
        );
    }
    let hit = laid.clone();
    let plot = plot.claims_drag_axis(true).on_drag(move |s: &mut State, d: &mut Drag, tx: &mut Tx| {
        if d.cancelled() {
            return;
        }
        let to = hit.at(d.x, d.y);
        let to = match d.phase {
            // A tap on the one in front lets go of it.
            Phase::Down => {
                d.data = if to.is_some() && to == s.card.flow { 1.0 } else { 0.0 };
                to
            }
            Phase::Move => to.or(s.card.flow),
            Phase::Up if d.data > 0.0 && d.dx.hypot(d.dy) < 7.0 => None,
            Phase::Up => s.card.flow,
        };
        if s.card.flow != to {
            s.card.flow = to;
            stage::wake(tx);
            tx.haptic(rune::Haptic::Selection);
        }
    });
    col().child(first).child(plot)
}

/// Flow in words.
fn said(o: &Overview) -> String {
    (0..3)
        .map(|c| o.flow.nodes.iter().filter(|n| n.column == c).map(|n| format!("{} {}", n.label, dollars(n.value, false))).collect::<Vec<_>>().join(", "))
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join(". Then ")
}

/// Says which Accounts are behind, so a low month isn't taken for a thrifty one.
pub fn behind(s: &State, o: &Overview, f: Frame) -> Option<El> {
    let t = f.t;
    let key = o.behind.iter().map(|b| b.account.as_str()).collect::<Vec<_>>().join("|");
    if o.behind.is_empty() || s.behind_seen == key {
        return None;
    }
    let shown = |name: &str| s.account(name).map_or(name.to_string(), |a| a.shown().to_string());
    let words = match o.behind.as_slice() {
        [one] => match &one.last {
            Some(d) => format!("{} has nothing since {}", shown(&one.account), day(d, &o.today)),
            None => format!("{} has nothing yet", shown(&one.account)),
        },
        all => format!("{} Accounts are behind", all.len()),
    };
    let one = (o.behind.len() == 1).then(|| o.behind[0].account.clone());
    Some(
        row()
            .key("behind")
            .w_full()
            .h(TOUCH)
            .center_y()
            .child(
                super::parts::words("behind-open", words, None, None, t.nice).w(0.0).grow(1.0).min_w(0.0).on_press(move |s: &mut State, tx: &mut Tx| match &one {
                    Some(name) if s.account(name).is_some() => s.find_page(crate::state::Page::Account, name, tx),
                    _ => s.tab = crate::state::Tab::Accounts,
                }),
            )
            .child(super::parts::round("behind-close", "Dismiss", &icons::CROSS, 15.0, t.muted).mr(-14.0).on_press(move |s: &mut State| s.behind_seen = key.clone())),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rings_list_comes_to_what_was_spent() {
        let s = State::demo();
        let mut some = 0;
        for o in s.views.values() {
            let back = refunds(o).0;
            assert_eq!(o.rings.slices.iter().map(|x| x.value).sum::<i64>() + back, o.everyday.spent, "{}", o.month);
            some += usize::from(back < 0);
        }
        assert!(some > 0, "no month with a refund to check");
    }
}
