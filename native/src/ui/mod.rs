//! What's on screen.

pub mod account_forms;
pub mod accounts;
pub mod door;
pub mod house;
pub mod banks;
pub mod icons;
pub mod lens;
pub mod chart;
pub mod charts;
pub mod explore;
pub mod forms;
pub mod glyphs;
pub mod overview;
pub mod parts;
pub mod plan;
pub mod rules;
pub mod search;
pub mod setup;
pub mod sheet;
pub mod spending;
pub mod stage;
pub mod theme;
pub mod tiles;
pub mod updates;
mod worth;

use rune::{BackdropBlur, Color, Cx, Drag, El, KeyboardDismissMode, Phase, ScrollSpec, Transition, Tx, col, el, icon, row, text};

use rune_kit_core::shell::{NavigationPage, NavigationStack};
use rune_kit_core::{Kit, RollingText};

use crate::state::{Filed, Page, State, Tab};
use theme::{motion, shape, *};

/// The smallest thing a finger is asked to hit.
pub const TOUCH: f32 = 44.0;
/// The glass bar: how tall, and how far in from the sides.
const BAR_H: f32 = 60.0;
const BAR_IN: f32 = 14.0;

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
    /// Reduce Transparency is on: the glass is solid.
    pub solid: bool,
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

    /// From the screen's bottom to the glass bar's: beside the home indicator, not above it.
    pub fn bar_gap(&self) -> f32 {
        (self.bottom - 10.0).max(10.0)
    }

    /// From the screen's bottom to just over the glass bar.
    pub fn over_bar(&self) -> f32 {
        self.bar_gap() + BAR_H + 10.0
    }

    /// Room at a list's end, so its last row clears the bar.
    pub fn end(&self) -> f32 {
        self.over_bar() + 14.0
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
    // Without a window there's no phone around it: pictures can ask for the room one takes.
    let safe = if rune::is_headless() && std::env::var("BUDGY_SAFE").is_ok() { [59.0, 0.0, 34.0, 0.0] } else { cx.safe_area() };
    let [top, _, bottom, _] = safe.map(|v| v / zoom);
    let (width, height) = cx.window_size();
    let f = Frame { t: theme(crate::setup::is_dark(cx.system_dark())), width, height, top, bottom, keyboard: cx.keyboard_inset() / zoom, still: cx.is_reduced_motion(), solid: cx.system_reduced_transparency() };
    stage::set_still(f.still);
    crate::setup::tell_system();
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
                (Page::Charts, _) => ("charts", explore::view(s, f)),
                (Page::Rules, _) => ("rules", rules::view(s, f)),
                (Page::Category, _) => ("category", plan::category(s, f)),
                (Page::Bill, _) => ("bill", plan::bill(s, f)),
                (Page::Pay, _) => ("pay", plan::pay(s, f)),
                (Page::Worth, _) => ("worth", worth::view(s, f)),
                (Page::Twins, _) => ("twins", worth::twins(s, f)),
                (Page::Updates, _) => ("updates", updates::view(s, f)),
                (Page::Names, _) => ("names", worth::names(s, f)),
                (Page::Banks, _) => ("banks", banks::view(s, f)),
                (Page::Setup, _) => ("setup", setup::view(s, f)),
                (Page::Tidy, _) => ("tidy", setup::tidy(s, f)),
                (Page::Firsts, _) => ("firsts", setup::firsts(s, f)),
                (Page::Agents, _) => ("agents", setup::agents(s, f)),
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
    col().key("root").w_full().h_full().fill(f.t.background).child(body).child(tabs(s, f)).children(asked(s, f).or_else(|| undo(s, f))).children(search::view(s, f)).children(sheet::view(s, f)).children(rules::sheet(s, f)).children(forms::sheet(s, f))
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
    Some(el().key("asked-place").pin(Some(12.0), None, Some(12.0), Some(f.over_bar())).raise().child(bar))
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
    el().key("undo-place").pin(Some(12.0), None, Some(12.0), Some(f.over_bar())).raise().child(bar)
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
    Some(el().key("undo-place").pin(Some(12.0), None, Some(12.0), Some(f.over_bar())).raise().child(bar))
}

/// Blurs what's under it, and tints it enough that words on it read over anything.
pub fn glass(x: El, r: f32, f: Frame) -> El {
    let t = f.t;
    let (tint, rim) = if t.dark { (Color::srgb(0x1e2422), Color::WHITE.alpha(0.16)) } else { (Color::WHITE, Color::WHITE.alpha(0.95)) };
    let x = x.radius(r).border(1.0, if f.solid { t.border } else { rim });
    let x = if f.solid { x.fill(t.surface) } else { x.fill(tint.alpha(if t.dark { 0.74 } else { 0.7 })).backdrop_blur(BackdropBlur::new(18.0).saturate(1.7)) };
    let ink = if t.dark { Color::BLACK } else { Color::srgb(0x141d18) };
    let [near, far] = if t.dark { [0.4, 0.42] } else { [0.1, 0.16] };
    x.shadow(1.0, 3.0, ink.alpha(near)).shadow(8.0, 24.0, ink.alpha(far))
}

