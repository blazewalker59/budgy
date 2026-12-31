//! Overview: how the month is going, the next Store to sort, where the money went, and what's coming.

use rune::{Drag, El, Phase, ScrollSpec, Transition, Tx, col, el, icon, row, text};

use super::theme::*;
use super::{Frame, TOUCH, figure, icons, tiles};
use crate::model::{CategoryRow, Overview, day, dollars, month_name};
use crate::state::{State, TURN};

const EDGE: f32 = 20.0;

pub fn view(s: &State, f: Frame) -> El {
    let width = f.width;
    // At rest only the month in view is built; its neighbours come while a finger or a slide needs them.
    let mut strip = col().key("months").w_full();
    let shown: Vec<usize> = if s.turning() {
        let near = s.at.saturating_sub(1)..=(s.at + 1).min(s.months.len() - 1);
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
    let Some(o) = s.month(s.at) else { return el() };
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
        .child(text(month_name(&o.month)).key("month-name").role("heading").font(HEAD).color(t.ink))
        .child(arrow("later", "Later month", &icons::RIGHT, after));
    col().key("header").w_full().pt(f.top).px(EDGE).min_h(f.top + 52.0).child(row().w_full().justify_between().center_y().child(title).child(text("Demo").font(SMALL).color(t.muted)))
}

fn month(s: &State, o: &Overview, f: Frame) -> El {
    let current = o.month == o.today.get(..7).unwrap_or("");
    let mut c = col().px(EDGE).pt(12.0).pb(f.end()).gap(36.0).child(headline(o, f));
    if current {
        c = c.children(sort_card(s, f));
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

/// One Store at a time: tap where it goes, and see that Category's budget take it in.
fn sort_card(s: &State, f: Frame) -> Option<El> {
    let t = f.t;
    let top = s.sort.stores.first()?;
    let landing = s.landing.is_some();
    let left = s.sort.stores.len() - usize::from(landing);
    let about = match top.purchases {
        1 => day(&top.last),
        n => format!("{n} purchases"),
    };
    let money = text(dollars(top.spent, true)).font(HEAD).color(t.ink);
    // Once it's sorted the money is in the tile, not here.
    let money = if landing { money.opacity(0.0).a11y_hidden() } else { money.matched(format!("money-{}", top.store)) };
    let who = row()
        .w_full()
        .gap(12.0)
        .child(
            col()
                .w(0.0)
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(text(top.store.clone()).font(HEAD).color(t.ink).wrap())
                .child(text(about).font(SMALL).color(t.muted)),
        )
        .child(money);
    let every: Vec<String>;
    let names = if s.every {
        every = tiles::all(s, &top.suggest);
        &every
    } else {
        &top.suggest
    };
    let grid = tiles::grid(s, names, None, f, |name| move |s: &mut State, tx: &mut Tx| s.sort_top(&name, tx));
    let one = col()
        .key(format!("store-{}", top.store))
        .w_full()
        .gap(18.0)
        .child(who)
        .child(grid)
        .transition(Transition::offset(f.width - 2.0 * EDGE, 0.0))
        .transition_motion(TURN, TURN);
    let quiet = |key: &'static str, name: &'static str| {
        row().key(key).role("button").label(name).focusable(true).h(TOUCH).center_y().child(text(name).font(BODY_BOLD).color(t.accent))
    };
    let actions = row()
        .w_full()
        .justify_between()
        .child(quiet("all-categories", if s.every { "Fewer" } else { "More" }).on_press(|s: &mut State| s.every = !s.every))
        .child(quiet("not-now", "Not now").on_press(|s: &mut State| s.skip_top()));
    Some(
        col()
            .key("sort")
            .w_full()
            .px(16.0)
            .pt(18.0)
            .pb(8.0)
            .gap(14.0)
            .radius(24.0)
            .fill(t.surface)
            .child(
                row()
                    .w_full()
                    .h(22.0)
                    .center_y()
                    .justify_between()
                    .child(match s.sorted_here() {
                        Some(d) => row()
                            .key("sorted")
                            .role("status")
                            .label(format!("{} is always in {}", d.store, d.category))
                            .gap(10.0)
                            .center_y()
                            .child(text(format!("Always in {}", d.category)).font(SMALL).color(t.muted).truncate())
                            .child(
                                // Taller to a finger than it looks.
                                row()
                                    .key("sorted-undo")
                                    .role("button")
                                    .label("Undo")
                                    .focusable(true)
                                    .h(TOUCH)
                                    .my(-11.0)
                                    .px(6.0)
                                    .center_y()
                                    .child(text("Undo").font(SMALL).color(t.accent))
                                    .on_press(|s: &mut State, tx: &mut Tx| s.undo(tx)),
                            )
                            .transition(Transition::offset(0.0, 0.0)),
                        None => text("Where does this go?").key("sort-ask").role("heading").font(SMALL).color(t.muted),
                    })
                    .child(figure("sort-left", format!("{left} to sort"), SMALL, t.muted, f)),
            )
            // The one that's done goes out as the next comes in, side by side.
            .child(
                col()
                    .key("stores")
                    .w_full()
                    .child(one)
                    .child_exit(Transition::offset(2.0 * EDGE - f.width, 0.0))
                    .child_exit_motion(TURN),
            )
            .child(actions)
            .clip_rounded(24.0),
    )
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
        .press_scale(0.98)
        .on_press(move |s: &mut State, tx: &mut Tx| s.show_only(&name, tx))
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
