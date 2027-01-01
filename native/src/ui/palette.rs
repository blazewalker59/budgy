//! Every colour in the app, by what it's for. Two whole sets: deep blue, and the green it replaced. `NOW` is the one in
//! use. The launch screen has its own copy of `background` (ios/Assets.xcassets), which a test holds to this.

/// A colour, and how much of it.
pub type Veil = (u32, f32);

pub struct Shades {
    pub background: u32,
    pub surface: u32,
    pub sunken: u32,
    pub border: u32,
    pub ink: u32,
    pub muted: u32,
    pub accent: u32,
    /// What's chosen, and words on something raised.
    pub highlight: u32,
    pub accent_soft: u32,
    /// Words on any strong fill: `accent`, `over`, a Tag's.
    pub on_accent: u32,
    pub over: u32,
    pub over_soft: u32,
    pub planned: u32,
    pub need: u32,
    pub nice: u32,
    pub fluff: u32,
    pub rim: u32,
    pub outline: u32,
    pub key_top: u32,
    pub key_edge: u32,
    pub glass: Veil,
    pub glass_rim: Veil,
    /// The tab bar's light: its middle and its edge.
    pub light: [Veil; 2],
    /// Over the screen behind a sheet.
    pub scrim: Veil,
    pub shadow: u32,
    /// Under a raised button.
    pub under_key: Veil,
    /// A day's spending, least to most.
    pub heat: [u32; 5],
    /// A payday's mark on one.
    pub payday: u32,
    /// Shares of a whole, biggest first, and what's left of them.
    pub mix: [u32; 9],
    pub rest: u32,
    /// Cash, Credit cards, Investments, Retirement, Education, Home & property, Loans, anything else.
    pub kinds: [u32; 8],
    /// One kind's Accounts, told apart.
    pub lines: [u32; 8],
    /// A label's ground and its words, in the order of `LABELS`.
    pub labels: [[u32; 2]; 10],
}

pub struct Palette {
    pub dark: Shades,
    pub light: Shades,
}

pub const NOW: &Palette = &DEEP_BLUE;

pub const LABELS: [&str; 10] = ["red", "orange", "amber", "green", "teal", "sky", "blue", "violet", "pink", "slate"];

/// What the server calls each of `mix`: the web's own colours (src/lib/format.ts).
pub const WEB_MIX: [&str; 9] = ["#2f7fc1", "#d1497f", "#d39a2a", "#1f9a78", "#7d5cf0", "#e0663f", "#3db3c9", "#9b7a2a", "#6c9a3a"];

/// Near-black blue, lit with ice. By eye and not by number: a blue this dark turns violet before its hue says so, so
/// every one is placed by OKLCH hue, 253 to 262 (pure blue is 264), and a test holds them there.
pub const DEEP_BLUE: Palette = Palette {
    dark: Shades {
        background: 0x020814,
        surface: 0x08162f,
        sunken: 0x050f20,
        border: 0x1d2e47,
        ink: 0xeff6ff,
        muted: 0x96a9c4,
        accent: 0x3988fd,
        highlight: 0xc4dbfb,
        accent_soft: 0x0b2245,
        on_accent: 0x020814,
        over: 0xff6644,
        over_soft: 0x3a1a14,
        planned: 0x8ff7c7,
        need: 0x21c9f9,
        nice: 0xfcca3c,
        fluff: 0xfe8fc1,
        rim: 0x3c5982,
        outline: 0x29579a,
        key_top: 0x0e2951,
        key_edge: 0x1b488a,
        glass: (0x0d223e, 0.74),
        glass_rim: (0xc4dbfb, 0.18),
        light: [(0x3988fd, 0.30), (0xc4dbfb, 0.14)],
        scrim: (0x000000, 0.55),
        shadow: 0x000000,
        under_key: (0x000000, 0.28),
        heat: [0x0c264a, 0x0f3467, 0x134286, 0x1b51a4, 0x2161c2],
        payday: 0xc4dbfb,
        mix: [0x3988fd, 0xcd5a91, 0xf2c632, 0x3fe6ee, 0xf8963b, 0xa0d495, 0x63bbff, 0xc59dae, 0x9d8607],
        rest: 0x7c8a9f,
        kinds: [0x3fe6ee, 0xf8963b, 0x3988fd, 0xa0d495, 0xf2c632, 0x63bbff, 0xcd5a91, 0x7c8a9f],
        lines: [0x3988fd, 0xcd5a91, 0xf2c632, 0x3fe6ee, 0xf8963b, 0xa0d495, 0x63bbff, 0x7c8a9f],
        labels: [
            [0x45201f, 0xfca5a5],
            [0x432914, 0xfdba74],
            [0x3f3212, 0xfcd34d],
            [0x173723, 0x86efac],
            [0x123a37, 0x5eead4],
            [0x112f43, 0x7dd3fc],
            [0x1b2a4d, 0x93c5fd],
            [0x2c2150, 0xc4b5fd],
            [0x441b30, 0xf9a8d4],
            [0x2a3441, 0xcbd5e1],
        ],
    },
    light: Shades {
        background: 0xf4f8ff,
        surface: 0xffffff,
        sunken: 0xe7effb,
        border: 0xd9e2ef,
        ink: 0x020814,
        muted: 0x4b5c74,
        accent: 0x104bbf,
        highlight: 0x104bbf,
        accent_soft: 0xddebfe,
        on_accent: 0xffffff,
        over: 0xc81414,
        over_soft: 0xfeeae6,
        planned: 0x0c4026,
        need: 0x007198,
        nice: 0x745c05,
        fluff: 0x881c52,
        rim: 0xb4c6de,
        outline: 0x86ade3,
        key_top: 0xf2f7ff,
        key_edge: 0xb2cdf2,
        glass: (0xffffff, 0.7),
        glass_rim: (0xffffff, 0.95),
        light: [(0x3988fd, 0.20), (0xffffff, 0.7)],
        scrim: (0x020814, 0.34),
        shadow: 0x031530,
        under_key: (0x062451, 0.1),
        heat: [0xdbe9fe, 0xc5dbfb, 0xaecdf9, 0x96bdf4, 0x7cadf3],
        payday: 0x062451,
        mix: [0x104bbf, 0xcd347e, 0xa68603, 0x015b4c, 0x853200, 0x1494e1, 0x5a7520, 0xcd6f73, 0x0b7d9d],
        rest: 0x738195,
        kinds: [0x015b4c, 0x853200, 0x104bbf, 0x5a7520, 0xa68603, 0x1494e1, 0xcd347e, 0x738195],
        lines: [0x104bbf, 0xcd347e, 0xa68603, 0x015b4c, 0x853200, 0x1494e1, 0x5a7520, 0x738195],
        labels: LIGHT_LABELS,
    },
};

