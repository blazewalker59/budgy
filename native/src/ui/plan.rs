//! Plan: what the Budget leaves of the pay, each Category's Target beside what it usually costs, and the bills ahead.

use rune::{Color, El, Tx, col, el, row, text};

use super::chart::{Bar, bars, split};
use super::parts::{Against, above, act, action, against, choose, column, columns, danger, dates_w, fact, feed, now, page, part, round, rows, subtab, subtabs, thing, tool, total, words};
use super::theme::{space, *};
use super::{Frame, TOUCH, figure, glyphs, icons};
use crate::model::{Bill, BillGroup, BillLine, Cadence, Plan, PlanCategory, Slice, Split, Status, StoreIn, Tag, Unpaid, away, day, day_named, dollars, month_name, month_title};
use crate::plan::Edit;
use crate::live::Part;
use crate::state::{Page, State};

pub fn view(s: &State, f: Frame) -> El {
    let Some(p) = &s.plan else { return super::parts::on_its_way(s, Part::Plan, "Plan", f) };
    let t = f.t;
    let tab = |key: &'static str, name: &'static str, bills: bool| {
        subtab(key, name, s.on_bills == bills, 0, f).on_press(move |s: &mut State, tx: &mut Tx| {
            if s.on_bills != bills {
                (s.on_bills, s.picked) = (bills, None);
                tx.haptic(rune::Haptic::Selection);
                tx.scroll_to_instant("plan-scroll", 0.0, 0.0);
            }
        })
    };
    let new = if s.on_bills {
        tool("new-bill", "New", None, f).label("New bill").on_press(|s: &mut State| s.bill_form(None))
    } else {
        let new = tool("new-category", "New", None, f).label("New Category").on_press(|s: &mut State| s.category_form(None));
        // Whose months: a filter like any other.
        let whose = (whose(s).len() > 1).then(|| round("plan-filter", "Filter", &icons::FILTER, 20.0, t.accent).expanded(s.looks.choosing).on_press(|s: &mut State| s.looks.choosing = !s.looks.choosing));
        row().children(whose).child(new)
    };
    let head = subtabs(vec![tab("budget", "Budget", false), tab("bills", "Bills", true)], Some(new), f);
    let inside = if s.on_bills { bills(p, s, f) } else { budget(p, s, f) };
    let inside = col().gap(6.0).children(super::parts::older(s, Part::Plan, f)).child(inside.w_full().gap(space::PARTS));
    let feed = feed("plan-scroll", inside.w_full().px(space::EDGE).pt(8.0).pb(f.end()));
    col().key("plan").w_full().h_full().child(head).child(feed).children(choosing(s, f))
}

/// Who has months of their own to show. The demo has two people's made up.
fn whose(s: &State) -> Vec<String> {
    s.people().into_iter().filter(|p| s.is_live() || ["Sam", "Riley"].contains(&p.as_str())).collect()
}

fn choosing(s: &State, f: Frame) -> Vec<El> {
    if !s.looks.choosing || s.on_bills {
        return vec![];
    }
    let all = std::iter::once(None).chain(whose(s).into_iter().map(Some)).map(|who| {
        let on = s.looks.who == who;
        (who.clone().unwrap_or_else(|| "Everyone".into()), on, move |s: &mut State, tx: &mut Tx| s.plan_for(who.clone(), tx))
    });
    super::spending::menu("whose", "Whose", "plan-filter", rune::Align::End, all.collect::<Vec<_>>(), |s: &mut State| s.looks.choosing = false, f)
}

/// Only one person's months: whose, and how much of everyone's Targets they take.
fn theirs(s: &State, all: &Plan, who: &str, f: Frame) -> El {
    let t = f.t;
    let chip = row()
        .key("plan-who")
        .role("button")
        .label(format!("Only {who}. Take it off"))
        .focusable(true)
        .h(TOUCH)
        .center_y()
        .child(row().h(34.0).pl(12.0).pr(8.0).gap(5.0).center_y().radius(17.0).fill(t.accent_soft).child(text(who.to_string()).font(WORDS).color(t.accent)).child(rune::icon(&icons::CROSS, 14.0).color(t.accent)))
        .on_press(|s: &mut State, tx: &mut Tx| s.plan_for(None, tx));
    let c = col().key("theirs").w_full().gap(4.0).child(row().child(chip));
    let (Some(p), None) = (s.theirs(), s.unseen()) else {
        return c.child(match s.unseen() {
            Some(code) => super::explore::missed(code, f),
            None => text(format!("Getting {who}'s months…")).role("status").font(BODY).color(t.muted),
        });
    };
    let typical = p.spans.get(s.span).map_or(0, |x| x.typical);
    let share = (all.targets > 0).then(|| format!(", {:.0}% of everyone's Targets", typical as f64 / all.targets as f64 * 100.0)).unwrap_or_default();
    c.child(row().w_full().gap(8.0).flex_wrap().items_baseline().child(total("their-typical", dollars(typical, false), t.ink, f)).child(text(format!("a typical month{share}")).font(SMALL).color(t.muted).wrap()))
}

// ------------------------------------------------------------ Budget

