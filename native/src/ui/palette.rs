//! Every colour in the app, by what it's for. Two whole sets: black with blue on it, and the green it replaced. `NOW` is the one in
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
    /// A figure that's fine, and doesn't press.
    pub good: u32,
    /// A chart's ordinary bars, when one among them can be chosen.
    pub bar: u32,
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

pub const NOW: &Palette = &BLACK;

pub const LABELS: [&str; 10] = ["red", "orange", "amber", "green", "teal", "sky", "blue", "violet", "pink", "slate"];

/// What the server calls each of `mix`: the web's own colours (src/lib/format.ts).
pub const WEB_MIX: [&str; 9] = ["#2f7fc1", "#d1497f", "#d39a2a", "#1f9a78", "#7d5cf0", "#e0663f", "#3db3c9", "#9b7a2a", "#6c9a3a"];

/// Black, and white words on it: blue is only what can be pressed, what's chosen, how far along something is, and a
/// chart's leading line. Ice is its one helper. Every ground, line and ordinary bar is a grey.
pub const BLACK: Palette = Palette {
    dark: Shades {
        background: 0x000000,
        surface: 0x101112,
        sunken: 0x0a0b0c,
        border: 0x28292b,
        ink: 0xffffff,
        muted: 0x9c9da1,
        accent: 0x2f7fff,
        good: 0xffffff,
        bar: 0x7d7e83,
        highlight: 0xc4dbfb,
        accent_soft: 0x1a1b1d,
        on_accent: 0x000000,
        over: 0xfa663e,
        over_soft: 0x331510,
        planned: 0xa2eac4,
        need: 0x6cbfda,
        nice: 0xdeb567,
        fluff: 0xbf849f,
        rim: 0x4b4c50,
        outline: 0x3a3b3e,
        key_top: 0x202123,
        key_edge: 0x303134,
        glass: (0x17181a, 0.78),
        glass_rim: (0xffffff, 0.13),
        light: [(0xffffff, 0.12), (0xffffff, 0.08)],
        scrim: (0x000000, 0.6),
        shadow: 0x000000,
        under_key: (0x000000, 0.28),
        heat: [0x1c1d1f, 0x2b2c2f, 0x3b3c40, 0x4c4d52, 0x1d57bd],
        payday: 0xc4dbfb,
        mix: [0x2f7fff, 0xea94bb, 0xf2cb8f, 0x8fe7dd, 0xc77532, 0x96b572, 0x336ea6, 0x8d747d, 0x666825],
        rest: 0x85868b,
        kinds: [0x8fe7dd, 0xc77532, 0x2f7fff, 0x96b572, 0xf2cb8f, 0x336ea6, 0xea94bb, 0x85868b],
        lines: [0x2f7fff, 0xea94bb, 0xf2cb8f, 0x8fe7dd, 0xc77532, 0x96b572, 0x336ea6, 0x85868b],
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
        background: 0xf5f5f6,
        surface: 0xffffff,
        sunken: 0xeaeaec,
        border: 0xdededf,
        ink: 0x0a0a0b,
        muted: 0x5d5e62,
        accent: 0x0b4fd8,
        good: 0x0a0a0b,
        bar: 0x85868b,
        highlight: 0x0b4fd8,
        accent_soft: 0xeeeeef,
        on_accent: 0xffffff,
        over: 0xca1a01,
        over_soft: 0xfdebe7,
        planned: 0x003e21,
        need: 0x2f6770,
        nice: 0x746022,
        fluff: 0x771a4e,
        rim: 0xc3c4c7,
        outline: 0xcdced1,
        key_top: 0xf8f8f9,
        key_edge: 0xd9d9dc,
        glass: (0xffffff, 0.74),
        glass_rim: (0xffffff, 0.95),
        light: [(0x0a0a0b, 0.07), (0x0a0a0b, 0.05)],
        scrim: (0x000000, 0.34),
        shadow: 0x0a0a0b,
        under_key: (0x0a0a0b, 0.08),
        heat: [0xe9e9eb, 0xd9d9dc, 0xc8c8cc, 0xb5b6ba, 0x86b2fa],
        payday: 0x0b3a96,
        mix: [0x0b4fd8, 0xa74f7b, 0xb3832c, 0x00545b, 0x8f3d04, 0x6d9370, 0x3781ab, 0x5b382e, 0x706e42],
        rest: 0x7c7d82,
        kinds: [0x00545b, 0x8f3d04, 0x0b4fd8, 0x6d9370, 0xb3832c, 0x3781ab, 0xa74f7b, 0x7c7d82],
        lines: [0x0b4fd8, 0xa74f7b, 0xb3832c, 0x00545b, 0x8f3d04, 0x6d9370, 0x3781ab, 0x7c7d82],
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

/// The website's (src/styles.css), and the app's until the black.
pub const GREEN: Palette = Palette {
    dark: Shades {
        background: 0x101312,
        surface: 0x171b1a,
        sunken: 0x0c0f0e,
        border: 0x262c2a,
        ink: 0xedf0ee,
        muted: 0x95a09b,
        accent: 0x5cc4a8,
        good: 0x5cc4a8,
        bar: 0x5cc4a8,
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
        good: 0x1f6f5c,
        bar: 0x1f6f5c,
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
        for (mode, s) in [("dark", &BLACK.dark), ("light", &BLACK.light)] {
            let least = |what: &str, a: u32, b: u32, n: f64| assert!(contrast(a, b) >= n, "{mode}: {what} {a:06x} on {b:06x} is {:.2}", contrast(a, b));
            for ground in [s.background, s.surface, s.sunken] {
                for (what, c) in [("ink", s.ink), ("muted", s.muted), ("accent", s.accent), ("over", s.over), ("planned", s.planned), ("need", s.need), ("nice", s.nice), ("fluff", s.fluff), ("good", s.good)] {
                    least(what, c, ground, 4.5);
                }
            }
            for c in s.mix.iter().chain(&s.kinds).chain(&s.lines).chain([&s.rest, &s.bar]) {
                least("a share", *c, s.surface, 3.0);
                least("a share", *c, s.background, 3.0);
            }
            for ground in [s.key_top, s.accent_soft] {
                least("a button's words", s.ink, ground, 4.5);
                least("a button's icon", s.accent, ground, 3.0);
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
        for (mode, s) in [("dark", &BLACK.dark), ("light", &BLACK.light)] {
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

    /// A black app with blue on it: every ground, line and plain word is a grey, what presses is blue, nothing is purple.
    /// The one exception is a label someone named violet.
    #[test]
    fn the_blue_is_only_on_what_does_something() {
        let hue = |c: u32| {
            let [_, a, b] = seen(c, 0);
            (a.hypot(b), b.atan2(a).to_degrees().rem_euclid(360.0))
        };
        for (mode, s) in [("dark", &BLACK.dark), ("light", &BLACK.light)] {
            let greys = [s.background, s.surface, s.sunken, s.border, s.ink, s.muted, s.good, s.bar, s.accent_soft, s.rim, s.outline, s.key_top, s.key_edge, s.glass.0, s.glass_rim.0, s.light[0].0, s.light[1].0, s.scrim.0, s.shadow, s.under_key.0, s.rest];
            for c in greys.into_iter().chain(s.heat[..4].iter().copied()) {
                assert!(hue(c).0 < 0.0085, "{mode}: {c:06x} isn't a grey, {:.4}", hue(c).0);
            }
            for c in [s.accent, s.highlight, s.payday, s.heat[4]] {
                assert!((250.0..264.0).contains(&hue(c).1), "{mode}: {c:06x} is at {:.0}", hue(c).1);
            }
            for c in [s.over, s.planned, s.need, s.nice, s.fluff].into_iter().chain(s.mix).chain(s.kinds).chain(s.lines).filter(|c| hue(*c).0 > 0.0085) {
                assert!(!(266.0..342.0).contains(&hue(c).1), "{mode}: {c:06x} is at {:.0}", hue(c).1);
            }
            // The lead: nothing else is as strong, but what warns.
            for c in [s.planned, s.need, s.nice, s.fluff] {
                assert!(hue(c).0 < 0.75 * hue(s.accent).0, "{mode}: {c:06x} is as loud as the blue");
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
