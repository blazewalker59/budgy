//! Overview: how the month is going, the next purchase to categorize, where the money went, and what's coming.

use rune::{Drag, El, Phase, ScrollSpec, Transition, Tx, col, el, icon, row, text};

use super::parts::{Against, against, column, columns, rows, thing};
use super::theme::space::EDGE;
use super::theme::{shape, *};
use super::{Frame, TOUCH, figure, glyphs, icons, tiles};
use crate::model::{Coming, Overview, Purchase, away, day, dollars, month_title};
use crate::state::{Page, State, TURN};

pub fn view(s: &State, f: Frame) -> El {
    let width = f.width;
    // At rest only the month in view is built; its neighbours come while a finger or a slide needs them.
    let mut strip = col().key("months").w_full();
    let shown: Vec<usize> = if s.turning() {
        let near = s.at.saturating_sub(1)..=(s.at + 1).min(s.months.len().saturating_sub(1));
        let mut v: Vec<usize> = near.collect();
        if !v.contains(&s.pager.from) {
            v.push(s.pager.from);
        }
        v
    } else {
        vec![s.at]
    };
    for i in shown {
        let Some((o, fresh)) = s.glimpse(i) else { continue };
        let page = month(s, o, fresh, f).key(format!("month-{}", o.month)).w(width);
        let page = if i == s.pager.from { page } else { page.absolute((i as f32 - s.pager.from as f32) * width, 0.0) };
        strip = strip.child(if i == s.at { page } else { page.inert().a11y_hidden() });
    }
    let strip = strip.live_offset(s.pager.x.smooth(TURN));
    let still = f.still;
    let pager = col()
        .key("pager")
        .w_full()
        .min_h(f.height)
        .child(strip)
        .claims_drag_axis(true)
        .on_drag(move |s: &mut State, d: &mut Drag, tx: &mut Tx| match d.phase {
            Phase::Down => s.drag_down(width, tx),
            Phase::Move => {
                s.drag_move(d.dx);
                tx.live_only();
            }
            Phase::Up => s.drag_up(d.dx, d.velocity()[0], d.cancelled(), width, still, tx),
        });
    let feed = col()
        .key("overview-scroll")
        .role("main")
        .w_full()
        .h(0.0)
        .grow(1.0)
        .min_h(0.0)
        .child(pager)
        .scroll(ScrollSpec::default())
        .always_bounce_y(true);
    col().key("overview").w_full().h_full().child(header(s, f)).child(feed).children(months(s, f))
}

/// How many Categories a purchase shows at first.
const FEW: usize = 5;