fn budget(p: &Plan, s: &State, f: Frame) -> El {
    let t = f.t;
    let Some(span) = p.spans.get(s.span) else { return col() };
    let top = match &s.looks.who {
        Some(who) => theirs(s, p, who, f),
        None => take_home(p, &span.budget, &span.spends, f),
    };
    let mut c = col().key("the-budget").child(top);
    // A new Household's Plan: every one is there to give a Target.
    let new = !p.categories.iter().any(|c| c.target.is_some() || c.typical.iter().any(|x| *x != 0));
    let busy = |c: &&PlanCategory| !c.hidden && (new || c.target.is_some() || c.typical.iter().any(|x| *x != 0));
    for housing in [false, true] {
        let list: Vec<&PlanCategory> = p.categories.iter().filter(busy).filter(|c| c.housing == housing).collect();
        if list.is_empty() {
            continue;
        }
        // The first column is an average, and its name is what changes how long a one.
        let average = || {
            words("span", format!("{}-month average", span.months), None, Some(&icons::DOWN), t.accent).description("Changes how many months a typical one averages").on_press(|s: &mut State, tx: &mut Tx| {
                s.span = (s.span + 1) % s.plan.as_ref().map_or(1, |p| p.spans.len().max(1));
                tx.haptic(rune::Haptic::Selection);
            })
        };
        let (name, key) = if housing { ("Housing", "housing") } else { ("Everyday", "everyday") };
        let end = columns(if housing { column("Typically", f) } else { average() }, f);
        // Large text: it goes under the name.
        let under = (end.is_none() && !housing).then(average);
        let low = (!housing && !span.low.is_empty()).then(|| {
            let names: Vec<&str> = span.low.iter().map(|m| month_name(m)).collect();
            text(format!("{} may read low: a bank is behind", names.join(", "))).font(FINE).color(t.muted).wrap().pt(7.0)
        });
        let lines = list.into_iter().map(|r| target(s, r, f));
        c = c.child(col().key(key).w_full().child(super::parts::heading(name, end, f)).children(under).children(low).children(lines));
    }
    let shares = s.theirs().and_then(|p| p.spans.get(s.span)).unwrap_or(span);
    c = c.children(mix(&shares.mix, f));
    let rest: Vec<&PlanCategory> = p.categories.iter().filter(|c| !busy(c)).collect();
    if rest.is_empty() {
        return c;
    }
    let name = if s.empty_too { "Fewer".to_string() } else { format!("{} more with nothing in them", rest.len()) };
    let glyph = if s.empty_too { &icons::UP } else { &icons::DOWN };
    let more = words("empty-too", name, None, Some(glyph), t.accent).on_press(|s: &mut State| s.empty_too = !s.empty_too);
    let shown = if s.empty_too { rest } else { vec![] };
    c.child(col().key("more-categories").w_full().mt(-14.0).child(more).children(shown.into_iter().map(|r| target(s, r, f))))
}

/// What the Budget leaves of the pay, and where the rest of it goes.
fn take_home(p: &Plan, plan: &Split, typical: &Split, f: Frame) -> El {
    let t = f.t;
    if p.pay.monthly == 0 {
        return col()
            .key("take-home")
            .w_full()
            .gap(4.0)
            .child(total("targets", dollars(p.targets, false), t.ink, f))
            .child(text("a month in Targets").font(BODY).color(t.muted))
            .child(action("add-pay", "Add your pay to see what's left", f).on_press(|s: &mut State| s.pay_form(None)));
    }
    let over = plan.left < 0;
    let inks = [t.accent, t.need, t.planned];
    let names = ["Everyday", "Housing", "Bills"];
    let parts: Vec<(f32, Color)> = plan.parts.iter().zip(inks).map(|(p, ink)| (p.share, ink)).collect();
    let mut legend = row().w_full().gap(14.0).flex_wrap().justify_between();
    for ((part, ink), name) in plan.parts.iter().zip(inks).zip(names) {
        legend = legend.child(
            row()
                .gap(5.0)
                .center_y()
                .child(el().size(9.0, 9.0).radius(4.5).fill(ink))
                .child(text(name).font(SMALL).color(t.muted))
                .child(figure(format!("part-{name}"), dollars(part.amount, false), SMALL_BOLD, t.ink, f)),
        );
    }
    let usual = if typical.left < 0 { format!("A typical month runs {} over", dollars(-typical.left, false)) } else { format!("A typical month leaves {}", dollars(typical.left, false)) };
    let pay = words("open-pay", format!("{} of {} take-home", if over { "over" } else { "left" }, dollars(p.pay.monthly, false)), None, Some(&icons::RIGHT), if over { t.over } else { t.accent })
        .description("Opens your pay")
        .on_press(|s: &mut State, tx: &mut Tx| s.open_page(Page::Pay, "", tx));
    col()
        .key("take-home")
        .w_full()
        .gap(7.0)
        .child(row().w_full().gap(8.0).flex_wrap().items_baseline().child(total("left", dollars(plan.left.abs(), false), if over { t.over } else { t.ink }, f)).child(pay.my(-8.0)))
        .child(split(&parts, 10.0, f))
        .child(legend)
        .child(text(usual).font(FINE).color(t.muted).wrap())
}

/// A Category: what it usually costs beside its Target.
fn target(s: &State, c: &PlanCategory, f: Frame) -> El {
    let (name, span) = (c.name.clone(), s.span);
    let months = s.plan.as_ref().and_then(|p| p.spans.get(span)).map_or(3, |x| x.months as usize);
    let everyone = c.typical.get(span).copied().unwrap_or(0);
    // One person's part, with everyone's behind it.
    let (now, all, trend) = match s.theirs() {
        Some(p) => {
            let x = p.categories.iter().find(|x| x.name == c.name);
            (x.and_then(|x| x.typical.get(span).copied()).unwrap_or(0), Some(everyone), None)
        }
        None => (everyone, None, Some((c.everyday.as_slice(), months))),
    };
    let x = Against {
        key: format!("target-{}", c.name),
        name: &c.name,
        mark: (glyphs::of(&c.name), f.t.tag(c.tag)),
        word: "Typically",
        figures: format!("plan-{}", c.name),
        now,
        target: c.target,
        beside: None,
        none: if c.hidden { "Hidden" } else { "–" },
        all,
        on: false,
        trend,
    };
    against(&x, f).on_press(move |s: &mut State, tx: &mut Tx| s.open_category(&name, tx))
}

/// The web's colours for shares, in order; the last is the rest.
const MIX: [u32; 9] = [0x2f7fc1, 0xd1497f, 0xd39a2a, 0x1f9a78, 0x7d5cf0, 0xe0663f, 0x3db3c9, 0x9b7a2a, 0x6c9a3a];

