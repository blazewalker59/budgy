//! What the screens are made of, each by what it means: a total, a part's ruled name and its rows, a row for a kind of
//! thing, a Category against its Target, an action. How they look is here and in `theme`; the screens only say
//! what's there. Dense by default: one line to a row, each fact said once (README, "Dense by default").

use rune::{Color, El, Icon, ScrollSpec, Tx, col, el, icon, row, text};

use super::theme::{motion, rule, shape, space, *};
use super::{Frame, TOUCH, figure, icons};
use crate::live::Part;
use crate::model::dollars;
use crate::state::State;

/// The one big figure of a screen or a page.
pub fn total(key: &str, value: String, ink: Color, f: Frame) -> El {
    let font = hero(&value, f);
    figure(key, value, font, ink, f)
}

/// As large as it goes: a long figure in large text is set smaller, to stay whole.
pub fn hero(value: &str, f: Frame) -> rune::TextStyle {
    let wide: f32 = value.chars().map(|c| if c.is_ascii_digit() || c == '$' { 0.6 } else { 0.28 }).sum::<f32>() * HERO.size;
    let share = ((f.width - 2.0 * space::EDGE) / wide.max(1.0)).min(1.0);
    rune::TextStyle { size: HERO.size * share, ..HERO }
}

// ------------------------------------------------------------ Parts and their rows

/// A part's name over the line that holds it, and what's at the line's end: its total, its columns, or what to change.
pub fn heading(name: &str, end: Option<El>, f: Frame) -> El {
    let name = text(name.to_string()).role("heading").font(HEAD).color(f.t.ink).wrap();
    row()
        .w_full()
        .min_h(34.0)
        .pb(3.0)
        .gap(12.0)
        .items_end()
        .justify_between()
        // What doesn't fit beside the name goes under it.
        .flex_wrap()
        .border_sides([0.0, 0.0, rule::HEAD, 0.0], f.t.ink)
        .child(name.grow(1.0).shrink())
        // Taller to a finger than it looks.
        .children(end.map(|e| row().h(TOUCH).my(-8.0).center_y().child(e)))
}

/// Rows with a line between each and the next.
pub fn rows(all: impl IntoIterator<Item = El>, f: Frame) -> El {
    let mut c = col().w_full();
    for (i, r) in all.into_iter().enumerate() {
        c = c.child(if i == 0 { r } else { above(r, f) });
    }
    c
}

/// A line over it.
pub fn above(x: El, f: Frame) -> El {
    x.border_sides([rule::ROW, 0.0, 0.0, 0.0], f.t.border)
}

/// A part: its name, and its rows.
pub fn part(name: &str, end: Option<El>, all: impl IntoIterator<Item = El>, f: Frame) -> El {
    col().w_full().child(heading(name, end, f)).child(rows(all, f))
}

/// A name and what it is, on a page. They go in `rows`.
pub fn fact(name: &'static str, value: String, f: Frame) -> El {
    row().w_full().min_h(38.0).py(6.0).gap(16.0).center_y().justify_between().child(text(name).font(BODY).color(f.t.muted)).child(text(value).font(BODY).color(f.t.ink).wrap().shrink().min_w(0.0))
}

