//! Overview: how the month is going, the next purchase to categorize, where the money went, and what's coming.

use rune::{Drag, El, Phase, ScrollSpec, Transition, Tx, col, el, icon, row, text};

use super::theme::space::EDGE;
use super::theme::{motion, shape, *};
use super::{Frame, TOUCH, figure, icons, tiles};
use crate::model::{CategoryRow, Overview, Purchase, day, dollars, month_title};
use crate::state::{State, TURN};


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
        let Some(o) = s.month(i) else { continue };
        let page = month(s, o, f).key(format!("month-{}", o.month)).w(width);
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
    col().key("overview").w_full().h_full().child(header(s, f)).child(feed)
}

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
        .child(text(name).key("month-name").role("heading").font(HEAD).color(t.ink))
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
    let head = col().key("header").w_full().pt(f.top).px(EDGE);
    if f.narrow() {
        return head.child(title).child(restart);
    }
    head.min_h(f.top + 52.0).child(row().w_full().justify_between().center_y().child(title).child(restart))
}

fn month(s: &State, o: &Overview, f: Frame) -> El {
    let current = o.month == o.today.get(..7).unwrap_or("");
    let mut c = col().px(EDGE).pt(12.0).pb(f.end()).gap(36.0).child(headline(o, f));
    // Signed in, once there's nothing left it goes with the last one's Undo.
    if current && s.loaded && (!s.to_categorize.is_empty() || s.filed.is_some() || !s.is_live()) {
        c = c.child(categorize(s, f));
    }
    c = c.child(categories(o, f));
    if !o.coming_up.is_empty() {
        c = c.child(coming(o, f));
    }
    c
}

/// Spent, against the Budget: the one big figure, and where even spending would be by today.
fn headline(o: &Overview, f: Frame) -> El {
    let t = f.t;
    let e = &o.everyday;
    let left = e.target - e.spent;
    let share = if e.target > 0 { (e.spent as f32 / e.target as f32).clamp(0.0, 1.0) } else { 0.0 };
    let over = left < 0;
    let ink = if over { t.over } else { t.accent };
    let mut c = col().gap(14.0).child(figure(format!("spent-{}", o.month), dollars(e.spent, false), HERO, t.ink, f));
    if e.target > 0 {
        let mut bar = el().w_full().h(12.0).radius(6.0).fill(t.border);
        bar = bar.child(el().key("fill").absolute(0.0, 0.0).h_full().w_frac(share).radius(6.0).fill(ink));
        if e.elapsed < 1.0 {
            bar = bar.child(el().key("today").absolute_frac(e.elapsed, 0.0).mt(-4.0).size(2.0, 20.0).radius(1.0).fill(t.ink));
        }
        let words = if over { format!("{} over", dollars(-left, false)) } else { format!("{} left", dollars(left, false)) };
        c = c.child(bar.role("img").label(format!("{} of {} spent", dollars(e.spent, false), dollars(e.target, false)))).child(
            row()
                .w_full()
                .justify_between()
                .child(text(words).font(BODY_BOLD).color(ink))
                .child(text(format!("of {}", dollars(e.target, false))).font(BODY).color(t.muted)),
        );
    }
    c
}

/// The purchases no Category has yet, one at a time: tap one and it's there, that Category's budget taking it in.
fn categorize(s: &State, f: Frame) -> El {
    let t = f.t;
    let quiet = |key: &'static str, name: &'static str| {
        row().key(key).role("button").label(name).focusable(true).h(TOUCH).center_y().child(text(name).font(BODY_BOLD).color(t.accent))
    };
    let left = s.to_categorize.len() - usize::from(s.landing.is_some());
    // Room for Undo beside it, however large the text.
    let heading = if f.narrow() { TILE } else { HEAD };
    let mut title = row().w_full().h(28.0).center_y().justify_between().child(if left > 0 {
        figure("to-categorize", format!("{left} to categorize"), heading, t.ink, f).role("heading")
    } else {
        row()
            .key("all-done")
            .gap(8.0)
            .center_y()
            .child(icon(&icons::CHECK, 20.0).color(t.accent))
            .child(text("All categorized").role("heading").font(heading).color(t.ink))
    });
    if let Some(d) = s.categorized_here() {
        let undo = quiet("card-undo", "Undo").description(format!("{}, in {}", d.store, d.category));
        // Taller to a finger than it looks.
        title = title.child(undo.my(-8.0).on_press(|s: &mut State, tx: &mut Tx| s.undo(tx)));
    }
    let mut card = col().key("categorize").w_full().px(16.0).pt(18.0).pb(8.0).gap(16.0).radius(shape::FRONT).fill(t.surface).child(title);
    let mut up = col()
        .key("up")
        .w_full()
        // The one that's done goes out as the next comes in, side by side.
        .child_exit(Transition::offset(2.0 * EDGE - f.width, 0.0))
        .child_exit_motion(TURN);
    if let Some(p) = s.to_categorize.first().and_then(|id| s.purchase(id)) {
        up = up.child(purchase(s, p, f));
    }
    card = card.child(up);
    let actions = if s.to_categorize.is_empty() && s.is_live() {
        el()
    } else if s.to_categorize.is_empty() {
        // The purchase's own room is empty now.
        quiet("start-over", "Start over").mt(-16.0).on_press(|s: &mut State, tx: &mut Tx| s.start_over(tx))
    } else {
        row()
            .w_full()
            .justify_between()
            .child(quiet("all-categories", if s.every { "Fewer" } else { "More" }).on_press(|s: &mut State| s.every = !s.every))
            .child(quiet("not-now", "Not now").on_press(|s: &mut State| s.skip_top()))
    };
    card.child(actions).children(s.categorized_here().map(|d| {
        // Under everything else, so nothing a finger is on its way to moves.
        super::always(d, t.accent, t.muted).pt(6.0).border_sides([1.0, 0.0, 0.0, 0.0], t.border)
    }))
    .clip_rounded(shape::FRONT)
}

