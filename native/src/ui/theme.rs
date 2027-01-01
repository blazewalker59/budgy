//! Budgy's own colours and type (the web's src/styles.css), light and dark. Each colour has one job.

use rune::{Color, El, TextStyle};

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
    pub accent_soft: Color,
    /// Words on a fill of `accent`.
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
}

fn rgb(hex: u32) -> Color {
    Color::srgb(hex)
}

pub fn theme(dark: bool) -> Theme {
    if dark {
        Theme {
            dark,
            background: rgb(0x101312),
            surface: rgb(0x171b1a),
            sunken: rgb(0x0c0f0e),
            border: rgb(0x262c2a),
            ink: rgb(0xedf0ee),
            muted: rgb(0x95a09b),
            accent: rgb(0x5cc4a8),
            accent_soft: rgb(0x15302a),
            on_accent: rgb(0x101312),
            over: rgb(0xff8a73),
            over_soft: rgb(0x3a1d17),
            planned: rgb(0xa995ff),
            need: rgb(0x7fb2f0),
            nice: rgb(0xe9b35a),
            fluff: rgb(0xf08bb7),
            rim: rgb(0x3f4643),
            outline: rgb(0x36675a),
            key_top: rgb(0x162925),
            key_edge: rgb(0x255146),
        }
    } else {
        Theme {
            dark,
            background: rgb(0xf6f5f1),
            surface: rgb(0xffffff),
            sunken: rgb(0xefeee9),
            border: rgb(0xe4e2db),
            ink: rgb(0x17191a),
            muted: rgb(0x62676b),
            accent: rgb(0x1f6f5c),
            accent_soft: rgb(0xe3f0ec),
            on_accent: rgb(0xffffff),
            over: rgb(0xc2412d),
            over_soft: rgb(0xfbe9e5),
            planned: rgb(0x6a4fd1),
            need: rgb(0x2f6db5),
            nice: rgb(0xb7791f),
            fluff: rgb(0xc2417a),
            rim: rgb(0xcdced0),
            outline: rgb(0x9abeb6),
            key_top: rgb(0xedf5f2),
            key_edge: rgb(0xb8d4cc),
        }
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
pub const HERO: TextStyle = TextStyle::new(48.0, 700.0).tracking(-1.7).features(TNUM);
pub const TITLE: TextStyle = TextStyle::new(28.0, 700.0).tracking(-0.6).features(TNUM);
/// A screen's own two or so parts, at its top.
pub const SUBTAB: TextStyle = TextStyle::new(23.0, 700.0).tracking(-0.5);
pub const SUBTAB_SMALL: TextStyle = TextStyle::new(19.0, 700.0).tracking(-0.4);
pub const HEAD: TextStyle = TextStyle::new(20.0, 700.0).tracking(-0.3).features(TNUM);
/// A balance, at the end of its Account.
pub const MONEY: TextStyle = TextStyle::new(20.0, 600.0).tracking(-0.2).features(TNUM);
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
pub const TAB: TextStyle = TextStyle::new(11.0, 600.0);
/// A name or an amount being typed.
pub const TYPED: TextStyle = TextStyle::new(17.0, 500.0);
pub const TYPED_MONEY: TextStyle = TextStyle::new(34.0, 700.0).tracking(-0.8);

/// Room around things, in points.
pub mod space {
    /// From the screen's side to what's on it.
    pub const EDGE: f32 = 20.0;
    /// Between a screen's parts, and a page's.
    pub const PARTS: f32 = 30.0;
    pub const PAGE_PARTS: f32 = 28.0;
    /// Columns of figures, at least this wide, so they line up from row to row.
    pub const NOW: f32 = 62.0;
    pub const TARGET: f32 = 70.0;
    pub const COLUMN: f32 = 8.0;
    /// The arrow at a row's end.
    pub const ARROW: f32 = 14.0;
}

/// The lines that hold the lists together.
pub mod rule {
    /// Under a part's name.
    pub const HEAD: f32 = 2.0;
    /// Under a day.
    pub const DAY: f32 = 1.5;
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
    Purchase,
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
    /// A row's least height.
    pub row: f32,
}

impl Theme {
    pub fn look(&self, thing: Thing) -> Look {
        match thing {
            Thing::Purchase => Look { end: BODY, row: 72.0 },
            Thing::Account => Look { end: MONEY, row: 71.0 },
            Thing::Bill | Thing::Pay => Look { end: BODY_BOLD, row: 64.0 },
            Thing::Rule | Thing::MoneyIn | Thing::Person | Thing::Phone => Look { end: BODY, row: 64.0 },
        }
    }

    /// Under something raised: a card, and a button on one.
    pub fn lift(&self, x: El) -> El {
        let [near, far] = if self.dark { [0.28, 0.14] } else { [0.06, 0.05] };
        let ink = if self.dark { Color::BLACK } else { Color::srgb(0x141d18) };
        x.shadow(1.0, 2.0, ink.alpha(near)).shadow(6.0, 18.0, ink.alpha(far))
    }

    pub fn key(&self, x: El) -> El {
        let ink = if self.dark { Color::BLACK.alpha(0.28) } else { Color::srgb(0x152e23).alpha(0.1) };
        x.shadow(2.0, 2.0, ink)
    }
}
