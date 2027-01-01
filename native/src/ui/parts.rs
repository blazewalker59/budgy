//! What the screens are made of, each by what it means: a total, a part's ruled name and its rows, a row for a kind of
//! thing, a Category against its Target, an action. How they look is here and in `theme`; the screens only say
//! what's there.

use rune::{Color, El, Icon, ScrollSpec, Tx, col, el, icon, row, text};

use super::theme::{motion, rule, shape, space, *};
use super::{Frame, TOUCH, figure, icons, tiles};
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

/// A part's name over the line that holds it, and what's at the line's end: its total, or what to change.
pub fn heading(name: &str, end: Option<El>, f: Frame) -> El {
    let name = text(name.to_string()).role("heading").font(HEAD).color(f.t.ink).wrap();
    row()
        .w_full()
        .min_h(TOUCH)
        .pb(4.0)
        .gap(12.0)
        .center_y()
        .justify_between()
        .border_sides([0.0, 0.0, rule::HEAD, 0.0], f.t.ink)
        .child(name.w(0.0).grow(1.0).min_w(0.0))
        .children(end)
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
    row().w_full().min_h(48.0).py(8.0).gap(16.0).center_y().justify_between().child(text(name).font(BODY).color(f.t.muted)).child(text(value).font(BODY).color(f.t.ink).wrap().shrink().min_w(0.0))
}

/// The arrow at the end of a row that opens.
pub fn arrow(ink: Color) -> El {
    icon(&icons::RIGHT, space::ARROW).color(ink)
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
}

/// What the columns under it are. Large text has no columns: each row says it instead.
pub fn columns(word: &'static str, f: Frame) -> Option<El> {
    let t = f.t;
    let over = |w: &'static str, least: f32| row().min_w(least).justify_end().child(text(w).font(FINE).color(t.muted));
    (!f.tight()).then(|| {
        row()
            .w_full()
            .h(37.0)
            .gap(space::COLUMN)
            .center_y()
            .a11y_hidden()
            .child(text("Category").font(FINE).color(t.muted).w(0.0).grow(1.0))
            .child(over(word, space::NOW))
            .child(over("Target", space::TARGET))
            .child(el().w(space::ARROW))
    })
}

pub fn against(x: &Against, f: Frame) -> El {
    let t = f.t;
    let over = x.target.filter(|to| x.now > *to).map(|to| x.now - to);
    let now = dollars(x.now, false);
    let now_ink = if over.is_some() { t.over } else { t.muted };
    let name = row().w(0.0).grow(1.0).min_w(0.0).gap(8.0).center_y().child(mark(x.mark, 20.0)).child(text(x.name.to_string()).font(BODY_BOLD).color(t.ink).wrap().w(0.0).grow(1.0).min_w(0.0));
    let target = |font: rune::TextStyle| match x.target {
        Some(to) => figure(format!("{}-target", x.figures), dollars(to, false), font, t.ink, f),
        None => text(x.none).font(SMALL).color(t.muted),
    };
    let said = match (x.target, over) {
        (Some(to), Some(by)) => format!("{}. {} {now} of {}, {} over", x.name, x.word, dollars(to, false), dollars(by, false)),
        (Some(to), None) => format!("{}. {} {now} of {}", x.name, x.word, dollars(to, false)),
        (None, _) => format!("{}. {} {now}. {}", x.name, x.word, if x.none == "–" { "No Target" } else { x.none }),
    };
    let mut c = col().key(x.key.clone()).role("button").label(said).focusable(true).w_full().py(14.0).gap(9.0).press_scale(motion::PRESS_ROW);
    c = if f.tight() {
        // The name has a line to itself, and the figures the next, each with its word.
        let figures = row()
            .w_full()
            .gap(12.0)
            .justify_between()
            .child(row().gap(5.0).child(text(x.word).font(SMALL).color(now_ink)).child(figure(format!("{}-now", x.figures), now, SMALL, now_ink, f)))
            .child(row().gap(5.0).children(x.target.map(|_| text("of").font(SMALL).color(t.muted))).child(target(SMALL_BOLD)));
        c.child(row().w_full().gap(8.0).center_y().child(name).child(arrow(t.muted))).child(figures)
    } else {
        c.child(
            row()
                .w_full()
                .gap(space::COLUMN)
                .center_y()
                .child(name)
                .child(row().min_w(space::NOW).justify_end().child(figure(format!("{}-now", x.figures), now, BODY, now_ink, f)))
                .child(row().min_w(space::TARGET).justify_end().child(target(BODY_BOLD)))
                .child(arrow(t.muted)),
        )
    };
    let end = if f.tight() { 0.0 } else { space::ARROW + space::COLUMN };
    if let Some(to) = x.target.filter(|to| *to > 0) {
        c = c.child(row().w_full().pr(end).child(tiles::bar(x.now, to, if over.is_some() { t.over } else { t.accent }, 5.0, t.border)));
    }
    c.children(over.map(|by| row().w_full().pr(end).justify_end().child(text(format!("{} over", dollars(by, false))).font(FINE_BOLD).color(t.over))))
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
        .gap(6.0)
        .center_y()
        .press_scale(motion::PRESS_WORDS)
        .children(before.map(|g| icon(g, 17.0).color(ink)))
        .child(text(name).font(WORDS).color(ink).wrap().shrink().min_w(0.0))
        .children(after.map(|g| icon(g, 15.0).color(ink)))
}