/// The month, and whose spending it is.
fn header(s: &State, f: Frame) -> El {
    let t = f.t;
    let name = s.months.get(s.at).map_or(String::new(), |m| month_title(m, &s.today));
    let (width, still) = (f.width, f.still);
    let arrow = |key: &'static str, name: &'static str, glyph: &'static rune::Icon, to: Option<usize>| {
        let on = to.is_some();
        el().key(key)
            .role("button")
            .label(name)
            .focusable(true)
            .disabled(!on)
            .size(TOUCH, TOUCH)
            .center()
            .child(icon(glyph, 20.0).color(if on { t.ink } else { t.border }))
            .on_press(move |s: &mut State, tx: &mut Tx| {
                if let Some(i) = to {
                    s.turn_to(i, width, still, tx);
                }
            })
    };
    let before = s.at.checked_sub(1);
    let after = Some(s.at + 1).filter(|i| *i < s.months.len());
    let title = row()
        .center_y()
        .child(arrow("earlier", "Earlier month", &icons::LEFT, before).ml(-12.0))
        .child(
            text(name)
                .key("month-name")
                .role("button")
                .focusable(true)
                .expanded(s.choosing_month)
                .description("Chooses another month")
                .font(HEAD)
                .color(t.ink)
                .py(10.0)
                .on_press(|s: &mut State| s.choosing_month = !s.choosing_month),
        )
        .child(arrow("later", "Later month", &icons::RIGHT, after));
    // When it isn't the newest it says so, here, where a glance at the figures passes.
    let words = if !s.is_live() {
        Some("Demo".to_string())
    } else if s.live.offline {
        Some(match s.live.saves.len() {
            0 => super::door::offline(s.live.at),
            n => format!("Offline, {n} to save"),
        })
    } else {
        None
    };
    let restart = row()
        .key("account")
        .role("button")
        .label(words.clone().map_or("Account".into(), |w| format!("Account. {w}")))
        .focusable(true)
        .h(TOUCH)
        .min_w(TOUCH)
        .justify_end()
        .gap(8.0)
        .center_y()
        .children(words.map(|w| text(w).font(SMALL).color(if s.live.offline { t.muted } else { t.accent })))
        .child(icon(&icons::PERSON, 22.0).color(t.accent))
        .on_press(|s: &mut State, tx: &mut Tx| s.open_house(tx));
    let on = s.glance.lens.filters();
    let filter = super::parts::round("month-filter", "Filter", &icons::FILTER, 21.0, t.accent).on_press(|s: &mut State| s.lens_form(true));
    let end = row().center_y().child(filter).child(restart);
    // What's on, and why it isn't shown yet if it can't be.
    let chips = (!on.is_empty()).then(|| {
        let late = s.live.offline && s.glimpse(s.at).is_some_and(|(_, fresh)| !fresh);
        let chips = row().key("month-chips").w(0.0).grow(1.0).min_w(0.0).h(TOUCH).child(super::lens::chips(s, on, String::new(), true, f)).scroll_x();
        row().w_full().h(TOUCH).mt(-5.0).gap(8.0).center_y().child(chips).children(late.then(|| text("Waiting for a connection").font(FINE).color(t.muted)))
    });
    let head = col().key("header").w_full().pt(f.top).px(EDGE);
    if f.narrow() {
        return head.child(title).child(end.justify_end()).children(chips);
    }
    head.min_h(f.top + 46.0).child(row().w_full().justify_between().center_y().child(title).child(end)).children(chips)
}

/// Any month there is, newest first.
fn months(s: &State, f: Frame) -> Vec<El> {
    if !s.choosing_month {
        return vec![];
    }
    let (width, still) = (f.width, f.still);
    let all = s.months.iter().enumerate().rev().map(|(i, m)| {
        (month_title(m, &s.today), i == s.at, move |s: &mut State, tx: &mut Tx| {
            s.choosing_month = false;
            s.turn_to(i, width, still, tx);
        })
    });
    super::spending::menu("months-menu", "Month", "month-name", rune::Align::Start, all, |s: &mut State| s.choosing_month = false, f)
}

/// The next purchase to categorize and the charts both fit on the first screen: the one that asks for something is
/// first and short, and once there's nothing left to categorize it's gone and the charts have its place.
fn month(s: &State, o: &Overview, fresh: bool, f: Frame) -> El {
    let filtered = !s.glance.lens.is_empty();
    let current = o.month == o.today.get(..7).unwrap_or("");
    let mut c = col().px(EDGE).pb(f.end()).gap(14.0).child(headline(o, f)).children(super::charts::behind(s, o, f));
    // Signed in, once there's nothing left it goes with the last one's Undo.
    if current && !filtered && s.loaded && (!s.to_categorize.is_empty() || s.filed.is_some() || !s.is_live()) {
        c = c.child(categorize(s, f));
    }
    c = c.child(super::charts::view(s, o, f)).children(categories(s, o, f));
    if !o.coming_up.is_empty() {
        c = c.child(coming(s, o, f));
    }
    // Not what the filter says yet: it stays faint until the server answers.
    if fresh { c } else { c.opacity(0.35).inert() }
}

