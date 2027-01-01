//! What the screens are made of, each by what it means: a total, a row for a kind of thing, a card that asks, an
//! action. How they look is here and in `theme`; the screens only say what's there.

use rune::{Color, El, ScrollSpec, Tx, col, el, icon, row, text};

use super::theme::{motion, shape, space, *};
use super::{Frame, TOUCH, figure, icons};
use crate::state::State;

/// The one big figure of a screen or a page.
pub fn total(key: &str, value: String, ink: Color, f: Frame) -> El {
    figure(key, value, HERO, ink, f)
}

pub fn heading(name: &str, f: Frame) -> El {
    text(name.to_string()).role("heading").font(HEAD).color(f.t.ink)
}

/// A quiet action: its words, a full finger tall.
pub fn action(key: impl Into<String>, name: impl Into<String>, f: Frame) -> El {
    action_in(key, name, f.t.accent)
}

/// One that takes something away.
pub fn danger(key: impl Into<String>, name: impl Into<String>, f: Frame) -> El {
    action_in(key, name, f.t.over)
}

pub fn action_in(key: impl Into<String>, name: impl Into<String>, ink: Color) -> El {
    let name = name.into();
    row()
        .key(key.into())
        .role("button")
        .label(name.clone())
        .focusable(true)
        .min_h(TOUCH)
        .center_y()
        .press_scale(motion::PRESS_WORDS)
        .child(text(name).font(BODY_BOLD).color(ink).wrap().shrink().min_w(0.0))
}

/// The one thing a sheet does, across its foot; dim until it can.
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
        .h(2.0 * shape::MAIN)
        .center()
        .radius(shape::MAIN)
        .fill(ground)
        .press_scale(motion::PRESS_ROW)
        .child(text(name).font(BODY_BOLD).color(ink))
}

/// An icon to press, a finger wide.
pub fn round(key: impl Into<String>, name: impl Into<String>, glyph: &'static rune::Icon, size: f32, ink: Color) -> El {
    el().key(key.into()).role("button").label(name.into()).focusable(true).size(TOUCH, TOUCH).center().press_scale(motion::PRESS_ICON).child(icon(glyph, size).color(ink))
}

/// One of a few answers, in its own shape.
pub fn answer(key: String, name: &str, ground: Color, ink: Color, px: f32) -> El {
    row()
        .key(key)
        .role("button")
        .label(name.to_string())
        .focusable(true)
        .h(TOUCH)
        .px(px)
        .center()
        .radius(shape::PILL)
        .fill(ground)
        .press_scale(motion::PRESS_PILL)
        .child(text(name.to_string()).font(TILE).color(ink))
}

/// One of a few, side by side. `press` gets which.
pub fn choose<T: Copy + PartialEq + 'static>(key: &str, all: &[(T, &str, Color)], now: T, press: fn(&mut State, T, &mut Tx), f: Frame) -> El {
    let t = f.t;
    let mut r = row().key(key.to_string()).role("radiogroup").w_full().gap(8.0).flex_wrap();
    for (v, name, mark) in all {
        let (v, on) = (*v, *v == now);
        let (ground, ink) = if on { (*mark, if t.dark { t.background } else { Color::WHITE }) } else { (t.sunken, t.ink) };
        r = r.child(answer(format!("{key}-{name}"), name, ground, ink, 16.0).role("radio").checked(on).on_press(move |s: &mut State, tx: &mut Tx| {
            tx.haptic(rune::Haptic::Selection);
            press(s, v, tx)
        }));
    }
    r
}

/// A card that asks something about a kind of thing.
pub fn card(key: String, thing: Thing, f: Frame) -> El {
    col().key(key).w_full().px(space::CARD).radius(shape::CARD).fill(f.t.look(thing).ground)
}

/// A name and what it is, on a page.
pub fn fact(name: &'static str, value: String, f: Frame) -> El {
    row().w_full().gap(16.0).justify_between().child(text(name).font(BODY).color(f.t.muted)).child(text(value).font(BODY).color(f.t.ink).truncate().shrink().min_w(0.0))
}

/// A row for one of a kind of thing: its name, a line under it, and what's at its end.
pub struct Row {
    thing: Thing,
    title: String,
    /// Before its name.
    chip: Option<El>,
    quiet: bool,
    under: Option<(String, Color)>,
    end: Option<El>,
}

pub fn thing(thing: Thing, title: impl Into<String>) -> Row {
    Row { thing, title: title.into(), chip: None, quiet: false, under: None, end: None }
}

impl Row {
    pub fn chip(mut self, chip: Option<El>) -> Row {
        self.chip = chip;
        self
    }

    /// No longer in use: paused, or closed.
    pub fn quiet(mut self, on: bool) -> Row {
        self.quiet = on;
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
        let ink = if self.quiet { t.muted } else { t.ink };
        let name = text(self.title).font(look.title).color(ink).truncate();
        let name = match self.chip {
            Some(chip) => row().w_full().gap(8.0).center_y().min_w(0.0).child(chip).child(name.shrink().min_w(0.0)),
            None => name,
        };
        let wraps = self.thing == Thing::Pay;
        let under = self.under.map(|(words, ink)| {
            let x = text(words).font(SMALL).color(ink);
            if wraps { x.wrap() } else { x.truncate() }
        });
        let names = col().gap(2.0).child(name).children(under);
        let mut r = row();
        if let Some(key) = key {
            r = r.key(key);
        }
        r = r.role("button").label(said).focusable(true).w_full().gap(12.0).center_y();
        r = match self.thing {
            // A long list's rows are all one height, and light from side to side.
            Thing::Purchase => r.h(look.row).px(space::EDGE).press_fill(t.sunken),
            Thing::Rule => r.min_h(look.row).py(8.0).press_scale(motion::PRESS_ROW),
            _ => r.min_h(look.row).press_scale(motion::PRESS_ROW),
        };
        // Large text: a rule's Category goes under its Store, so neither is cut short.
        if self.thing == Thing::Rule && f.narrow() {
            return r.child(col().w_full().gap(2.0).child(names).children(self.end));
        }
        r.child(names.w(0.0).grow(1.0).min_w(0.0)).children(self.end)
    }
}

/// A page over the tabs: back, one tool, and what's on it.
pub fn page(key: &'static str, tool: El, inside: El, f: Frame) -> El {
    let back = round("back", "Back", &icons::LEFT, 22.0, f.t.accent).on_press(|s: &mut State, tx: &mut Tx| s.back(tx));
    let bar = row().w_full().h(52.0).pl(8.0).pr(space::EDGE).center_y().justify_between().child(back).child(tool);
    let feed = feed(format!("{key}-scroll"), inside.w_full().px(space::EDGE).pb(f.end() + 60.0));
    col().key(key).w_full().h_full().child(col().w_full().pt(f.top).child(bar)).child(feed)
}

/// What scrolls, filling the rest of the screen.
pub fn feed(key: impl Into<String>, inside: El) -> El {
    col().key(key.into()).role("main").w_full().h(0.0).grow(1.0).min_h(0.0).child(inside).scroll(ScrollSpec::default()).always_bounce_y(true)
}
