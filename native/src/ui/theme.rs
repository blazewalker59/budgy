//! Budgy's type, its room, and its colours as they're used. Each colour has one job; which it is, is in `palette`.

use rune::{Color, El, TextStyle};

use super::palette::{LABELS, NOW, Shades, Veil, WEB_MIX};
use crate::model::Tag;

pub const FONTS: &[&[u8]] = &[include_bytes!("../../fonts/Figtree.ttf")];

#[derive(Clone, Copy)]
pub struct Theme {
    pub dark: bool,
    pub background: Color,
    pub surface: Color,
    pub sunken: Color,
    pub border: Color,
    pub ink: Color,
    pub muted: Color,
    pub accent: Color,
    /// A figure that's fine, and doesn't press.
    pub good: Color,
    /// A chart's ordinary bars, when one among them can be chosen.
    pub bar: Color,
    pub accent_soft: Color,
    /// What's chosen, and words on something raised.
    pub highlight: Color,
    /// Words on any strong fill: `accent`, `over`, a Tag's.
    pub on_accent: Color,
    pub over: Color,
    pub over_soft: Color,
    pub planned: Color,
    pub need: Color,
    pub nice: Color,
    pub fluff: Color,
    /// Around something to fill in, or a choice not taken.
    pub rim: Color,
    /// Around a button that isn't the main one.
    pub outline: Color,
    /// A raised button: the top of its face, and its edge.
    pub key_top: Color,
    pub key_edge: Color,
    shades: &'static Shades,
}

fn rgb(hex: u32) -> Color {
    Color::srgb(hex)
}

fn veil((hex, much): Veil) -> Color {
    rgb(hex).alpha(much)
}

pub fn theme(dark: bool) -> Theme {
    let s = if dark { &NOW.dark } else { &NOW.light };
    Theme {
        dark,
        background: rgb(s.background),
        surface: rgb(s.surface),
        sunken: rgb(s.sunken),
        border: rgb(s.border),
        ink: rgb(s.ink),
        muted: rgb(s.muted),
        accent: rgb(s.accent),
        good: rgb(s.good),
        bar: rgb(s.bar),
        highlight: rgb(s.highlight),
        accent_soft: rgb(s.accent_soft),
        on_accent: rgb(s.on_accent),
        over: rgb(s.over),
        over_soft: rgb(s.over_soft),
        planned: rgb(s.planned),
        need: rgb(s.need),
        nice: rgb(s.nice),
        fluff: rgb(s.fluff),
        rim: rgb(s.rim),
        outline: rgb(s.outline),
        key_top: rgb(s.key_top),
        key_edge: rgb(s.key_edge),
        shades: s,
    }
}

/// The colours that come in sets, and the see-through ones.
impl Theme {
    pub fn glass(&self) -> [Color; 2] {
        [veil(self.shades.glass), veil(self.shades.glass_rim)]
    }

    pub fn light(&self) -> [Color; 2] {
        self.shades.light.map(veil)
    }

    pub fn scrim(&self) -> Color {
        veil(self.shades.scrim)
    }

    pub fn shadow(&self, much: f32) -> Color {
        rgb(self.shades.shadow).alpha(much)
    }

    /// A day's spending, 1 to 5; 0 is none.
    pub fn heat(&self, level: u8) -> Color {
        if level == 0 { self.sunken } else { rgb(self.shades.heat[(level as usize - 1).min(4)]) }
    }

    pub fn payday(&self) -> Color {
        rgb(self.shades.payday)
    }

    /// The `i`th biggest share of a whole.
    pub fn share(&self, i: usize) -> Color {
        rgb(self.shades.mix[i % self.shades.mix.len()])
    }

    pub fn rest(&self) -> Color {
        rgb(self.shades.rest)
    }

    /// The same, by what the server calls it.
    pub fn named_share(&self, web: &str) -> Color {
        WEB_MIX.iter().position(|x| x.eq_ignore_ascii_case(web)).map_or(self.rest(), |i| self.share(i))
    }

    /// A kind of Account's.
    pub fn kind(&self, title: &str) -> Color {
        let all = ["Cash", "Credit cards", "Investments", "Retirement", "Education", "Home & property", "Loans"];
        rgb(self.shades.kinds[all.iter().position(|x| *x == title).unwrap_or(7)])
    }

    /// One Account's, among its kind.
    pub fn account(&self, i: usize) -> Color {
        rgb(self.shades.lines[i % self.shades.lines.len()])
    }

    /// A label's ground and its words.
    pub fn label(&self, color: &str) -> (Color, Color) {
        let [ground, words] = self.shades.labels[LABELS.iter().position(|x| *x == color).unwrap_or(9)];
        (rgb(ground), rgb(words))
    }
}

impl Theme {
    pub fn tag(&self, t: Tag) -> Color {
        match t {
            Tag::Need => self.need,
            Tag::Nice => self.nice,
            Tag::Fluff => self.fluff,
        }
    }
}