/// Everyday spending as shares: a typical month's over the Targets', so one that would shrink or grow is plain.
fn mix(all: &[Slice], f: Frame) -> Option<El> {
    let t = f.t;
    if all.len() < 2 || all.iter().all(|x| x.target == 0) || all.iter().all(|x| x.typical == 0) {
        return None;
    }
    let ink = |i: usize, x: &Slice| Color::srgb(if x.name == "Everything else" { 0x8a8f93 } else { MIX[i % MIX.len()] });
    let bar = |name: &'static str, share: fn(&Slice) -> f32| {
        let parts: Vec<(f32, Color)> = all.iter().enumerate().map(|(i, x)| (share(x), ink(i, x))).collect();
        row().w_full().gap(10.0).center_y().child(text(name).font(FINE).color(t.muted).w(50.0)).child(col().w(0.0).grow(1.0).child(split(&parts, 16.0, f)))
    };
    let keys = all.iter().enumerate().map(|(i, x)| {
        let (a, b) = ((x.typical_share * 100.0).round() as i64, (x.target_share * 100.0).round() as i64);
        let moved = match b - a {
            0 => (String::new(), t.muted),
            n if n > 0 => (format!("+{n}"), t.accent),
            n => (format!("−{}", -n), t.nice),
        };
        row()
            .role("group")
            .label(format!("{}, {a}% of a typical month, {b}% of Targets", x.name))
            .w(0.0)
            .grow(1.0)
            .min_w(0.0)
            .min_h(24.0)
            .gap(6.0)
            .center_y()
            .child(el().size(9.0, 9.0).radius(2.5).fill(ink(i, x)))
            .child(text(x.name.clone()).font(SMALL).color(t.ink).truncate().w(0.0).grow(1.0).min_w(0.0))
            .child(text(if a == b { format!("{a}%") } else { format!("{a} to {b}%") }).font(SMALL).color(t.muted))
            .children((!moved.0.is_empty()).then(|| text(moved.0).font(SMALL_BOLD).color(moved.1)))
    });
    let inside = col().w_full().pt(10.0).gap(6.0).child(bar("Typical", |x| x.typical_share)).child(bar("Targets", |x| x.target_share)).child(super::parts::pairs(keys.collect(), 18.0, f).pt(4.0));
    Some(col().key("mix").w_full().child(super::parts::heading("Everyday shares", None, f)).child(inside))
}