/// A mark before a name.
pub fn mark((glyph, ink): (&'static Icon, Color), size: f32) -> El {
    icon(glyph, size).color(ink)
}

// ------------------------------------------------------------ A Category against its Target

/// A Category's own row: what it came to beside its Target, and how far that fills it.
pub struct Against<'a> {
    pub key: String,
    pub name: &'a str,
    pub mark: (&'static Icon, Color),
    /// What the first figure is ("Spent"), as over its column.
    pub word: &'static str,
    /// The figures' own keys, so each rolls in place.
    pub figures: String,
    pub now: i64,
    pub target: Option<i64>,
    /// In the Target's place when there's none.
    pub none: &'static str,
    /// Beside its name, where it fits: a bill still to come that isn't in the figure.
    pub beside: Option<String>,
    /// With a filter on, `now` is its part of this, everyone's.
    pub all: Option<i64>,
    /// The filter is on it.
    pub on: bool,
    /// Its last months, oldest first, and how many of them the figure averages.
    pub trend: Option<(&'a [i64], usize)>,
}

/// Months as a row of small marks, those past the Target in its colour.
fn spark(all: &[i64], strong: usize, target: Option<i64>, t: &super::theme::Theme) -> El {
    let all = &all[all.len().saturating_sub(12)..];
    if all.iter().all(|v| *v == 0) {
        return el().h(18.0);
    }
    let most = all.iter().copied().chain(target).max().unwrap_or(0).max(1) as f32;
    let bars = all.iter().enumerate().map(|(i, v)| {
        let ink = if target.is_some_and(|x| *v > x) { t.over } else { t.accent };
        el().size(2.5, (*v as f32 / most * 18.0).clamp(1.0, 18.0)).radius(1.0).fill(if i + strong >= all.len() { ink } else { t.muted.alpha(0.45) })
    });
    row().h(18.0).gap(1.5).items_end().a11y_hidden().children(bars)
}

/// What the columns under it are, at the end of their part's own line. Large text has no columns: each row says it
/// instead. `first` is the first one's name, or what changes it.
pub fn columns(first: El, f: Frame) -> Option<El> {
    (!f.tight()).then(|| row().h(TOUCH).gap(space::COLUMN).center_y().child(first).child(row().min_w(space::TARGET).justify_end().a11y_hidden().child(text("Target").font(FINE).color(f.t.muted))))
}

pub fn column(name: &'static str, f: Frame) -> El {
    text(name).font(FINE).color(f.t.muted).a11y_hidden()
}

/// One line, standing on its own bar: no rule, no gap. Past its Target the bar is full, with a notch where the Target was.
pub fn against(x: &Against, f: Frame) -> El {
    let t = f.t;
    let over = x.target.filter(|to| x.now > *to && x.all.is_none()).map(|to| x.now - to);
    let now = dollars(x.now, false);
    let now_ink = if over.is_some() { t.over } else { t.muted };
    let name = row().gap(8.0).center_y().child(mark(if x.on { (&icons::CHECK, t.accent) } else { x.mark }, 20.0)).child(
        // What's beside it goes under it, where there's no room.
        row().w(0.0).grow(1.0).min_w(0.0).gap(8.0).items_baseline().flex_wrap().child(text(x.name.to_string()).font(BODY_BOLD).color(if x.on { t.accent } else { t.ink }).wrap().shrink().min_w(0.0)).children(x.beside.clone().map(|b| text(b).font(FINE_BOLD).color(t.planned))),
    );
    let target = |font: rune::TextStyle| match x.target {
        Some(to) => figure(format!("{}-target", x.figures), dollars(to, false), font, t.ink, f),
        None => text(x.none).font(SMALL).color(t.muted),
    };
    let said = match (x.target, over) {
        (Some(to), Some(by)) => format!("{}. {} {now} of {}, {} over", x.name, x.word, dollars(to, false), dollars(by, false)),
        (Some(to), None) => format!("{}. {} {now} of {}", x.name, x.word, dollars(to, false)),
        (None, _) => format!("{}. {} {now}. {}", x.name, x.word, if x.none == "–" { "No Target" } else { x.none }),
    };
    let said = x.all.map_or(said.clone(), |all| format!("{said}. Everyone, {}", dollars(all, false)));
    let mut c = col().key(x.key.clone()).role("button").label(said).focusable(true).w_full().min_h(TOUCH).pt(12.0).gap(5.0).justify_end().press_scale(motion::PRESS_ROW);
    c = if f.tight() {
        // The name has a line to itself, and the figures the next, each with its word.
        let figures = row()
            .w_full()
            .gap(12.0)
            .justify_between()
            .child(row().gap(5.0).child(text(x.word).font(SMALL).color(now_ink)).child(figure(format!("{}-now", x.figures), now, SMALL, now_ink, f)))
            .child(row().gap(5.0).children(x.target.map(|_| text("of").font(SMALL).color(t.muted))).child(target(SMALL_BOLD)));
        c.child(name.w_full()).child(figures)
    } else {
        c.child(
            row()
                .w_full()
                .gap(space::COLUMN)
                .center_y()
                .child(name.w(0.0).grow(1.0).min_w(0.0))
                .children(x.trend.filter(|_| f.width > 385.0).map(|(all, n)| spark(all, n, x.target, &t)))
                .child(row().min_w(space::NOW).justify_end().child(figure(format!("{}-now", x.figures), now, BODY, now_ink, f)))
                .child(row().min_w(space::TARGET).justify_end().child(target(BODY_BOLD))),
        )
    };
    let to = x.target.filter(|to| *to > 0);
    if let Some(all) = x.all {
        // Its part, in front of everyone's, on the way to a mark for the Target.
        let whole = all.max(x.now).max(to.unwrap_or(0)).max(1) as f32;
        let part = |key: &'static str, v: i64, ink: Color| el().key(key).absolute(0.0, 0.0).h_full().w_frac((v as f32 / whole).clamp(0.0, 1.0)).fill(ink);
        let bar = el().w_full().h(4.0).fill(t.border).a11y_hidden().child(part("all", all, t.muted.alpha(0.5))).child(part("fill", x.now, t.accent));
        return c.child(bar.children(to.map(|to| el().key("notch").absolute_frac(to as f32 / whole, 0.0).ml(-2.0).mt(-2.0).size(2.0, 8.0).fill(t.ink))));
    }
    let share = to.map_or(0.0, |to| (x.now as f32 / to as f32).clamp(0.0, 1.0));
    let mut bar = el().w_full().h(3.0).fill(t.border).a11y_hidden().child(el().key("fill").absolute(0.0, 0.0).h_full().w_frac(share).fill(if over.is_some() { t.over } else { t.accent }));
    if let (Some(to), Some(_)) = (to, over) {
        bar = bar.child(el().key("notch").absolute_frac(to as f32 / x.now.max(1) as f32, 0.0).ml(-1.5).mt(-1.0).size(3.0, 5.0).fill(t.background));
    }
    c.child(bar)
}

// ------------------------------------------------------------ Actions

/// A quiet action: its words, a full finger tall.
pub fn action(key: impl Into<String>, name: impl Into<String>, f: Frame) -> El {
    action_in(key, name, f.t.accent)
}

pub fn action_in(key: impl Into<String>, name: impl Into<String>, ink: Color) -> El {
    words(key, name, None, None, ink)
}

/// Words to press, with an icon before them or after.
pub fn words(key: impl Into<String>, name: impl Into<String>, before: Option<&'static Icon>, after: Option<&'static Icon>, ink: Color) -> El {
    let name = name.into();
    row()
        .key(key.into())
        .role("button")
        .label(name.clone())
        .focusable(true)
        .min_h(TOUCH)
        .min_w(TOUCH)
        .gap(6.0)
        .center_y()
        .press_scale(motion::PRESS_WORDS)
        .children(before.map(|g| icon(g, 17.0).color(ink)))
        .child(text(name).font(WORDS).color(ink).a11y_hidden().wrap().shrink().min_w(0.0))
        .children(after.map(|g| icon(g, 15.0).color(ink)))
}

/// What a page can do, a row each. They go in `rows`.
pub fn act(key: impl Into<String>, name: impl Into<String>, f: Frame) -> El {
    line(key, name, None, f.t.accent)
}

/// One that happens here and now: nothing opens.
pub fn now(key: impl Into<String>, name: impl Into<String>, f: Frame) -> El {
    line(key, name, None, f.t.accent)
}

/// One that takes something away.
pub fn danger(key: impl Into<String>, name: impl Into<String>, f: Frame) -> El {
    line(key, name, Some(&icons::TRASH), f.t.over)
}

fn line(key: impl Into<String>, name: impl Into<String>, glyph: Option<&'static Icon>, ink: Color) -> El {
    let name = name.into();
    row()
        .key(key.into())
        .role("button")
        .label(name.clone())
        .focusable(true)
        .w_full()
        .min_h(TOUCH)
        .gap(10.0)
        .center_y()
        .press_scale(motion::PRESS_ROW)
        .children(glyph.map(|g| icon(g, 18.0).color(ink)))
        .child(text(name).font(BODY_BOLD).color(ink).wrap().w(0.0).grow(1.0).min_w(0.0))
}

/// What a screen can do from its top: its words, in a line of their own.
pub fn tool(key: impl Into<String>, name: impl Into<String>, glyph: Option<&'static Icon>, f: Frame) -> El {
    let (t, name) = (f.t, name.into());
    // Taller to a finger than it looks.
    row().key(key.into()).role("button").label(name.clone()).focusable(true).h(TOUCH).center_y().press_scale(motion::PRESS_PILL).child(
        row().h(34.0).px(11.0).gap(6.0).center().radius(shape::TOOL).border(1.0, t.outline).children(glyph.map(|g| icon(g, 17.0).color(t.accent))).child(text(name).font(WORDS).color(t.accent)),
    )
}

/// The one thing a sheet or a page does, all the way across; dim until it can.
pub fn main_action(key: &'static str, name: impl Into<String>, on: bool, takes_away: bool, f: Frame) -> El {
    let (t, name) = (f.t, name.into());
    let (ground, ink) = match (on, takes_away) {
        (false, _) => (t.sunken, t.muted),
        (_, false) => (t.accent, t.on_accent),
        (_, true) => (t.over, if t.dark { t.background } else { Color::WHITE }),
    };
    row()
        .key(key)
        .role("button")
        .label(name.clone())
        .disabled(!on)
        .focusable(true)
        .w_full()
        .min_h(48.0)
        .px(14.0)
        .py(8.0)
        .center()
        .radius(shape::MAIN)
        .fill(ground)
        .press_scale(motion::PRESS_ROW)
        .child(text(name).font(BODY_BOLD).color(ink).wrap().align(rune::Align::Center).shrink().min_w(0.0))
}

/// An icon to press, a finger wide.
pub fn round(key: impl Into<String>, name: impl Into<String>, glyph: &'static Icon, size: f32, ink: Color) -> El {
    el().key(key.into()).role("button").label(name.into()).focusable(true).size(TOUCH, TOUCH).center().press_scale(motion::PRESS_ICON).child(icon(glyph, size).color(ink))
}

/// Something to type in.
pub fn boxed(input: El, f: Frame) -> El {
    input.radius(shape::FIELD).fill(f.t.surface).border(1.0, f.t.rim)
}

// ------------------------------------------------------------ Choices

/// One of a few answers, in its own shape: filled once it's the one.
pub fn answer(key: String, name: &str, on: Option<Color>, px: f32, f: Frame) -> El {
    let t = f.t;
    let face = row().h(34.0).px(px).center().radius(17.0).max_w_full();
    let words = text(name.to_string()).font(WORDS).truncate();
    let face = match on {
        Some(ground) => face.fill(ground).child(words.color(if t.dark { t.background } else { Color::WHITE })),
        None => face.border(1.0, t.rim).child(words.color(t.ink)),
    };
    row().key(key).role("button").label(name.to_string()).focusable(true).h(TOUCH).center_y().press_scale(motion::PRESS_PILL).child(face)
}

/// One of a few, side by side. `press` gets which.
pub fn choose<T: Copy + PartialEq + 'static>(key: &str, all: &[(T, &str, Color)], now: T, press: fn(&mut State, T, &mut Tx), f: Frame) -> El {
    let mut r = row().key(key.to_string()).role("radiogroup").w_full().gap(7.0).flex_wrap();
    for (v, name, mark) in all {
        let (v, on) = (*v, *v == now);
        r = r.child(answer(format!("{key}-{name}"), name, on.then_some(*mark), 13.0, f).role("radio").checked(on).my(-3.0).on_press(move |s: &mut State, tx: &mut Tx| {
            tx.haptic(rune::Haptic::Selection);
            press(s, v, tx)
        }));
    }
    r
}

/// One of a list, ticked if it's the one. They go in `rows`.
pub fn choice(key: String, name: String, under: Option<String>, on: bool, f: Frame) -> El {
    let t = f.t;
    let names = col()
        .w(0.0)
        .grow(1.0)
        .min_w(0.0)
        .gap(2.0)
        .child(text(name.clone()).font(if on { BODY_BOLD } else { BODY }).color(if on { t.accent } else { t.ink }).wrap())
        .children(under.as_ref().map(|u| text(u.clone()).font(SMALL).color(t.muted).wrap()));
    row()
        .key(key)
        .role("radio")
        .label(under.map_or(name.clone(), |u| format!("{name}, {u}")))
        .checked(on)
        .focusable(true)
        .w_full()
        .min_h(TOUCH)
        .py(4.0)
        .gap(12.0)
        .center_y()
        .child(names)
        .children(on.then(|| icon(&icons::CHECK, 18.0).color(t.accent)))
}

/// Any number of a list, each with its box.
pub fn tick(key: String, name: &str, on: bool, f: Frame) -> El {
    let t = f.t;
    let b = el().size(18.0, 18.0).radius(5.0).center();
    let b = if on { b.fill(t.accent).child(icon(&icons::CHECK, 13.0).color(t.on_accent)) } else { b.border(1.5, t.muted) };
    row()
        .key(key)
        .role("checkbox")
        .label(name.to_string())
        .checked(on)
        .focusable(true)
        .w(0.0)
        .grow(1.0)
        .min_w(0.0)
        .min_h(TOUCH)
        .gap(9.0)
        .center_y()
        .press_scale(motion::PRESS_ROW)
        .child(b)
        .child(text(name.to_string()).font(if on { WORDS } else { WORDS_LIGHT }).color(if on { t.accent } else { t.ink }).wrap().w(0.0).grow(1.0).min_w(0.0))
}

/// Side by side, or under each other when two would be too narrow.
pub fn pairs(all: Vec<El>, gap: f32, f: Frame) -> El {
    let across = if f.narrow() { 1 } else { 2 };
    let mut c = col().w_full();
    let mut all = all.into_iter().peekable();
    while all.peek().is_some() {
        let mut r = row().w_full().gap(gap);
        for _ in 0..across {
            r = r.child(all.next().unwrap_or_else(|| el().w(0.0).grow(1.0)));
        }
        c = c.child(r);
    }
    c
}

/// The parts of a screen, named at its top, and what it can make.
pub fn subtabs(all: Vec<El>, new: Option<El>, f: Frame) -> El {
    let r = row().role("tablist").w_full().px(space::EDGE).pt(f.top).pb(4.0).center_y().gap(if f.width < 350.0 { 13.0 } else { 18.0 });
    let r = if f.narrow() { r.flex_wrap() } else { r };
    r.children(all).children(new.map(|n| row().grow(1.0).justify_end().child(n)))
}

pub fn subtab(key: &'static str, name: &'static str, on: bool, badge: u32, f: Frame) -> El {
    let t = f.t;
    let mut r = row().key(key).role("tab").label(if badge > 0 { format!("{name}, {badge} to review") } else { name.into() }).checked(on).focusable(true).h(TOUCH).gap(6.0).center_y();
    r = r.child(text(name).font(if f.width < 350.0 { SUBTAB_SMALL } else { SUBTAB }).color(if on { t.ink } else { t.muted }));
    if badge > 0 {
        r = r.child(row().min_w(21.0).h(21.0).px(6.0).center().radius(7.0).fill(t.accent_soft).child(text(badge.to_string()).font(FINE_BOLD).color(t.accent)));
    }
    if on { r.border_sides([0.0, 0.0, rule::TAB, 0.0], t.accent) } else { r }
}

// ------------------------------------------------------------ A row for one of a kind of thing

/// Its name, the next thing about it, and what's at its end: on one line where they fit.
pub struct Row {
    thing: Thing,
    title: String,
    /// Before it all.
    lead: Option<El>,
    lead_w: f32,
    /// Before its name.
    chip: Option<(El, usize)>,
    quiet: bool,
    still: bool,
    under: Option<(String, Color)>,
    end: Option<El>,
    /// About how wide `end` is.
    end_w: f32,
}

pub fn thing(thing: Thing, title: impl Into<String>) -> Row {
    Row { thing, title: title.into(), lead: None, lead_w: 0.0, chip: None, quiet: false, still: false, under: None, end: None, end_w: 0.0 }
}

/// About how wide words are, in a size of type.
pub(super) fn wide(words: &str, size: f32) -> f32 {
    words.chars().map(|c| if "iljtfr.,:' I".contains(c) { 0.33 } else if c.is_uppercase() || "mw&@".contains(c) { 0.74 } else { 0.56 }).sum::<f32>() * size
}

/// A column for these days, and the space after it.
pub fn dates_w<'a>(all: impl Iterator<Item = &'a str>) -> f32 {
    all.map(|d| wide(d, SMALL_BOLD.size) * 1.08 + 11.0).fold(0.0, f32::max).ceil()
}