/// Figures keep their columns, so a change rolls in place.
const TNUM: &str = "'tnum' 1";
pub const HERO: TextStyle = TextStyle::new(38.0, 700.0).tracking(-1.2).features(TNUM);
pub const TITLE: TextStyle = TextStyle::new(28.0, 700.0).tracking(-0.6).features(TNUM);
/// A screen's own two or so parts, at its top.
pub const SUBTAB: TextStyle = TextStyle::new(23.0, 700.0).tracking(-0.5);
pub const SUBTAB_SMALL: TextStyle = TextStyle::new(19.0, 700.0).tracking(-0.4);
pub const HEAD: TextStyle = TextStyle::new(20.0, 700.0).tracking(-0.3).features(TNUM);
pub const BODY: TextStyle = TextStyle::new(17.0, 500.0).features(TNUM);
pub const BODY_BOLD: TextStyle = TextStyle::new(17.0, 600.0).features(TNUM);
pub const TILE: TextStyle = TextStyle::new(16.0, 650.0);
pub const TILE_SMALL: TextStyle = TextStyle::new(15.0, 650.0).tracking(-0.1);
pub const WORDS: TextStyle = TextStyle::new(15.0, 600.0);
pub const WORDS_LIGHT: TextStyle = TextStyle::new(15.0, 500.0);
pub const SMALL: TextStyle = TextStyle::new(14.0, 500.0).features(TNUM);
pub const SMALL_BOLD: TextStyle = TextStyle::new(14.0, 650.0).features(TNUM);
/// Over a column of figures, and beside a bar that's gone over.
pub const FINE: TextStyle = TextStyle::new(13.0, 500.0).features(TNUM);
pub const FINE_BOLD: TextStyle = TextStyle::new(13.0, 600.0).features(TNUM);
/// On a chart: its days and its sums.
pub const AXIS: TextStyle = TextStyle::new(11.5, 500.0).features(TNUM);
pub const AXIS_BOLD: TextStyle = TextStyle::new(11.5, 650.0).features(TNUM);
pub const TAB: TextStyle = TextStyle::new(11.0, 600.0);
pub const TAB_SMALL: TextStyle = TextStyle::new(9.5, 600.0).tracking(-0.1);
/// A name or an amount being typed.
pub const TYPED: TextStyle = TextStyle::new(17.0, 500.0);
pub const TYPED_MONEY: TextStyle = TextStyle::new(34.0, 700.0).tracking(-0.8);

/// Room around things, in points.
pub mod space {
    /// From the screen's side to what's on it.
    pub const EDGE: f32 = 16.0;
    /// Between a screen's parts, and a page's.
    pub const PARTS: f32 = 20.0;
    pub const PAGE_PARTS: f32 = 20.0;
    /// Columns of figures, at least this wide, so they line up from row to row.
    pub const NOW: f32 = 62.0;
    pub const TARGET: f32 = 70.0;
    pub const COLUMN: f32 = 8.0;
    /// The days' own column.
    pub const DATE: f32 = 58.0;
}

/// The lines that hold the lists together.
pub mod rule {
    /// Under a part's name.
    pub const HEAD: f32 = 1.5;
    /// Between rows.
    pub const ROW: f32 = 1.0;
    /// Under the part of a screen that's showing.
    pub const TAB: f32 = 3.0;
}

/// How round each kind of thing is.
pub mod shape {
    pub const SHEET: f32 = 28.0;
    /// The one that asks for something now, and the bar that says what was done.
    pub const FRONT: f32 = 24.0;
    pub const MENU: f32 = 18.0;
    pub const TILE: f32 = 14.0;
    pub const FIELD: f32 = 12.0;
    /// As round as a finger's height allows.
    pub const PILL: f32 = 22.0;
    pub const MAIN: f32 = 12.0;
    pub const TOOL: f32 = 10.0;
}

/// How things move. None bounces: money shouldn't wobble.
pub mod motion {
    use rune::Spring;
    pub const PAGE: Spring = Spring::new(0.38, 0.0);
    pub const SHEET_IN: Spring = Spring::new(0.36, 0.0);
    pub const SHEET_OUT: Spring = Spring::new(0.26, 0.0);
    pub const BAR: Spring = Spring::new(0.34, 0.0);
    /// How far each gives under a finger.
    pub const PRESS_ROW: f32 = 0.98;
    pub const PRESS_WORDS: f32 = 0.97;
    pub const PRESS_PILL: f32 = 0.96;
    pub const PRESS_ICON: f32 = 0.9;
}

/// What something on screen is. Each kind is drawn in one place, so each can look like itself everywhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thing {
    Bill,
    Pay,
    Rule,
    Account,
    MoneyIn,
    Person,
    Phone,
}

/// A kind's own look.
#[derive(Clone, Copy)]
pub struct Look {
    /// What stands at a row's end.
    pub end: TextStyle,
}

impl Theme {
    pub fn look(&self, thing: Thing) -> Look {
        match thing {
            Thing::Account | Thing::Bill | Thing::Pay => Look { end: BODY_BOLD },
            Thing::Rule | Thing::MoneyIn | Thing::Person | Thing::Phone => Look { end: BODY },
        }
    }

    /// Under something raised: a card, and a button on one.
    pub fn lift(&self, x: El) -> El {
        let [near, far] = if self.dark { [0.28, 0.14] } else { [0.06, 0.05] };
        let ink = |a| self.shadow(a);
        x.shadow(1.0, 2.0, ink(near)).shadow(6.0, 18.0, ink(far))
    }

    pub fn key(&self, x: El) -> El {
        let ink = veil(self.shades.under_key);
        x.shadow(2.0, 2.0, ink)
    }
}