/// Figures a month to a row, the newest first: the last six until the rest are asked for.
fn table(names: &[&'static str], all: Vec<(String, Vec<(String, Color)>)>, every: bool, f: Frame) -> El {
    let t = f.t;
    let n = all.len();
    let longest = all.iter().flat_map(|x| &x.1).map(|c| super::parts::wide(&c.0, SMALL_BOLD.size) * 1.08 + 12.0).fold(0.0, f32::max);
    let wide = longest.max(if f.tight() { 62.0 } else { 78.0 });
    // Each column as wide as its longest figure, while the months still fit beside them.
    let columns = !f.narrow() && wide * names.len() as f32 + 76.0 <= f.width - 2.0 * space::EDGE;
    let mut head = row().w_full().a11y_hidden().child(el().w(0.0).grow(1.0));
    for name in names {
        head = head.child(row().w(wide).justify_end().child(text(*name).font(FINE).color(t.muted)));
    }
    let lines = all.into_iter().take(if every || n <= 7 { n } else { 6 }).map(|(month, cells)| {
        let said = cells.iter().zip(names).filter(|(c, _)| !c.0.is_empty()).map(|(c, n)| format!("{n} {}", c.0)).collect::<Vec<_>>().join(", ");
        let mut r = row().role("group").label(format!("{month}. {said}")).w_full().min_h(32.0).center_y();
        if !columns {
            // No room for columns: each figure says what it is.
            let mut under = row().w_full().gap(12.0).flex_wrap();
            for ((x, ink), name) in cells.into_iter().zip(names).filter(|(c, _)| !c.0.is_empty()) {
                under = under.child(text(format!("{name} {x}")).font(SMALL).color(ink));
            }
            return r.child(col().w_full().py(5.0).a11y_hidden().child(text(month).font(SMALL_BOLD).color(t.ink)).child(under));
        }
        r = r.child(text(month).font(SMALL).color(t.ink).a11y_hidden().truncate().w(0.0).grow(1.0).min_w(0.0));
        for (x, ink) in cells {
            r = r.child(row().w(wide).justify_end().a11y_hidden().child(text(x).font(SMALL_BOLD).color(ink)));
        }
        r
    });
    let more = (n > 7).then(|| super::tiles::more("all-months", every, f).on_press(|s: &mut State| s.looks.months = !s.looks.months));
    col().key("by-month").w_full().children(columns.then_some(head)).child(rows(lines, f)).children(more)
}

/// The Stores behind a Category, each to put elsewhere for good, or to give a Tag of its own.
fn stores(s: &State, name: &str, f: Frame) -> Option<El> {
    let t = f.t;
    let Some(x) = s.stores_in(name) else {
        return s.unseen().map(|code| super::explore::missed(code, f));
    };
    // A rule just changed says more than the list, until that's here again.
    let rule = |x: &StoreIn| s.rules.iter().flat_map(|r| &r.rules).find(|r| r.store.eq_ignore_ascii_case(&x.store) && r.source.as_ref() == Some(&x.source)).cloned();
    let list: Vec<_> = x.stores.iter().map(|x| (x, rule(x))).filter(|(_, r)| r.as_ref().and_then(|r| r.category.as_ref()).is_none_or(|c| c == name)).collect();
    if list.is_empty() && x.moved == 0 {
        return None;
    }
    let n = list.len();
    let shown = if s.looks.stores || n <= 6 { n } else { 5 };
    let lines = list.into_iter().take(shown).map(|(x, r)| {
        let tag = r.as_ref().map_or(x.tag, |r| r.tag);
        let times = if x.purchases == 1 { "1 purchase".to_string() } else { format!("{} purchases", x.purchases) };
        let mut under = vec![times];
        if x.source != name {
            under.push(if x.source == crate::demo::UNSORTED { "by your rule".into() } else { format!("{} to your bank", x.source) });
        }
        under.extend(tag.map(|t| t.word().to_string()));
        let (under, amount) = (under.join(" · "), dollars(x.amount, false));
        let (to, from) = (StoreIn { tag, ..x.clone() }, name.to_string());
        thing(Thing::Rule, x.store.clone()).under(under.clone(), tag.map_or(t.muted, |x| t.tag(x))).amount(amount.clone(), t.ink, f).build(Some(format!("in-{}-{}", x.store, x.source)), format!("{}, {amount}, {under}", x.store), f).description("Changes where it goes").on_press(move |s: &mut State| s.open_store(&to, &from))
    });
    let end = text(if x.months == 1 { "1 month".into() } else { format!("{} months", x.months) }).font(FINE).color(t.muted);
    let more = (n > 6).then(|| super::tiles::more("all-stores", s.looks.stores, f).on_press(|s: &mut State| s.looks.stores = !s.looks.stores));
    let moved = (x.moved > 0).then(|| text(format!("And {} moved here one at a time", if x.moved == 1 { "1 purchase".into() } else { format!("{} purchases", x.moved) })).font(SMALL).color(t.muted).wrap().pt(6.0));
    Some(part("Stores", Some(end), lines, f).children(more).children(moved))
}

// ------------------------------------------------------------ A Category

pub fn tags(t: &Theme) -> [(Tag, &'static str, Color); 3] {
    Tag::ALL.map(|x| (x, x.word(), t.tag(x)))
}

pub fn groups(t: &Theme) -> [(bool, &'static str, Color); 2] {
    [(false, "Everyday", t.accent), (true, "Housing", t.need)]
}

fn kind(s: &mut State, tag: Option<Tag>, housing: Option<bool>, tx: &mut Tx) {
    let Some(c) = s.plan_category(&s.looking) else { return };
    let was = (c.tag, c.housing);
    let to = (tag.unwrap_or(c.tag), housing.unwrap_or(c.housing));
    if was != to {
        let edit = Edit::Kind { name: c.name.clone(), tag: to.0, housing: to.1, was: Some(was) };
        s.edit(edit, tx);
    }
}

/// The month picked, on the left, and what it came to.
fn picked_line(month: String, amount: String, ink: Color, f: Frame) -> El {
    row()
        .key("picked")
        .role("status")
        .label(format!("{month} {amount}"))
        .w_full()
        .gap(12.0)
        .justify_between()
        .child(text(month).font(BODY).color(f.t.muted).a11y_hidden().shrink().min_w(0.0).truncate())
        .child(text(amount).font(BODY_BOLD).color(ink).a11y_hidden())
}

/// A page's figure, what it is, and what changes it, on one line.
pub fn headed(key: &'static str, value: String, what: &str, ink: Color, change: Option<El>, f: Frame) -> El {
    // A long figure in large text has its line to itself.
    let long = change.is_some() && super::parts::wide(&value, super::parts::hero(&value, f).size) * 1.08 + 145.0 > f.width - 2.0 * space::EDGE;
    if long {
        return col().w_full().child(total(key, value, ink, f)).child(row().w_full().gap(10.0).center_y().justify_between().child(text(what.to_string()).font(SMALL).color(f.t.muted).wrap().shrink().min_w(0.0)).children(change));
    }
    let said = row().gap(8.0).flex_wrap().items_baseline().w(0.0).grow(1.0).min_w(0.0).child(total(key, value, ink, f)).child(text(what.to_string()).font(SMALL).color(f.t.muted).wrap().shrink().min_w(0.0));
    row().w_full().gap(10.0).center_y().child(said).children(change)
}

pub fn category(s: &State, f: Frame) -> El {
    let t = f.t;
    let (Some(p), Some(c)) = (&s.plan, s.plan_category(&s.looking)) else { return page("category-page", String::new(), None, el(), col(), f) };
    let typical = c.typical.get(s.span).copied().unwrap_or(0);
    let change = tool("change-target", if c.target.is_some() { "Change" } else { "Set a Target" }, None, f).label(if c.target.is_some() { "Change Target" } else { "Set a Target" }).on_press(|s: &mut State| {
        let name = s.looking.clone();
        s.target_form(&name);
    });
    let top = match c.target {
        Some(x) => headed("target", dollars(x, x % 100 != 0), "Target a month", t.ink, Some(change), f),
        None => row().w_full().justify_between().center_y().child(text("No Target").font(BODY).color(t.muted)).child(change),
    };
    let mut inside = col().gap(space::PAGE_PARTS).child(top);

    if c.all.iter().any(|x| *x != 0) {
        let last = c.everyday.len().saturating_sub(1);
        let at = s.picked.unwrap_or(last).min(last);
        let (everyday, all) = (c.everyday[at], c.all[at]);
        let over = c.target.is_some_and(|x| everyday > x);
        let shown = c.everyday.iter().zip(&c.all).zip(&p.months).map(|((e, a), m)| Bar { month: m.clone(), parts: vec![(*e, if c.target.is_some_and(|x| *e > x) { t.over } else { t.accent }), (*a - *e, t.planned)] }).collect();
        let (from, to) = (p.months.first().map_or("", |m| month_name(m)), p.months.last().map_or("", |m| month_name(m)));
        let mut h = col()
            .w_full()
            .gap(12.0)
            .child(picked_line(month_title(&p.months[at], &p.today), dollars(everyday, false), if over { t.over } else { t.ink }, f))
            .child(bars("months-chart", format!("{} by month, {from} to {to}", c.name), shown, c.target.map(|x| (x, t.ink)), at, 96.0, f));
        // A bill kept out of the Target is the violet part.
        if all != everyday {
            h = h.child(text(format!("and {} in planned bills", dollars(all - everyday, false))).font(SMALL).color(t.planned).wrap());
        }
        let mut said = format!("Typically {} a month", dollars(typical, false));
        if p.pay.monthly > 0 {
            let share = (c.target.unwrap_or(typical) as f64 / p.pay.monthly as f64 * 100.0).round();
            said += &format!(", and {} {share}% of your pay", if c.target.is_some() { "the Target is" } else { "that's" });
        }
        if let Some(x) = c.target.filter(|x| *x != typical) {
            let by = dollars((typical - x).abs(), false);
            said += &format!(". It's usually {by} {} the Target", if typical > x { "over" } else { "under" });
        }
        inside = inside.child(h.child(text(said).font(SMALL).color(t.muted).wrap()));
    }
    inside = inside.children(stores(s, &c.name, f));
    if c.all.iter().any(|x| *x != 0) {
        let bills = c.everyday.iter().zip(&c.all).any(|(e, a)| e != a);
        let mut names = vec!["Spent"];
        if bills {
            names.push("Bills");
        }
        if !c.targets.is_empty() {
            names.push("Target");
        }
        let all = (0..p.months.len()).rev().map(|i| {
            let (e, a, m) = (c.everyday[i], c.all[i], &p.months[i]);
            // The Target there was then.
            let target = c.targets.iter().rev().find(|x| x.starts_month <= *m).map(|x| x.amount);
            let mut cells = vec![(dollars(e, false), if target.is_some_and(|x| e > x) { t.over } else { t.ink })];
            if bills {
                cells.push((if a == e { String::new() } else { dollars(a - e, false) }, t.planned));
            }
            if !c.targets.is_empty() {
                cells.push((target.map_or(String::new(), |x| dollars(x, false)), t.muted));
            }
            (month_title(m, &p.today), cells)
        });
        inside = inside.child(col().w_full().child(super::parts::heading("Months", None, f)).child(table(&names, all.collect(), s.looks.months, f)));
    }
    if c.targets.len() > 1 {
        let lines = c.targets.iter().rev().map(|x| {
            row()
                .w_full()
                .min_h(36.0)
                .gap(12.0)
                .center_y()
                .justify_between()
                .child(text(format!("From {}", month_title(&x.starts_month, &p.today))).font(BODY).color(t.muted).shrink().min_w(0.0))
                .child(text(dollars(x.amount, x.amount % 100 != 0)).font(BODY_BOLD).color(t.ink))
        });
        inside = inside.child(part("Targets", None, lines, f));
    }
    inside = inside.child(
        col()
            .w_full()
            .gap(6.0)
            .child(choose("tag", &tags(&t), c.tag, |s, x, tx| kind(s, Some(x), None, tx), f))
            .child(choose("group", &groups(&t), c.housing, |s, x, tx| kind(s, None, Some(x), tx), f)),
    );
    let name = c.name.clone();
    let mut more = vec![act("see-purchases", "See its purchases", f).on_press(move |s: &mut State, tx: &mut Tx| s.show_category(&name, tx))];
    let mut edit = el();
    if c.name != crate::demo::UNSORTED {
        let (name, hidden) = (c.name.clone(), c.hidden);
        edit = tool("rename", "Rename", None, f).on_press(|s: &mut State| {
            let name = s.looking.clone();
            s.category_form(Some(&name));
        });
        more.push(now("hide", if hidden { "Show" } else { "Hide" }, f).on_press(move |s: &mut State, tx: &mut Tx| s.edit(Edit::Hide { name: name.clone(), hidden: !hidden }, tx)));
        if c.unused {
            let drop = Edit::Drop { name: c.name.clone(), tag: c.tag, housing: c.housing };
            more.push(danger("delete", "Delete", f).on_press(move |s: &mut State, tx: &mut Tx| s.edit(drop.clone(), tx)));
        }
    }
    page("category-page", c.name.clone(), Some(super::parts::mark((glyphs::of(&c.name), t.tag(c.tag)), 22.0)), edit, inside.child(above(rows(more, f), f)), f)
}

// ------------------------------------------------------------ Bills

fn bills(p: &Plan, s: &State, f: Frame) -> El {
    let t = f.t;
    let mut c = col().key("the-bills");
    if p.bills.is_empty() {
        c = c.child(text("Add a bill and it's here before it's due.").font(BODY).color(t.muted).wrap());
    } else {
        // A server that doesn't know which are over with leaves that to be worked out here.
        let all = p.by_cadence.clone().filter(|x| x.done.is_some()).unwrap_or_else(|| crate::bills::groups(&p.bills, &p.today));
        let (now, other) = if s.by_date { ("By date", "how often") } else { ("How often", "date") };
        let order = words("bills-order", now, Some(&icons::ORDER), None, t.accent).label(format!("In order of: {now}")).description(format!("Changes to {other}")).on_press(|s: &mut State, tx: &mut Tx| s.turn_bills(tx));
        let sum = headed("bills-monthly", dollars(all.monthly, false), &format!("a month · {} a year", dollars(all.yearly, false)), t.ink, Some(order), f);
        c = c.child(col().w_full().gap(8.0).child(sum).children(ahead(p, s, f)));
        c = if s.by_date { c.children(by_date(p, s, f)) } else { c.children(all.groups.iter().map(|g| group(g, p, f))).children(done(all.done.as_deref().unwrap_or_default(), p, s, f)) };
    }
    if !p.suggestions.is_empty() {
        let ideas = p.suggestions.iter().map(|x| {
            let start = Bill { name: x.store.clone(), category: x.category.clone(), store: Some(x.store.clone()), amount: x.amount, cadence: x.cadence, anchor: x.next_due.clone(), ..Bill::new(&p.today) };
            let words = col()
                .w(0.0)
                .grow(1.0)
                .min_w(0.0)
                .gap(1.0)
                .child(text(format!("Is {} a bill?", x.store)).font(BODY_BOLD).color(t.ink).wrap())
                .child(text(format!("{} {}, next about {}", dollars(x.amount, false), x.cadence.words().to_lowercase(), day(&x.next_due, &p.today))).font(SMALL).color(t.muted).wrap())
                // What it's known by.
                .children((!x.charges.is_empty()).then(|| text(x.charges.iter().map(|c| format!("{} {}", day(&c.date, &p.today), dollars(c.amount, false))).collect::<Vec<_>>().join(", ")).font(FINE).color(t.muted).wrap()));
            row().key(format!("idea-{}", x.store)).w_full().min_h(TOUCH).py(4.0).gap(10.0).center_y().child(words).child(tool(format!("plan-{}", x.store), "Plan for it", None, f).on_press(move |s: &mut State| s.bill_form(Some(start.clone()))))
        });
        c = c.child(above(rows(ideas, f), f));
    }
    c
}

/// A year of bills: what's paid every month, and on it what isn't, so the heavy months and why are plain.
fn ahead(p: &Plan, s: &State, f: Frame) -> Option<El> {
    let t = f.t;
    let months: Vec<_> = p.by_month.iter().filter(|m| m.month >= p.month).collect();
    if months.iter().all(|m| m.monthly + m.rest == 0) {
        return None;
    }
    let at = s.picked.unwrap_or(0).min(months.len() - 1);
    let m = months[at];
    let shown = months.iter().map(|m| Bar { month: m.month.clone(), parts: vec![(m.monthly, t.muted), (m.rest, t.planned)] }).collect();
    let said = months.iter().map(|m| format!("{} {}", month_name(&format!("{}-01", m.month)), dollars(m.monthly + m.rest, false))).collect::<Vec<_>>().join(", ");
    // The chart's two colours are named by what the month has of each.
    let part = |name: String, amount: i64, ink: Color| row().max_w_full().gap(5.0).center_y().child(el().size(8.0, 8.0).radius(4.0).fill(ink)).child(text(name).font(SMALL).color(t.muted).truncate().shrink().min_w(0.0)).child(text(dollars(amount, false)).font(SMALL_BOLD).color(t.ink));
    let mut has = row().w_full().min_h(40.0).gap(12.0).flex_wrap();
    if m.monthly > 0 {
        has = has.child(part("Monthly".into(), m.monthly, t.muted));
    }
    for d in &m.bills {
        if let Some(b) = p.bills.iter().find(|b| b.plan.id == d.plan).filter(|b| b.plan.cadence != Cadence::Monthly) {
            has = has.child(part(b.plan.name.clone(), d.amount, t.planned));
        }
    }
    let read = row().key("picked").role("status").w_full().gap(8.0).items_baseline().child(text(month_title(&m.month, &p.today)).font(BODY_BOLD).color(t.ink)).child(text(dollars(m.monthly + m.rest, false)).font(BODY).color(t.ink));
    Some(col().key("ahead").w_full().gap(6.0).child(read).child(has.my(-2.0)).child(bars("ahead-chart", said, shown, None, at, 74.0, f)))
}

/// How a bill's row reads beside its name: overdue only when nothing explains why it isn't paid.
fn state(b: &BillLine, today: &str, t: &Theme) -> Option<(String, Color)> {
    match (&b.unpaid, b.status) {
        (_, Status::Paused) => Some(("paused".into(), t.muted)),
        // Too long ago for a payment to match by itself.
        (u, _) if b.next.is_none() && b.over(today).is_some() => Some((
            match (b.over(today), u) {
                (Some(true), _) => "paid",
                (_, Some(Unpaid::Maybe { .. })) => "looks paid",
                _ => "no payment found",
            }
            .into(),
            t.muted,
        )),
        (Some(Unpaid::Late), _) => Some(("overdue".into(), t.over)),
        (Some(Unpaid::Maybe { .. }), _) => Some(("looks paid".into(), t.muted)),
        (Some(_), _) => Some(("due".into(), t.muted)),
        _ => None,
    }
}

/// The bills paid as often as each other: what they come to, then when each is.
fn group(g: &BillGroup, p: &Plan, f: Frame) -> El {
    let t = f.t;
    let sum = match g.cadence {
        Cadence::Monthly | Cadence::Once => dollars(g.total, false),
        _ => format!("{} · {} a month", dollars(g.total, false), dollars(g.monthly, false)),
    };
    let all: Vec<(&BillLine, String)> = g.plans.iter().filter_map(|id| p.bills.iter().find(|b| b.plan.id == *id)).map(|b| (b, b.said(&p.today))).collect();
    // As wide as its longest, so names line up.
    let w = dates_w(all.iter().map(|x| x.1.as_str()));
    let lines = all.into_iter().map(|(b, when)| {
        let (id, state) = (b.plan.id.clone(), state(b, &p.today, &t));
        let quiet = !b.plan.active || b.over(&p.today) == Some(true);
        let said = format!("{}, {}, {}{}", b.plan.name, dollars(b.plan.amount, false), when, state.as_ref().map_or(String::new(), |s| format!(", {}", s.0)));
        let r = thing(Thing::Bill, b.plan.name.clone()).quiet(quiet).amount(dollars(b.plan.amount, false), if quiet { t.muted } else { t.ink }, f);
        // Two or more dates have no room beside a name in large text.
        let r = match (f.tight() && w > 100.0, state) {
            (true, state) => r.under(state.map_or(when.clone(), |s| format!("{when} · {}", s.0)), t.planned),
            (_, Some((words, ink))) => r.due_in(&when, t.planned, w).under(words, ink),
            _ => r.due_in(&when, t.planned, w),
        };
        r.build(Some(format!("bill-{id}")), said, f).on_press(move |s: &mut State, tx: &mut Tx| s.open_page(Page::Bill, &id, tx))
    });
    part(g.cadence.group(), Some(text(sum).font(SMALL).color(t.muted)), lines, f).key(format!("bills-{}", g.cadence.group()))
}

/// One-offs over with: out of the list and its total, and here when they're asked for.
fn done(all: &[String], p: &Plan, s: &State, f: Frame) -> Option<El> {
    let t = f.t;
    let lines: Vec<(&BillLine, String)> = all.iter().filter_map(|id| p.bills.iter().find(|b| b.plan.id == *id)).map(|b| (b, b.said(&p.today))).collect();
    if lines.is_empty() {
        return None;
    }
    let open = s.looks.done;
    let button = words("bills-done", format!("{} done", lines.len()), None, Some(if open { &icons::UP } else { &icons::DOWN }), t.muted).expanded(open).on_press(|s: &mut State| s.looks.done = !s.looks.done);
    let w = dates_w(lines.iter().map(|x| x.1.as_str()));
    let list = lines.into_iter().filter(|_| open).map(|(b, when)| {
        let (id, how) = (b.plan.id.clone(), if b.plan.active { "paid" } else { "done" });
        let said = format!("{}, {}, {when}, {how}", b.plan.name, dollars(b.plan.amount, false));
        let r = thing(Thing::Bill, b.plan.name.clone()).quiet(true).amount(dollars(b.plan.amount, false), t.muted, f);
        let r = if f.tight() && w > 100.0 { r.under(format!("{when} · {how}"), t.muted) } else { r.due_in(&when, t.muted, w).under(how, t.muted) };
        r.build(Some(format!("bill-{id}")), said, f).on_press(move |s: &mut State, tx: &mut Tx| s.open_page(Page::Bill, &id, tx))
    });
    Some(col().key("done").w_full().mt(-10.0).child(button).children(open.then(|| rows(list, f))))
}

/// Every due date in order, under its month.
fn by_date(p: &Plan, s: &State, f: Frame) -> Vec<El> {
    let t = f.t;
    let n = if s.looks.months { p.by_month.len() } else { 3 };
    let mut out: Vec<El> = p.by_month.iter().take(n).filter(|m| !m.bills.is_empty()).map(|m| {
        let lines = m.bills.iter().filter_map(|d| Some((d, p.bills.iter().find(|b| b.plan.id == d.plan)?))).map(|(d, b)| {
            let paid = d.paid.is_some();
            let state = if paid { Some(("paid".to_string(), t.muted)) } else if b.next.as_ref() == Some(&d.due) {
                state(b, &p.today, &t)
            } else {
                // Too long ago for a payment to match now.
                (d.due.as_str() < p.today.as_str()).then(|| ("no payment found".into(), t.muted))
            };
            let (id, when) = (d.plan.clone(), day_named(&d.due));
            let said = format!("{}, {}, {when}{}", b.plan.name, dollars(d.amount, false), state.as_ref().map_or(String::new(), |s| format!(", {}", s.0)));
            let r = thing(Thing::Bill, b.plan.name.clone()).quiet(paid).due(&when, if paid { t.muted } else { t.planned }).amount(dollars(d.amount, false), if paid { t.muted } else { t.ink }, f);
            let r = match state {
                Some((words, ink)) => r.under(words, ink),
                None => r,
            };
            r.build(Some(format!("due-{id}-{}", d.due)), said, f).on_press(move |s: &mut State, tx: &mut Tx| s.open_page(Page::Bill, &id, tx))
        });
        // A year ahead is this month's name again.
        let again = p.by_month.iter().any(|x| x.month < m.month && x.month.get(5..) == m.month.get(5..));
        let name = if again { format!("{} {}", month_name(&m.month), &m.month[..4]) } else { month_title(&m.month, &p.today) };
        part(&name, Some(text(dollars(m.monthly + m.rest, false)).font(SMALL).color(t.muted)), lines, f).key(format!("due-{}", m.month))
    }).collect();
    if p.by_month.len() > 3 {
        out.push(super::tiles::more("bills-months", s.looks.months, f).mt(-10.0).on_press(|s: &mut State| s.looks.months = !s.looks.months));
    }
    out
}

pub fn bill(s: &State, f: Frame) -> El {
    let t = f.t;
    let found = s.plan.as_ref().and_then(|p| Some((p, p.bills.iter().find(|b| b.plan.id == s.looking)?)));
    let Some((p, b)) = found else { return page("bill-page", String::new(), None, el(), col(), f) };
    let plan = b.plan.clone();
    let edit = {
        let plan = plan.clone();
        tool("edit-bill", "Edit", None, f).on_press(move |s: &mut State| s.bill_form(Some(plan.clone())))
    };
    let next = match (&b.next, b.status) {
        (_, Status::Paused) => (if b.done(&p.today) { "Done" } else { "Paused" }.to_string(), t.muted),
        (Some(d), _) if d.as_str() < p.today.as_str() => match &b.unpaid {
            Some(Unpaid::Late) => (format!("Overdue since {}: no payment found", day(d, &p.today)), t.over),
            Some(Unpaid::Behind { account, last }) => (format!("Due {}. {} has nothing since {}, so it may be paid", day(d, &p.today), s.account(account).map_or(account.as_str(), |a| a.shown()), day(last, &p.today)), t.ink),
            Some(Unpaid::Maybe { charge }) => (format!("Due {}. {} on {} looks like it, {}", day(d, &p.today), charge.store, day(&charge.date, &p.today), dollars(charge.amount, charge.amount % 100 != 0)), t.ink),
            _ => (format!("Due {}, not posted yet", day(d, &p.today)), t.ink),
        },
        (Some(d), _) => (format!("Due {}, {}", day(d, &p.today), away(d, &p.today)), t.ink),
        (None, _) => match (b.over(&p.today), &b.unpaid) {
            (Some(true), _) => ("Paid".into(), t.muted),
            (Some(false), Some(Unpaid::Maybe { charge })) => (format!("Was due {}. {} on {} looks like it, {}", b.said(&p.today), charge.store, day(&charge.date, &p.today), dollars(charge.amount, charge.amount % 100 != 0)), t.ink),
            (Some(false), _) => (format!("Was due {}. No payment found", b.said(&p.today)), t.ink),
            _ => ("Nothing more due".into(), t.muted),
        },
    };
    let counts = if b.in_target {
        format!("Part of the {} Target", plan.category)
    } else if b.monthly > 0 {
        format!("{} a month, on top of your Targets", dollars(b.monthly, false))
    } else {
        "On top of your Targets, when it's due".into()
    };
    let top = col()
        .w_full()
        .gap(3.0)
        .child(headed("bill-amount", dollars(plan.amount, plan.amount % 100 != 0), &plan.cadence.words().to_lowercase(), t.ink, None, f))
        .child(text(next.0).font(BODY_BOLD).color(next.1).wrap())
        .child(text(counts).font(SMALL).color(t.muted).wrap());
    // One tap, and it's known by that from now on.
    let yes = matches!(b.unpaid, Some(Unpaid::Maybe { .. })).then(|| {
        let id = plan.id.clone();
        tool("paid-by", "Yes, that's it", None, f).on_press(move |s: &mut State, tx: &mut Tx| s.paid_by(&id, tx))
    });
    let turn = |key: &'static str, name: &'static str| {
        let to = Edit::Bill { to: Some(Bill { active: !plan.active, ..plan.clone() }), was: Some(plan.clone()) };
        (key, name, move |s: &mut State, tx: &mut Tx| s.edit(to.clone(), tx))
    };
    // A one-off its day has gone by, with no payment: it's done when someone says so.
    let finish = (b.over(&p.today) == Some(false)).then(|| {
        let (key, name, press) = turn("bill-done", "Mark as done");
        tool(key, name, None, f).on_press(press)
    });
    let asks = (yes.is_some() || finish.is_some()).then(|| row().flex_wrap().gap(10.0).pt(6.0).children(yes).children(finish));
    let mut inside = col().gap(space::PAGE_PARTS).child(top.children(asks));
    inside = inside.child(above(rows([fact("Category", plan.category.clone(), f), fact("Paid to", plan.store.clone().unwrap_or_else(|| "Any Store, by amount".into()), f)], f), f));
    if plan.active && !b.paid.is_empty() {
        let mut list = vec![];
        // Back to the first payment known: before that, there's nothing it was ever matched to.
        let known = b.paid.iter().rposition(|x| x.date.is_some() || x.waiting).map_or(0, |i| i + 1);
        for x in b.paid.iter().take(known.min(12)) {
            let (said, ink) = match (&x.date, x.amount) {
                (Some(d), Some(a)) => (format!("{} on {}", dollars(a, a % 100 != 0), day(d, &p.today)), t.ink),
                _ if x.waiting => ("Waiting".into(), t.muted),
                _ => ("None found".into(), t.muted),
            };
            list.push(row().w_full().min_h(36.0).py(5.0).gap(12.0).center_y().justify_between().child(text(format!("Due {}", day(&x.due, &p.today))).font(BODY).color(t.muted)).child(text(said).font(BODY).color(ink).wrap().shrink().min_w(0.0)));
        }
        if !list.is_empty() {
            inside = inside.child(part("Payments", None, list, f));
        }
    }
    let drop = Edit::Bill { to: None, was: Some(plan.clone()) };
    let pause = match (plan.active, b.over(&p.today).is_some(), b.done(&p.today)) {
        (true, true, _) => None,
        (true, ..) => Some("Pause"),
        (_, _, true) => Some("Not done"),
        _ => Some("Resume"),
    }
    .map(|name| {
        let (key, name, press) = turn("pause-bill", name);
        now(key, name, f).on_press(press)
    });
    let more = pause.into_iter().chain([
        danger("delete-bill", "Delete", f).on_press(move |s: &mut State, tx: &mut Tx| s.edit(drop.clone(), tx)),
    ]);
    page("bill-page", plan.name.clone(), None, edit, inside.child(above(rows(more, f), f)), f)
}

// ------------------------------------------------------------ Pay

pub fn pay(s: &State, f: Frame) -> El {
    let t = f.t;
    let Some(p) = &s.plan else { return page("pay-page", String::new(), None, el(), col(), f) };
    let top = headed("pay-monthly", dollars(p.pay.monthly, false), "a month, over the year", t.ink, None, f);
    let mut list = vec![];
    for x in &p.pay.schedules {
        let (one, n) = (x.schedule.clone(), &x.schedule);
        let words = format!("{}, next {}", n.cadence.words(), day(&x.next, &p.today));
        list.push(
            thing(Thing::Pay, n.name.clone())
                .under(words.clone(), t.muted)
                .amount(dollars(n.amount, n.amount % 100 != 0), t.ink, f)
                .build(Some(format!("pay-{}", n.id)), format!("{}, {}, {words}", n.name, dollars(n.amount, n.amount % 100 != 0)), f)
                .on_press(move |s: &mut State| s.pay_form(Some(one.clone()))),
        );
    }
    let mut inside = col().gap(space::PAGE_PARTS).child(top);
    let mut by_month = None;
    if p.pay.monthly > 0 && !p.pay.months.is_empty() {
        let last = p.pay.months.len() - 1;
        let at = s.picked.unwrap_or(last).min(last);
        let m = &p.pay.months[at];
        let shown = p.pay.months.iter().map(|m| Bar { month: m.month.clone(), parts: vec![(m.spent, if m.left < 0 { t.over } else { t.accent })] }).collect();
        let left = if m.left < 0 { format!("{} over", dollars(-m.left, false)) } else { format!("{} left", dollars(m.left, false)) };
        inside = inside.child(
            col()
                .w_full()
                .gap(12.0)
                .child(picked_line(month_title(&m.month, &p.today), left, if m.left < 0 { t.over } else { t.accent }, f))
                .child(bars("pay-chart", "What each month spent, against the pay".into(), shown, Some((p.pay.monthly, t.ink)), at, 96.0, f))
                .child(text(format!("{} came in, {} went out", dollars(m.received, false), dollars(m.spent, false))).font(SMALL).color(t.muted).wrap()),
        );
        let all = p.pay.months.iter().rev().map(|m| (month_title(&m.month, &p.today), vec![(dollars(m.received, false), t.muted), (dollars(m.spent, false), t.ink), (dollars(m.left, false), if m.left < 0 { t.over } else { t.accent })]));
        by_month = Some(col().w_full().child(super::parts::heading("Months", None, f)).child(table(&["Pay", "Spent", "Left"], all.collect(), s.looks.months, f)));
    }
    if !list.is_empty() {
        inside = inside.child(part("Paydays", None, list, f));
    }
    inside = inside.children(by_month);
    page("pay-page", "Take-home pay".into(), None, tool("new-pay", "Add pay", None, f).on_press(|s: &mut State| s.pay_form(None)), inside, f)
}

#[cfg(test)]
mod one_off_tests {
    use super::*;

    fn one_off(anchor: &str, paid: bool) -> (State, String) {
        let mut s = State::demo();
        let p = s.plan.as_mut().unwrap();
        p.today = "2026-12-31".into();
        let b = p.bills.iter_mut().find(|b| b.plan.cadence == Cadence::Once).unwrap();
        (b.plan.anchor, b.next, b.unpaid) = (anchor.into(), None, None);
        b.paid = vec![crate::model::Due { due: anchor.into(), date: paid.then(|| anchor.into()), amount: paid.then_some(100), waiting: false }];
        let id = b.plan.id.clone();
        (s, id)
    }

    #[test]
    fn a_one_off_gone_by_is_never_still_to_come() {
        for (paid, words) in [(false, "no payment found"), (true, "paid")] {
            let (s, id) = one_off("2026-11-27", paid);
            let p = s.plan.as_ref().unwrap();
            let b = p.bills.iter().find(|b| b.plan.id == id).unwrap();
            assert_eq!(state(b, &p.today, &crate::ui::theme::theme(true)).unwrap().0, words);
        }
    }

    #[test]
    fn a_one_offs_year_is_there_only_when_its_needed() {
        for (anchor, said) in [("2026-11-27", "Nov 27"), ("2027-11-27", "Nov 27"), ("2028-11-27", "Nov 27 ’28"), ("2025-11-27", "Nov 27 ’25")] {
            let (s, id) = one_off(anchor, false);
            let p = s.plan.as_ref().unwrap();
            assert_eq!(p.bills.iter().find(|b| b.plan.id == id).unwrap().said(&p.today), said);
        }
    }
}