impl Row {
    /// The day it's due, in the days' own column.
    pub fn due(self, day: &str, ink: Color) -> Row {
        self.due_in(day, ink, space::DATE)
    }

    /// The same, in a column as wide as its list's longest (`dates_w`). A day wider than that still pushes the name
    /// along, never under it.
    pub fn due_in(mut self, day: &str, ink: Color, w: f32) -> Row {
        self.lead_w = w;
        self.lead = Some(row().min_w(w - 10.0).child(text(day.to_string()).font(SMALL_BOLD).color(ink)));
        self
    }

    /// A label's own words, and how many letters they are.
    pub fn chip(mut self, chip: Option<(El, usize)>) -> Row {
        self.chip = chip;
        self
    }

    /// No longer in use: paused, or closed.
    pub fn quiet(mut self, on: bool) -> Row {
        self.quiet = on;
        self
    }

    /// Only to read: nothing opens.
    pub fn still(mut self, on: bool) -> Row {
        self.still = on;
        self
    }

    pub fn under(mut self, words: impl Into<String>, ink: Color) -> Row {
        self.under = Some((words.into(), ink));
        self
    }

    /// `words` is what it says, to know its width by.
    pub fn end(mut self, end: El, words: &str, f: Frame) -> Row {
        self.end_w = wide(words, f.t.look(self.thing).end.size);
        self.end = Some(end);
        self
    }