/// Spent, against the Budget, and where even spending would be by today: one line and its bar.
fn headline(o: &Overview, f: Frame) -> El {
    let t = f.t;
    let e = &o.everyday;
    let left = e.target - e.spent;
    let share = if e.target > 0 { (e.spent as f32 / e.target as f32).clamp(0.0, 1.0) } else { 0.0 };
    let over = left < 0;
    let ink = if over { t.over } else { t.accent };
    let spent = figure(format!("spent-{}", o.month), dollars(e.spent, false), super::parts::hero(&dollars(e.spent, false), f), t.ink, f);
    let spent = row().gap(6.0).items_baseline().child(spent).child(text("spent").font(SMALL).color(t.muted));
    if e.target <= 0 {
        return spent;
    }
    let words = text(if over { format!("{} over", dollars(-left, false)) } else { format!("{} left", dollars(left, false)) }).font(BODY_BOLD).color(ink);
    let of = text(format!("of {}", dollars(e.target, false))).font(SMALL).color(t.muted);
    let mut bar = el().w_full().h(8.0).radius(3.0).fill(t.border);
    bar = bar.child(el().key("fill").absolute(0.0, 0.0).h_full().w_frac(share).radius(3.0).fill(ink));
    if e.elapsed < 1.0 {
        bar = bar.child(el().key("today").absolute_frac(e.elapsed, 0.0).mt(-3.0).size(2.0, 14.0).radius(1.0).fill(t.ink));
    }
    let bar = bar.role("img").label(format!("{} of {} spent", dollars(e.spent, false), dollars(e.target, false)));
    col().w_full().gap(4.0).child(row().w_full().gap(8.0).flex_wrap().items_baseline().justify_between().child(spent).child(row().gap(5.0).items_baseline().child(words).child(of))).child(bar)
}

/// The purchases no Category has yet, one at a time: tap one and it's there, that Category's budget taking it in.
fn categorize(s: &State, f: Frame) -> El {
    let t = f.t;
    let left = s.to_categorize.len() - usize::from(s.landing.is_some());
    let mut title = row().w_full().h(28.0).center_y().justify_between().child(if left > 0 {
        row()
            .key("to-categorize")
            .role("heading")
            .label(format!("{left} to categorize"))
            .gap(6.0)
            .center_y()
            .child(row().min_w(27.0).h(27.0).px(7.0).center().radius(9.0).fill(t.accent_soft).child(figure("left-to-do", left.to_string(), BODY_BOLD, t.accent, f)))
            .child(text("to categorize").font(BODY_BOLD).color(t.accent))
    } else {
        row()
            .key("all-done")
            .gap(8.0)
            .center_y()
            .child(icon(&icons::CHECK, 20.0).color(t.accent))
            .child(text("All categorized").role("heading").font(BODY_BOLD).color(t.accent))
    });
    if let Some(d) = s.categorized_here() {
        // Room for it beside the title, however large the text.
        let glyph = (!f.narrow()).then_some(&icons::UNDO);
        let undo = super::parts::words("card-undo", "Undo", glyph, None, t.accent).description(format!("{}, in {}", d.store, d.category));
        // Taller to a finger than it looks.
        title = title.child(undo.my(-8.0).on_press(|s: &mut State, tx: &mut Tx| s.undo(tx)));
    }
    let quiet = |key: &'static str, name: &'static str, ink| super::parts::words(key, name, None, None, ink).my(-8.0);
    if s.to_categorize.is_empty() && !s.is_live() {
        title = title.child(quiet("start-over", "Start over", t.accent).on_press(|s: &mut State, tx: &mut Tx| s.start_over(tx)));
    } else if left > 1 && s.landing.is_none() {
        title = title.child(quiet("not-now", "Not now", t.muted).on_press(|s: &mut State| s.skip_top()));
    }
    let card = col().key("categorize").w_full().px(14.0).pt(10.0).pb(14.0).gap(8.0).radius(shape::FRONT).fill(t.surface).border(1.0, t.border);
    let mut card = t.lift(card).child(title);
    if let Some(p) = s.to_categorize.first().and_then(|id| s.purchase(id)) {
        // The one that's done goes out as the next comes in, side by side.
        card = card.child(col().key("up").w_full().child_exit(Transition::offset(2.0 * EDGE - f.width, 0.0)).child_exit_motion(TURN).child(purchase(s, p, f)));
    }
    // Under everything else, so nothing a finger is on its way to moves.
    card = card.children(s.categorized_here().map(|d| super::always(d, t.accent, t.muted).mb(-10.0)));
    // What slides out leaves at the card's edge.
    card.clip_rounded(shape::FRONT)
}