fn purchase(s: &State, p: &Purchase, f: Frame) -> El {
    let t = f.t;
    let landing = s.taking().filter(|_| s.landing.is_some());
    let money = text(dollars(p.amount, true)).font(BODY_BOLD).color(t.ink);
    // Once it has a Category the money is in the tile, not here.
    let money = if landing.is_some() { money.opacity(0.0).a11y_hidden() } else { money.matched(format!("money-{}", p.id)) };
    let who = row()
        .w_full()
        .gap(12.0)
        .child(
            col()
                .w(0.0)
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(text(p.store.clone()).font(BODY_BOLD).color(t.ink).wrap())
                .child(text(day(&p.date)).font(SMALL).color(t.muted)),
        )
        .child(money);
    let every: Vec<String>;
    let names = if s.every {
        every = tiles::all(s, &p.suggest);
        &every
    } else {
        &p.suggest
    };
    let (ask, ink) = match landing {
        Some(d) => (format!("In {}", d.category), t.accent),
        None => ("Choose a Category".to_string(), t.muted),
    };
    let ask = text(ask).key("ask").role("status").font(SMALL).color(ink).truncate();
    let grid = tiles::grid(s, names, None, f, |name| move |s: &mut State, tx: &mut Tx| s.categorize_top(&name, tx));
    col()
        .key(format!("purchase-{}", p.id))
        .w_full()
        .gap(16.0)
        .child(who)
        .child(col().w_full().gap(10.0).child(ask).child(grid))
        .transition(Transition::offset(f.width - 2.0 * EDGE, 0.0))
        .transition_motion(TURN, TURN)
}

fn categories(o: &Overview, f: Frame) -> El {
    let mut c = col().key("categories").w_full().gap(4.0);
    for r in o.categories.iter().filter(|r| r.name != crate::demo::UNSORTED && (r.spent != 0 || r.target.is_some())) {
        c = c.child(category(o, r, f));
    }
    c
}

fn category(o: &Overview, r: &CategoryRow, f: Frame) -> El {
    let t = f.t;
    let over = r.target.is_some_and(|x| r.spent > x);
    let ink = if over { t.over } else { t.ink };
    let name = r.name.clone();
    let mut c = col()
        .key(format!("category-{}", r.name))
        .role("button")
        .label(match r.target {
            Some(x) => format!("{}, {} of {}", r.name, dollars(r.spent, false), dollars(x, false)),
            None => format!("{}, {}", r.name, dollars(r.spent, false)),
        })
        .focusable(true)
        .w_full()
        .py(9.0)
        .gap(8.0)
        .press_scale(motion::PRESS_ROW)
        .on_press(move |s: &mut State, tx: &mut Tx| s.show_only(crate::state::Only::Category(name.clone()), tx))
        .child(
            row()
                .w_full()
                .justify_between()
                .gap(12.0)
                .child(text(r.name.clone()).font(BODY).color(t.ink).truncate().shrink().min_w(0.0))
                .child(figure(format!("cat-{}-{}", o.month, r.name), dollars(r.spent, false), BODY_BOLD, ink, f)),
        );
    if let Some(target) = r.target.filter(|x| *x > 0) {
        c = c.child(tiles::bar(r.spent, target, if over { t.over } else { t.accent }, 6.0, t.border));
    }
    c
}

fn coming(o: &Overview, f: Frame) -> El {
    let t = f.t;
    let mut c = col().key("coming").w_full().gap(18.0).child(text("Coming up").role("heading").font(HEAD).color(t.ink));
    for x in o.coming_up.iter().take(5) {
        c = c.child(
            row()
                .key(format!("coming-{}-{}", x.plan, x.due))
                .w_full()
                .gap(12.0)
                .center_y()
                .child(text(day(&x.due)).font(BODY).color(t.planned).w(68.0))
                .child(text(x.name.clone()).font(BODY).color(t.ink).truncate().w(0.0).grow(1.0).min_w(0.0))
                .child(text(dollars(x.amount, false)).font(BODY_BOLD).color(t.ink)),
        );
    }
    c
}