/// What a page can do, a row each. They go in `rows`.
pub fn act(key: impl Into<String>, name: impl Into<String>, f: Frame) -> El {
    line(key, name, None, f.t.accent).child(arrow(f.t.accent))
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
        .min_h(52.0)
        .gap(10.0)
        .center_y()
        .press_scale(motion::PRESS_ROW)
        .children(glyph.map(|g| icon(g, 18.0).color(ink)))
        .child(text(name).font(BODY_BOLD).color(ink).wrap().w(0.0).grow(1.0).min_w(0.0))
}

/// What a screen can do from its top: its words, in a line of their own.
pub fn tool(key: impl Into<String>, name: impl Into<String>, glyph: Option<&'static Icon>, f: Frame) -> El {
    let (t, name) = (f.t, name.into());
    row()
        .key(key.into())
        .role("button")
        .label(name.clone())
        .focusable(true)
        .h(TOUCH)
        .px(13.0)
        .gap(6.0)
        .center()
        .radius(shape::TOOL)
        .border(1.0, t.outline)
        .press_scale(motion::PRESS_PILL)
        .children(glyph.map(|g| icon(g, 18.0).color(t.accent)))
        .child(text(name).font(TILE).color(t.accent))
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
        .min_h(52.0)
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
    let r = row().key(key).role("button").label(name.to_string()).focusable(true).h(TOUCH).px(px).center().radius(shape::PILL).press_scale(motion::PRESS_PILL);
    match on {
        Some(ground) => r.fill(ground).child(text(name.to_string()).font(TILE).color(if t.dark { t.background } else { Color::WHITE })),
        None => r.border(1.0, t.rim).child(text(name.to_string()).font(TILE).color(t.ink)),
    }
}