fn purchase(s: &State, p: &Purchase, f: Frame) -> El {
    let t = f.t;
    let landing = s.taking().filter(|_| s.landing.is_some());
    let money = text(dollars(p.amount, true)).font(HEAD).color(t.ink);
    // Once it has a Category the money is in the tile, not here.
    let money = if landing.is_some() { money.opacity(0.0).a11y_hidden() } else { money.matched(format!("money-{}", p.id)) };
    // Large text: what it cost goes under where.
    let (beside, under) = if f.narrow() { (None, Some(money)) } else { (Some(money), None) };
    let who = row()
        .w_full()
        .gap(8.0)
        .items_baseline()
        .child(text(p.store.clone()).font(HEAD).color(t.ink).truncate().shrink().min_w(0.0))
        .child(text(day(&p.date)).font(SMALL).color(t.muted).w(0.0).grow(1.0))
        .children(beside);
    let who = if f.narrow() { col().w_full().gap(2.0).child(who).children(under) } else { who };
    let names = if s.every {
        tiles::all(s, &p.suggest)
    } else {
        // The likeliest few; "More" has them all.
        p.suggest[..p.suggest.len().min(FEW)].to_vec()
    };
    let more = tiles::more_tile("all-categories", s.every, f).on_press(|s: &mut State| s.every = !s.every);
    let grid = tiles::grid(s, &names, None, Some(more), f, |name| move |s: &mut State, tx: &mut Tx| s.categorize_top(&name, tx));
    col().key(format!("purchase-{}", p.id)).w_full().gap(10.0).child(who).child(grid).transition(Transition::offset(f.width - 2.0 * EDGE, 0.0)).transition_motion(TURN, TURN)
}

fn categories(s: &State, o: &Overview, f: Frame) -> Option<El> {
    let shown: Vec<_> = o.categories.iter().filter(|r| r.name != crate::demo::UNSORTED && (r.spent != 0 || r.target.is_some())).collect();
    if shown.is_empty() {
        return None;
    }
    let lines = shown.into_iter().map(|r| {
        let lens = s.in_month(o, crate::lens::Lens::category(&r.name));
        let x = Against {
            key: format!("category-{}", r.name),
            name: &r.name,
            mark: (glyphs::of(&r.name), f.t.tag(r.tag)),
            word: "Spent",
            figures: format!("cat-{}-{}", o.month, r.name),
            now: r.spent,
            target: r.target,
            none: "–",
        };
        against(&x, f).on_press(move |s: &mut State, tx: &mut Tx| s.find_only(lens.clone(), tx))
    });
    Some(col().key("categories").w_full().child(super::parts::heading("Categories", columns(column("Spent", f), f), f)).children(lines))
}

/// The next bills, each a tap from its own page.
fn coming(s: &State, o: &Overview, f: Frame) -> El {
    let has = |x: &Coming| s.plan.as_ref().is_some_and(|p| p.bills.iter().any(|b| b.plan.id == x.plan));
    let lines = o.coming_up.iter().take(5).map(|x| {
        let when = away(&x.due, &o.today);
        let said = format!("{}, {}, {}, {when}", x.name, dollars(x.amount, false), day(&x.due));
        let (id, open) = (x.plan.clone(), has(x));
        let r = thing(Thing::Bill, x.name.clone()).due(&day(&x.due), f.t.planned).under(when, f.t.muted).amount(dollars(x.amount, false), f.t.ink, f).still(!open).build(Some(format!("coming-{}-{}", x.plan, x.due)), said, f);
        if open { r.on_press(move |s: &mut State, tx: &mut Tx| s.open_page(Page::Bill, &id, tx)) } else { r }
    });
    col().key("coming").w_full().child(super::parts::heading("Coming up", None, f)).child(rows(lines, f))
}