const TABS: [(Tab, &str, &rune::Icon); 4] = [(Tab::Overview, "Overview", &icons::OVERVIEW), (Tab::Spending, "Spending", &icons::SPENDING), (Tab::Plan, "Plan", &icons::PLAN), (Tab::Accounts, "Accounts", &icons::ACCOUNTS)];

/// The tab at a place along the bar.
fn go(s: &mut State, i: usize, tx: &mut Tx) {
    let (tab, ..) = TABS[i.min(TABS.len() - 1)];
    if s.nav.can_pop() {
        s.back(tx);
        s.tab = tab;
    } else if s.tab == tab {
        let top = match tab {
            Tab::Spending => "spending-scroll",
            Tab::Accounts => "accounts-scroll",
            Tab::Plan => "plan-scroll",
            Tab::Overview => "overview-scroll",
        };
        tx.scroll_to_y(top, 0.0);
    } else {
        (s.tab, s.picked, s.held, s.all_held) = (tab, None, None, false);
        tx.haptic(rune::Haptic::Selection);
    }
    stage::hold_pill(None, tx);
}

/// Words to send someone: the share sheet, or the clipboard where there's none.
pub fn hand_over(words: &str, tx: &mut Tx) {
    #[cfg(target_os = "ios")]
    if crate::share::open(words) {
        return;
    }
    tx.copy(words.to_string());
    tx.haptic(rune::Haptic::Selection);
}

/// The glass bar and, apart, Search. A finger can slide along the bar: the light goes with it, and where it lets go
/// is the tab.
fn tabs(s: &State, f: Frame) -> El {
    let t = f.t;
    let n = TABS.len();
    let wide = (f.width - 2.0 * BAR_IN - BAR_H - 8.0).min(440.0);
    let cell = (wide - 10.0) / n as f32;
    let at = TABS.iter().position(|x| x.0 == s.tab).unwrap_or(0);
    let light = if t.dark { [t.accent.alpha(0.18), Color::WHITE.alpha(0.1)] } else { [Color::srgb(0x1f6f5c).alpha(0.13), Color::WHITE.alpha(0.7)] };
    let mut keys = row().absolute(5.0, 0.0).size(wide - 10.0, BAR_H).child(stage::pill(cell, n, BAR_H, at, light));
    for (i, (tab, name, glyph)) in TABS.into_iter().enumerate() {
        let on = s.tab == tab;
        let ink = if on { t.accent } else { t.ink.alpha(0.78) };
        keys = keys.child(
            col()
                .key(format!("tab-{name}"))
                .role("tab")
                .label(name)
                .checked(on)
                .focusable(true)
                .w(cell)
                .h(BAR_H)
                .center()
                .gap(2.0)
                .press_scale(motion::PRESS_ICON)
                .child(icon(glyph, 23.0).color(ink))
                // Very large text on a small phone: the icons alone, each name still said aloud.
                .children((cell > 44.0).then(|| text(name).font(if cell < 62.0 { TAB_SMALL } else { TAB }).color(ink)))
                .on_press(move |s: &mut State, tx: &mut Tx| go(s, i, tx)),
        );
    }
    let bar = glass(el().key("tabs").role("tablist").size(wide, BAR_H), BAR_H / 2.0, f)
        .child(keys)
        .claims_drag_axis(true)
        .on_drag(move |s: &mut State, d: &mut Drag, tx: &mut Tx| {
            let to = ((d.x - 5.0) / cell - 0.5).clamp(0.0, n as f32 - 1.0);
            match d.phase {
                Phase::Up if d.cancelled() => stage::hold_pill(None, tx),
                Phase::Up => {
                    if TABS[to.round() as usize].0 == s.tab { stage::hold_pill(None, tx) } else { go(s, to.round() as usize, tx) }
                }
                _ => {
                    if d.data as usize != to.round() as usize + 1 {
                        d.data = to.round() + 1.0;
                        tx.haptic(rune::Haptic::Selection);
                    }
                    stage::hold_pill(Some(to), tx);
                }
            }
        });
    let search = glass(el().key("search-open").role("button").label("Search").focusable(true).size(BAR_H, BAR_H).center(), BAR_H / 2.0, f)
        .press_scale(motion::PRESS_ICON)
        .child(icon(&icons::SEARCH, 23.0).color(t.ink))
        .on_press(|s: &mut State, tx: &mut Tx| s.open_search(tx));
    row().key("bar").pin(Some(BAR_IN), None, Some(BAR_IN), Some(f.bar_gap())).h(BAR_H).raise().justify_between().child(bar).child(search)
}