const LIGHT_LABELS: [[u32; 2]; 10] = [
    [0xfee2e2, 0x991b1b],
    [0xffedd5, 0x9a3412],
    [0xfef3c7, 0x92400e],
    [0xdcfce7, 0x166534],
    [0xccfbf1, 0x115e59],
    [0xe0f2fe, 0x075985],
    [0xdbeafe, 0x1e40af],
    [0xede9fe, 0x5b21b6],
    [0xfce7f3, 0x9d174d],
    [0xe2e8f0, 0x334155],
];

const WEB: [u32; 9] = [0x2f7fc1, 0xd1497f, 0xd39a2a, 0x1f9a78, 0x7d5cf0, 0xe0663f, 0x3db3c9, 0x9b7a2a, 0x6c9a3a];
const WEB_KINDS: [u32; 8] = [0x1f9a78, 0xe0663f, 0x2f7fc1, 0x7d5cf0, 0xd39a2a, 0x3db3c9, 0xd1497f, 0x8a8f98];
const WEB_LINES: [u32; 8] = [0x1f9a78, 0x7d5cf0, 0xe0663f, 0x2f7fc1, 0xd39a2a, 0xd1497f, 0x3db3c9, 0x8a8f98];

/// The website's (src/styles.css), and the app's until the blue.
pub const GREEN: Palette = Palette {
    dark: Shades {
        background: 0x101312,
        surface: 0x171b1a,
        sunken: 0x0c0f0e,
        border: 0x262c2a,
        ink: 0xedf0ee,
        muted: 0x95a09b,
        accent: 0x5cc4a8,
        highlight: 0x5cc4a8,
        accent_soft: 0x15302a,
        on_accent: 0x101312,
        over: 0xff8a73,
        over_soft: 0x3a1d17,
        planned: 0xa995ff,
        need: 0x7fb2f0,
        nice: 0xe9b35a,
        fluff: 0xf08bb7,
        rim: 0x3f4643,
        outline: 0x36675a,
        key_top: 0x162925,
        key_edge: 0x255146,
        glass: (0x1e2422, 0.74),
        glass_rim: (0xffffff, 0.16),
        light: [(0x5cc4a8, 0.18), (0xffffff, 0.1)],
        scrim: (0x000000, 0.55),
        shadow: 0x000000,
        under_key: (0x000000, 0.28),
        heat: [0x1b2c27, 0x1b3b33, 0x1c4c40, 0x1d5f4e, 0x1f755e],
        payday: 0x5cc4a8,
        mix: WEB,
        rest: 0x8a8f93,
        kinds: WEB_KINDS,
        lines: WEB_LINES,
        labels: [
            [0x45201f, 0xfca5a5],
            [0x432914, 0xfdba74],
            [0x3f3212, 0xfcd34d],
            [0x173723, 0x86efac],
            [0x123a37, 0x5eead4],
            [0x112f43, 0x7dd3fc],
            [0x1b2a4d, 0x93c5fd],
            [0x2c2150, 0xc4b5fd],
            [0x441b30, 0xf9a8d4],
            [0x2a3441, 0xcbd5e1],
        ],
    },
    light: Shades {
        background: 0xf6f5f1,
        surface: 0xffffff,
        sunken: 0xefeee9,
        border: 0xe4e2db,
        ink: 0x17191a,
        muted: 0x62676b,
        accent: 0x1f6f5c,
        highlight: 0x1f6f5c,
        accent_soft: 0xe3f0ec,
        on_accent: 0xffffff,
        over: 0xc2412d,
        over_soft: 0xfbe9e5,
        planned: 0x6a4fd1,
        need: 0x2f6db5,
        nice: 0xb7791f,
        fluff: 0xc2417a,
        rim: 0xcdced0,
        outline: 0x9abeb6,
        key_top: 0xedf5f2,
        key_edge: 0xb8d4cc,
        glass: (0xffffff, 0.7),
        glass_rim: (0xffffff, 0.95),
        light: [(0x1f6f5c, 0.13), (0xffffff, 0.7)],
        scrim: (0x000000, 0.32),
        shadow: 0x141d18,
        under_key: (0x152e23, 0.1),
        heat: [0xd3e9e1, 0xb8dccf, 0x9dccbb, 0x73b39d, 0x4a9a80],
        payday: 0x1f6f5c,
        mix: WEB,
        rest: 0x8a8f93,
        kinds: WEB_KINDS,
        lines: WEB_LINES,
        labels: LIGHT_LABELS,
    },
};