/// One of a few, side by side. `press` gets which.
pub fn choose<T: Copy + PartialEq + 'static>(key: &str, all: &[(T, &str, Color)], now: T, press: fn(&mut State, T, &mut Tx), f: Frame) -> El {
    let mut r = row().key(key.to_string()).role("radiogroup").w_full().gap(8.0).flex_wrap();
    for (v, name, mark) in all {
        let (v, on) = (*v, *v == now);
        r = r.child(answer(format!("{key}-{name}"), name, on.then_some(*mark), 15.0, f).role("radio").checked(on).on_press(move |s: &mut State, tx: &mut Tx| {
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
        .min_h(52.0)
        .py(7.0)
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
    let r = row().role("tablist").w_full().px(space::EDGE).pt(f.top + 4.0).pb(8.0).center_y().gap(if f.width < 350.0 { 13.0 } else { 18.0 });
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

/// Its name, a line under it, and what's at its end.
pub struct Row {
    thing: Thing,
    title: String,
    /// Before it all.
    lead: Option<El>,
    /// Before its name.
    chip: Option<El>,
    quiet: bool,
    still: bool,
    /// Before the line under it.
    mark: Option<(&'static Icon, Color)>,
    under: Option<(String, Color)>,
    end: Option<El>,
}

pub fn thing(thing: Thing, title: impl Into<String>) -> Row {
    Row { thing, title: title.into(), lead: None, chip: None, quiet: false, still: false, mark: None, under: None, end: None }
}

/// How tall every purchase is: in large text what it cost goes under it.
pub fn even_row(f: Frame) -> f32 {
    f.t.look(Thing::Purchase).row + if f.narrow() { 26.0 } else { 0.0 }
}

impl Row {
    /// The day it's due, at the row's start.
    pub fn due(mut self, day: &str, f: Frame) -> Row {
        let (month, n) = day.split_once(' ').unwrap_or(("", day));
        let ink = f.t.planned;
        self.lead = Some(
            col()
                .w(44.0)
                .border_sides([0.0, 2.0, 0.0, 0.0], ink)
                .child(text(month.to_string()).font(FINE_BOLD).color(ink))
                .child(text(n.to_string()).font(MONEY).color(ink)),
        );
        self
    }

    pub fn chip(mut self, chip: Option<El>) -> Row {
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

    pub fn mark(mut self, mark: Option<(&'static Icon, Color)>) -> Row {
        self.mark = mark;
        self
    }

    pub fn under(mut self, words: impl Into<String>, ink: Color) -> Row {
        self.under = Some((words.into(), ink));
        self
    }

    pub fn end(mut self, end: El) -> Row {
        self.end = Some(end);
        self
    }

    /// Plain words at its end, in its kind's own type.
    pub fn amount(self, words: String, ink: Color, f: Frame) -> Row {
        let font = f.t.look(self.thing).end;
        self.end(text(words).font(font).color(ink))
    }

    /// `said` is all of it, aloud.
    pub fn build(self, key: Option<String>, said: String, f: Frame) -> El {
        let (t, look) = (f.t, f.t.look(self.thing));
        // A long list's rows are all one height, and light from side to side.
        let even = self.thing == Thing::Purchase;
        let fit = |x: El| if even { x.truncate() } else { x.wrap() };
        let name = fit(text(self.title).font(BODY_BOLD).color(if self.quiet { t.muted } else { t.ink }));
        let name = match self.chip {
            Some(chip) => row().w_full().gap(8.0).center_y().flex_wrap().min_w(0.0).child(chip).child(name.shrink().min_w(0.0)),
            None => name,
        };
        let under = self.under.map(|(words, ink)| {
            let words = fit(text(words).font(SMALL).color(ink));
            match self.mark {
                Some(m) => row().w_full().gap(5.0).center_y().child(mark(m, 15.0)).child(words.w(0.0).grow(1.0).min_w(0.0)),
                None => words,
            }
        });
        let names = col().gap(4.0).child(name).children(under);
        let mut r = row();
        if let Some(key) = key {
            r = r.key(key);
        }
        r = r.label(said).w_full().gap(10.0).center_y();
        r = if self.still { r.role("group") } else { r.role("button").focusable(true) };
        r = match (even, self.still) {
            (true, _) => r.h(even_row(f)).px(space::EDGE).press_fill(t.sunken),
            (_, true) => r.min_h(look.row).py(10.0),
            (_, false) => r.min_h(look.row).py(10.0).press_scale(motion::PRESS_ROW),
        };
        let open = (!self.still).then(|| arrow(t.accent));
        // Large text: what's at the end of a rule or an Account goes under its name, so neither is cut short.
        if f.narrow() && self.thing != Thing::Bill {
            return r.children(self.lead).child(names.children(self.end).w(0.0).grow(1.0).min_w(0.0)).children(open);
        }
        // A rule's two sides are two columns.
        let end = self.end.map(|e| if self.thing == Thing::Rule { e.w_frac(if f.tight() { 0.45 } else { 0.36 }) } else { e });
        r.children(self.lead).child(names.w(0.0).grow(1.0).min_w(0.0)).children(end).children(open)
    }
}

// ------------------------------------------------------------ Pages

/// A page over the tabs: back, one tool, and what's on it.
pub fn page(key: &'static str, tool: El, inside: El, f: Frame) -> El {
    let back = round("back", "Back", &icons::LEFT, 22.0, f.t.accent).on_press(|s: &mut State, tx: &mut Tx| s.back(tx));
    let bar = row().w_full().h(52.0).pl(8.0).pr(space::EDGE).center_y().justify_between().child(back).child(tool);
    let feed = feed(format!("{key}-scroll"), inside.w_full().px(space::EDGE).pt(4.0).pb(f.end() + 60.0));
    col().key(key).w_full().h_full().child(col().w_full().pt(f.top).child(bar)).child(feed)
}

/// What scrolls, filling the rest of the screen.
pub fn feed(key: impl Into<String>, inside: El) -> El {
    col().key(key.into()).role("main").w_full().h(0.0).grow(1.0).min_h(0.0).child(inside).scroll(ScrollSpec::default()).always_bounce_y(true)
}
