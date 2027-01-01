//! What's on screen.

pub mod account_forms;
pub mod accounts;
pub mod door;
pub mod house;
pub mod banks;
pub mod icons;
pub mod lens;
pub mod chart;
pub mod forms;
pub mod glyphs;
pub mod overview;
pub mod parts;
pub mod plan;
pub mod rules;
pub mod sheet;
pub mod spending;
pub mod theme;
pub mod tiles;

use rune::{Color, Cx, El, KeyboardDismissMode, ScrollSpec, Transition, Tx, col, el, icon, row, text};

use rune_kit_core::shell::{NavigationPage, NavigationStack};
use rune_kit_core::{Kit, RollingText};

use crate::state::{Filed, Page, State, Tab};
use theme::{motion, shape, *};

/// The smallest thing a finger is asked to hit.
pub const TOUCH: f32 = 44.0;
const BAR_H: f32 = 56.0;

/// What a screen needs of this frame. Lengths are the phone's points over the text size.
#[derive(Clone, Copy)]
pub struct Frame {
    pub t: Theme,
    pub width: f32,
    pub height: f32,
    pub top: f32,
    pub bottom: f32,
    /// How much of the bottom the keyboard covers.
    pub keyboard: f32,
    /// Reduce Motion is on.
    pub still: bool,
}

impl Frame {
    /// A small phone with large text: what sits side by side elsewhere doesn't fit.
    pub fn narrow(&self) -> bool {
        self.width < 300.0
    }

    /// Columns of figures don't fit beside a name: a row puts them under it. The smallest phone, and larger text.
    pub fn tight(&self) -> bool {
        self.width < 350.0
    }

    /// Room at a list's end, so its last row clears the tabs.
    pub fn end(&self) -> f32 {
        self.bottom + BAR_H + 32.0
    }
}

/// A figure whose digits roll when it changes.
pub fn figure(key: impl Into<String>, value: String, font: rune::TextStyle, ink: rune::Color, f: Frame) -> El {
    let said = value.clone();
    RollingText::new(key, value).font(font).color(ink).reduced_motion(f.still).build(&Kit::neutral(f.t.dark)).label(said)
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let zoom = cx.system_text_scale().clamp(0.9, 1.4);
    cx.zoom(zoom);
    let [top, _, bottom, _] = cx.safe_area().map(|v| v / zoom);
    let (width, height) = cx.window_size();
    let f = Frame { t: theme(cx.system_dark()), width, height, top, bottom, keyboard: cx.keyboard_inset() / zoom, still: cx.is_reduced_motion() };
    if let Some(door) = door::view(s, f) {
        return col().key("root").w_full().h_full().fill(f.t.background).child(door);
    }
    let body = NavigationStack::new("nav", &s.nav)
        .bind(|s: &mut State| &mut s.nav)
        .label("Budgy")
        .pad_bottom_safe_area(false)
        .reduced_motion(f.still)
        .motion(motion::PAGE)
        .page(move |p| {
            let (key, page) = match (p, s.tab) {
                (Page::Rules, _) => ("rules", rules::view(s, f)),
                (Page::Category, _) => ("category", plan::category(s, f)),
                (Page::Bill, _) => ("bill", plan::bill(s, f)),
                (Page::Pay, _) => ("pay", plan::pay(s, f)),
                (Page::Banks, _) => ("banks", banks::view(s, f)),
                (Page::House, _) => ("house", house::view(s, f)),
                (Page::Account, _) => ("account", accounts::one(s, f)),
                (Page::Tabs, Tab::Accounts) => ("tabs", accounts::view(s, f)),
                (Page::Tabs, Tab::Plan) => ("tabs", plan::view(s, f)),
                (Page::Tabs, Tab::Overview) => ("tabs", overview::view(s, f)),
                (Page::Tabs, Tab::Spending) => ("tabs", spending::view(s, f)),
            };
            NavigationPage::new(key, "", page).hide_bar(true).background(f.t.background)
        })
        .build(&Kit::neutral(f.t.dark));
    col().key("root").w_full().h_full().fill(f.t.background).child(body).child(tabs(s, f)).children(asked(s, f).or_else(|| undo(s, f))).children(sheet::view(s, f)).children(rules::sheet(s, f)).children(forms::sheet(s, f))
}