#[cfg(test)]
mod tests {
    use super::*;

    fn rgb(c: u32) -> [f64; 3] {
        [16, 8, 0].map(|s| {
            let v = (c >> s & 255) as f64 / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        })
    }

    fn contrast(a: u32, b: u32) -> f64 {
        let l = [a, b].map(|c| rgb(c).iter().zip([0.2126, 0.7152, 0.0722]).map(|(x, w)| x * w).sum::<f64>() + 0.05);
        l[0].max(l[1]) / l[0].min(l[1])
    }

    /// How a colour is seen, by everyone or with each kind of colour blindness (Machado 2009), then in OKLab.
    fn seen(c: u32, by: usize) -> [f64; 3] {
        const BY: [[[f64; 3]; 3]; 4] = [
            [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            [[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]],
            [[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.011820, 0.042940, 0.968881]],
            [[1.255528, -0.076749, -0.178779], [-0.078411, 0.930809, 0.147602], [0.004733, 0.691367, 0.303900]],
        ];
        let times = |m: [[f64; 3]; 3], v: [f64; 3]| m.map(|r| r[0] * v[0] + r[1] * v[1] + r[2] * v[2]);
        let v = times(BY[by], rgb(c)).map(|x| x.clamp(0.0, 1.0));
        let v = times([[0.4122214708, 0.5363325363, 0.0514459929], [0.2119034982, 0.6806995451, 0.1073969566], [0.0883024619, 0.2817188376, 0.6299787005]], v).map(f64::cbrt);
        times([[0.2104542553, 0.7936177850, -0.0040720468], [1.9779984951, -2.4285922050, 0.4505937099], [0.0259040371, 0.7827717662, -0.8086757660]], v)
    }

    fn apart(a: u32, b: u32, by: usize) -> f64 {
        seen(a, by).iter().zip(seen(b, by)).map(|(x, y)| (x - y).powi(2)).sum::<f64>().sqrt() * 100.0
    }

    #[test]
    fn words_and_marks_can_be_read_on_every_ground() {
        for (mode, s) in [("dark", &DEEP_BLUE.dark), ("light", &DEEP_BLUE.light)] {
            let least = |what: &str, a: u32, b: u32, n: f64| assert!(contrast(a, b) >= n, "{mode}: {what} {a:06x} on {b:06x} is {:.2}", contrast(a, b));
            for ground in [s.background, s.surface, s.sunken] {
                for (what, c) in [("ink", s.ink), ("muted", s.muted), ("accent", s.accent), ("over", s.over), ("planned", s.planned), ("need", s.need), ("nice", s.nice), ("fluff", s.fluff)] {
                    least(what, c, ground, 4.5);
                }
            }
            for c in s.mix.iter().chain(&s.kinds).chain(&s.lines).chain([&s.rest]) {
                least("a share", *c, s.surface, 3.0);
                least("a share", *c, s.background, 3.0);
            }
            for ground in [s.key_top, s.accent_soft] {
                least("a button's words", s.highlight, ground, 4.5);
            }
            least("a count", s.accent, s.accent_soft, 4.5);
            least("a warning", s.over, s.over_soft, 4.5);
            for fill in [s.accent, s.over, s.need, s.nice, s.fluff, s.planned] {
                least("words on a fill", s.on_accent, fill, 4.5);
            }
            for day in s.heat {
                least("a day's sum", s.ink, day, 4.5);
                least("a payday", s.payday, day, 3.0);
                least("a bill's day", s.planned, day, 3.0);
            }
            for [ground, words] in s.labels {
                least("a label", words, ground, 4.5);
            }
        }
    }

    #[test]
    fn what_a_colour_means_survives_colour_blindness() {
        for (mode, s) in [("dark", &DEEP_BLUE.dark), ("light", &DEEP_BLUE.light)] {
            let means = [("fine", s.accent), ("over", s.over), ("planned", s.planned), ("need", s.need), ("nice", s.nice), ("fluff", s.fluff)];
            for by in 0..4 {
                for (i, a) in means.iter().enumerate() {
                    for b in &means[i + 1..] {
                        assert!(apart(a.1, b.1, by) >= 4.0, "{mode}, seen {by}: {} and {} are {:.1} apart", a.0, b.0, apart(a.1, b.1, by));
                    }
                }
                for (i, a) in s.mix.iter().enumerate() {
                    for b in &s.mix[i + 1..] {
                        assert!(apart(*a, *b, by) >= 5.0, "{mode}, seen {by}: {a:06x} and {b:06x} are {:.1} apart", apart(*a, *b, by));
                    }
                }
            }
        }
    }

    /// Blue, with no hesitation: nothing around the figures leans violet, and no figure's own colour is purple. The one
    /// exception is a label someone named violet.
    #[test]
    fn nothing_is_purple() {
        let hue = |c: u32| {
            let [_, a, b] = seen(c, 0);
            (a.hypot(b), b.atan2(a).to_degrees().rem_euclid(360.0))
        };
        for (mode, s) in [("dark", &DEEP_BLUE.dark), ("light", &DEEP_BLUE.light)] {
            let around = [s.background, s.surface, s.sunken, s.border, s.ink, s.muted, s.accent, s.highlight, s.accent_soft, s.rim, s.outline, s.key_top, s.key_edge, s.glass.0, s.glass_rim.0, s.light[0].0, s.light[1].0, s.scrim.0, s.shadow, s.under_key.0, s.payday, s.rest];
            for c in around.into_iter().chain(s.heat) {
                let (much, h) = hue(c);
                assert!(much < 0.004 || (250.0..264.0).contains(&h), "{mode}: {c:06x} is at {h:.0}");
            }
            for c in [s.over, s.planned, s.need, s.nice, s.fluff].into_iter().chain(s.mix).chain(s.kinds).chain(s.lines) {
                let (_, h) = hue(c);
                assert!(!(266.0..342.0).contains(&h), "{mode}: {c:06x} is at {h:.0}");
            }
        }
    }

    /// One place for colours: nothing else names one, but Google's own mark.
    #[test]
    fn no_colour_is_written_anywhere_else() {
        fn look(dir: &std::path::Path, found: &mut Vec<String>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    look(&p, found);
                    continue;
                }
                let name = p.file_name().unwrap().to_string_lossy().into_owned();
                if !name.ends_with(".rs") || ["palette.rs", "icons.rs"].contains(&name.as_str()) {
                    continue;
                }
                for (i, l) in std::fs::read_to_string(&p).unwrap().lines().enumerate() {
                    let hex = l.match_indices("0x").any(|(at, _)| l[at + 2..].chars().filter(|c| *c != '_').take_while(char::is_ascii_hexdigit).count() >= 6);
                    let named = ["Color::BLACK", "Color::WHITE", "srgb_u8", "srgba"].iter().any(|x| l.contains(x));
                    if (hex || named) && !l.contains("GOOGLE") {
                        found.push(format!("{name}:{}", i + 1));
                    }
                }
            }
        }
        let mut found = vec![];
        look(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut found);
        found.retain(|x| !x.starts_with("palette"));
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn the_launch_screen_is_the_same_ground() {
        let set: serde_json::Value = serde_json::from_str(include_str!("../../ios/Assets.xcassets/LaunchBackground.colorset/Contents.json")).unwrap();
        for (i, want) in [NOW.light.background, NOW.dark.background].into_iter().enumerate() {
            let c = &set["colors"][i]["color"]["components"];
            let got = ["red", "green", "blue"].map(|k| u32::from_str_radix(c[k].as_str().unwrap().trim_start_matches("0x"), 16).unwrap());
            assert_eq!(got[0] << 16 | got[1] << 8 | got[2], want, "ios/Assets.xcassets/LaunchBackground.colorset");
        }
    }
}