    /// Plain words at its end, in its kind's own type.
    pub fn amount(self, words: String, ink: Color, f: Frame) -> Row {
        let font = f.t.look(self.thing).end;
        self.end(text(words.clone()).font(font).color(ink), &words, f)
    }

    /// `said` is all of it, aloud.
    pub fn build(self, key: Option<String>, said: String, f: Frame) -> El {
        let t = f.t;
        let room = f.width - 2.0 * space::EDGE - self.lead_w - self.end_w - 10.0 - self.chip.as_ref().map_or(0.0, |c| c.1 as f32 * 8.0 + 26.0);
        // A long word has to fit beside what's at the end, and a long end leaves the name half the row; or it goes under.
        let word = self.title.split_whitespace().map(|w| wide(w, BODY_BOLD.size) * 1.08).fold(0.0, f32::max);
        let all = f.width - 2.0 * space::EDGE - self.lead_w;
        let stacks = (f.narrow() && self.thing != Thing::Bill) || (self.end_w > 0.0 && (word > all - self.end_w * 1.08 - 10.0 || self.end_w > all * 0.55));
        let one = !f.tight() && !stacks && self.under.as_ref().is_none_or(|(u, _)| wide(&self.title, 17.0) + wide(u, 14.0) + 12.0 < room);
        let name = text(self.title).font(BODY_BOLD).color(if self.quiet { t.muted } else { t.ink }).wrap().shrink().min_w(0.0);
        let under = self.under.map(|(words, ink)| text(words).font(SMALL).color(ink));
        let chip = self.chip.map(|c| c.0);
        let names = if one {
            row().gap(8.0).center_y().children(chip).child(row().gap(8.0).items_baseline().shrink().min_w(0.0).child(name).children(under))
        } else {
            let name = match chip {
                Some(chip) => row().w_full().gap(8.0).center_y().flex_wrap().min_w(0.0).child(chip).child(name),
                None => name,
            };
            col().gap(1.0).child(name).children(under.map(|u| u.wrap()))
        };
        // What the row says whole isn't said again in pieces.
        let names = if self.still { names.a11y_hidden() } else { names };
        let end = if self.still { self.end.map(|e| e.a11y_hidden()) } else { self.end };
        let mut r = row();
        if let Some(key) = key {
            r = r.key(key);
        }
        r = r.label(said).w_full().gap(10.0).center_y().min_h(TOUCH).py(5.0);
        r = if self.still { r.role("group") } else { r.role("button").focusable(true).press_scale(motion::PRESS_ROW) };
        // Large text: what's at the end goes under the name, so neither is cut short.
        if stacks {
            return r.children(self.lead).child(names.children(end).w(0.0).grow(1.0).min_w(0.0));
        }
        r.children(self.lead).child(names.w(0.0).grow(1.0).min_w(0.0)).children(end)
    }
}