/// The Store Rule there is to make of what was just done. Never made by itself, and it says what it does.
pub fn always(d: &Filed, ink: Color, done: Color) -> El {
    let r = row().key("always").w_full().min_h(TOUCH).center_y().gap(8.0);
    if d.always {
        return r.role("status").child(icon(&icons::CHECK, 16.0).color(done)).child(
            text(format!("{} always goes in {}", d.store, d.category)).font(SMALL).color(done).wrap().w(0.0).grow(1.0).min_w(0.0),
        );
    }
    let words = format!("Always put {} in {}", d.store, d.category);
    r.role("button")
        .label(words.clone())
        .focusable(true)
        .press_scale(motion::PRESS_ROW)
        .child(icon(&icons::RULE, 17.0).color(ink))
        .child(text(words).font(SMALL).color(ink).wrap().w(0.0).grow(1.0).min_w(0.0))
        .on_press(|s: &mut State, tx: &mut Tx| s.always(tx))
}

/// What a save came back with: someone else's change, for the person to choose between, or the server's words.
fn asked(s: &State, f: Frame) -> Option<El> {
    let t = f.t;
    let key = |key: &'static str, name: String| {
        row()
            .key(key)
            .role("button")
            .label(name.clone())
            .focusable(true)
            .h(TOUCH)
            .center_y()
            .shrink()
            .min_w(0.0)
            .child(text(name).font(BODY_BOLD).color(t.background).truncate())
    };
    let (words, keys) = if let Some(c) = &s.live.conflict {
        let keep = key("keep", c.keep.clone()).on_press(|s: &mut State| s.live.conflict = None);
        let mine = key("use-mine", c.instead.clone()).on_press(|s: &mut State, tx: &mut Tx| s.use_mine(tx));
        (c.title.clone(), row().w_full().justify_between().gap(16.0).child(keep).child(mine))
    } else {
        let words = s.live.notice.clone()?;
        (words, row().w_full().justify_end().child(key("notice-ok", "OK".into()).on_press(|s: &mut State| s.live.notice = None)))
    };
    let bar = col()
        .key("asked")
        .role("alert")
        .w_full()
        .px(18.0)
        .pt(14.0)
        .pb(4.0)
        .gap(2.0)
        .radius(shape::FRONT)
        .fill(t.ink)
        .child(text(words).font(BODY).color(t.background).wrap())
        .child(keys)
        .transition(Transition::offset(0.0, 160.0))
        .motion(motion::BAR);
    Some(el().key("asked-place").pin(Some(12.0), None, Some(12.0), Some(f.bottom + BAR_H + 10.0)).raise().child(bar))
}

/// What was just changed, and Undo.
fn done(key: &'static str, words: String, press: fn(&mut State, &mut Tx), f: Frame) -> El {
    let t = f.t;
    let undo = parts::words(key, "Undo", Some(&icons::UNDO), None, t.background).px(12.0);
    let bar = row()
        .key("done-bar")
        .role("status")
        .label(words.clone())
        .w_full()
        .pl(18.0)
        .pr(8.0)
        .py(5.0)
        .center_y()
        .radius(shape::FRONT)
        .fill(t.ink)
        .child(text(words).font(BODY_BOLD).color(t.background).wrap().w(0.0).grow(1.0).min_w(0.0))
        .child(undo.on_press(press))
        .transition(Transition::offset(0.0, 130.0))
        .motion(motion::BAR);
    el().key("undo-place").pin(Some(12.0), None, Some(12.0), Some(f.bottom + BAR_H + 10.0)).raise().child(bar)
}

/// A sheet from the bottom, as tall as it needs to be, clear of the keyboard.
pub fn panel(key: &'static str, name: &str, inside: El, foot: Option<El>, f: Frame, close: fn(&mut State)) -> Vec<El> {
    let t = f.t;
    let typing = f.keyboard > f.bottom;
    let below = if foot.is_some() { 66.0 } else { 0.0 };
    let sheet = col()
        .key(format!("{key}-sheet"))
        .pin(Some(0.0), None, Some(0.0), Some(0.0))
        .raise()
        .role("dialog")
        .label(name.to_string())
        .modal(true, close)
        .pt(26.0)
        .pb(if typing { f.keyboard + 12.0 } else { f.bottom + 12.0 })
        .corners([shape::SHEET, shape::SHEET, 0.0, 0.0])
        .fill(t.surface)
        .child(
            col()
                .key(format!("{key}-scroll"))
                .w_full()
                .max_h(if typing { f.height - f.keyboard - f.top - 60.0 - below } else { f.height * 0.76 - below })
                .child(inside.px(20.0))
                .scroll(ScrollSpec::default())
                .keyboard_dismiss_mode(KeyboardDismissMode::OnDrag),
        )
        // What stays in reach however far it scrolls.
        .children(foot.map(|x| col().w_full().px(20.0).pt(12.0).child(x)))
        .transition(Transition::offset(0.0, 520.0))
        .transition_motion(motion::SHEET_IN, motion::SHEET_OUT);
    let scrim = el()
        .key(format!("{key}-scrim"))
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .raise()
        .a11y_hidden()
        .fill(Color::BLACK.alpha(if t.dark { 0.55 } else { 0.32 }))
        .on_press(close)
        .focusable(false);
    vec![scrim, sheet]
}

