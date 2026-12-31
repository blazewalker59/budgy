//! Budgy's own colours and type (the web's src/styles.css), light and dark. Each colour has one job.

use rune::{Color, TextStyle};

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
pub const HERO: TextStyle = TextStyle::new(52.0, 700.0).tracking(-1.6).features(TNUM);
pub const TITLE: TextStyle = TextStyle::new(28.0, 700.0).tracking(-0.6).features(TNUM);
pub const HEAD: TextStyle = TextStyle::new(20.0, 700.0).tracking(-0.3).features(TNUM);
pub const BODY: TextStyle = TextStyle::new(17.0, 500.0).features(TNUM);
pub const BODY_BOLD: TextStyle = TextStyle::new(17.0, 600.0).features(TNUM);
pub const TILE: TextStyle = TextStyle::new(16.0, 600.0);
pub const SMALL: TextStyle = TextStyle::new(14.0, 500.0).features(TNUM);
pub const TAB: TextStyle = TextStyle::new(11.0, 600.0);