// ------------------------------------------------------------ Pages

/// A tab whose part of the budget this phone hasn't had yet, and why if it couldn't.
pub fn on_its_way(s: &State, part: Part, name: &str, f: Frame) -> El {
    let t = f.t;
    let c = col().key("on-its-way").w_full().h_full().px(space::EDGE).center().gap(6.0);
    let again = || tool("try-again", "Try again", None, f).mt(8.0).on_press(|s: &mut State, tx: &mut Tx| s.try_again(tx));
    let words = |w: String| text(w).font(SMALL).color(t.muted).align(rune::Align::Center).wrap();
    if let Some(code) = s.missed(part).or(s.live.trouble.as_deref()) {
        return c.child(text(format!("{name} didn't load")).role("status").font(HEAD).color(t.ink)).child(words(format!("Budgy had a problem. Code {code}"))).child(again());
    }
    if s.live.offline {
        return c.child(text("No connection").role("status").font(HEAD).color(t.ink)).child(words(format!("{name} shows once this iPhone is online."))).child(again());
    }
    c.child(text(format!("Getting {name}…")).role("status").font(BODY).color(t.muted))
}

/// Over a part that's older than the rest: it couldn't be had this time.
pub fn older(s: &State, part: Part, f: Frame) -> Option<El> {
    let code = s.missed(part)?;
    let said = text(format!("Not the newest. Code {code}")).role("status").font(SMALL).color(f.t.nice).wrap().w(0.0).grow(1.0).min_w(0.0);
    Some(row().key("older").w_full().min_h(TOUCH).gap(12.0).center_y().child(said).child(words("try-again", "Try again", None, None, f.t.accent).on_press(|s: &mut State, tx: &mut Tx| s.try_again(tx))))
}

/// A page over the tabs: back, its name and one tool on one line, then what's on it.
pub fn page(key: &'static str, name: String, before: Option<El>, tool: El, inside: El, f: Frame) -> El {
    let back = round("back", "Back", &icons::LEFT, 22.0, f.t.accent).on_press(|s: &mut State, tx: &mut Tx| s.back(tx));
    let name = text(name).role("heading").font(HEAD).color(f.t.ink).wrap().max_lines(2).w(0.0).grow(1.0).min_w(0.0);
    let bar = row().w_full().min_h(46.0).pl(4.0).pr(space::EDGE).gap(7.0).center_y().child(row().ml(0.0).child(back)).children(before).child(name).child(tool);
    let feed = feed(format!("{key}-scroll"), inside.w_full().px(space::EDGE).pt(4.0).pb(f.end()));
    col().key(key).w_full().h_full().child(col().w_full().pt(f.top).child(bar)).child(feed)
}

/// What scrolls, filling the rest of the screen.
pub fn feed(key: impl Into<String>, inside: El) -> El {
    col().key(key.into()).role("main").w_full().h(0.0).grow(1.0).min_h(0.0).child(inside).scroll(ScrollSpec::default()).always_bounce_y(true)
}