/// What was just done, with Undo and, apart, "Always" for its Store.
fn undo(s: &State, f: Frame) -> Option<El> {
    let t = f.t;
    if let Some(r) = &s.ruled {
        return Some(done("undo-rule", r.words.clone(), |s: &mut State, tx: &mut Tx| s.undo_rule(tx), f));
    }
    if let Some(e) = &s.edited {
        return Some(done("undo-edit", e.words.clone(), |s: &mut State, tx: &mut Tx| s.undo_edit(tx), f));
    }
    let d = s.filed.as_ref().filter(|_| s.categorized_here().is_none())?;
    let undo = parts::words("undo", "Undo", Some(&icons::UNDO), None, t.background).px(12.0);
    let said = row()
        .w_full()
        .center_y()
        .child(text(format!("In {}", d.category)).font(BODY_BOLD).color(t.background).truncate().w(0.0).grow(1.0).min_w(0.0))
        .child(undo.on_press(|s: &mut State, tx: &mut Tx| s.undo(tx)));
    let bar = col()
        .key("undo-bar")
        .role("status")
        .label(format!("{} is in {}", d.store, d.category))
        .w_full()
        .pl(18.0)
        .pr(8.0)
        .py(5.0)
        .radius(shape::FRONT)
        .fill(t.ink)
        .child(said)
        .child(always(d, t.background, t.background.alpha(0.75)).border_sides([1.0, 0.0, 0.0, 0.0], t.background.alpha(0.2)))
        .transition(Transition::offset(0.0, 130.0))
        .motion(motion::BAR);
    Some(el().key("undo-place").pin(Some(12.0), None, Some(12.0), Some(f.bottom + BAR_H + 10.0)).raise().child(bar))
}

fn tabs(s: &State, f: Frame) -> El {
    let t = f.t;
    let mut all = vec![(Tab::Overview, "Overview", &icons::OVERVIEW), (Tab::Spending, "Spending", &icons::SPENDING)];
    if s.plan.is_some() {
        all.push((Tab::Plan, "Plan", &icons::PLAN));
    }
    if s.accounts.is_some() {
        all.push((Tab::Accounts, "Accounts", &icons::ACCOUNTS));
    }
    let mut r = row()
        .key("tabs")
        .role("tablist")
        .pin(Some(0.0), None, Some(0.0), Some(0.0))
        .h(BAR_H + f.bottom)
        .pb(f.bottom)
        .fill(t.surface)
        .border_sides([1.0, 0.0, 0.0, 0.0], t.border)
        .raise();
    for (tab, name, glyph) in all {
        let on = s.tab == tab;
        let ink = if on { t.accent } else { t.muted };
        r = r.child(
            col()
                .key(format!("tab-{name}"))
                .role("tab")
                .label(name)
                .checked(on)
                .focusable(true)
                .w(0.0)
                .grow(1.0)
                .h(BAR_H)
                .center()
                .gap(3.0)
                .child(icon(glyph, 24.0).color(ink))
                .child(text(name).font(TAB).color(ink))
                .on_press(move |s: &mut State, tx: &mut Tx| {
                    if s.nav.can_pop() {
                        s.back(tx);
                        s.tab = tab;
                    } else if s.tab == tab {
                        match tab {
                            Tab::Spending => tx.scroll_to_y("spending-scroll", 0.0),
                            Tab::Accounts => tx.scroll_to_y("accounts-scroll", 0.0),
                            Tab::Plan => tx.scroll_to_y("plan-scroll", 0.0),
                            Tab::Overview => tx.scroll_to_y("overview-scroll", 0.0),
                        }
                    } else {
                        (s.tab, s.picked, s.held, s.all_held) = (tab, None, None, false);
                        tx.haptic(rune::Haptic::Selection);
                    }
                }),
        );
    }
    r
}
