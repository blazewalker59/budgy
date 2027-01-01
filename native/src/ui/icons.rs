//! Line icons on a 24 grid, in ink.

use rune::Icon;

macro_rules! line {
    ($id:ident, $name:literal, $body:literal) => {
        pub static $id: Icon = Icon {
            name: $name,
            view: 24.0,
            body: concat!(
                r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">"#,
                $body,
                "</g>"
            ),
        };
    };
}

line!(OVERVIEW, "b-overview", r#"<path d="M4 13a8 8 0 1 1 16 0"/><path d="M12 13l3.5-4"/><path d="M4 18h16"/>"#);
line!(SPENDING, "b-spending", r#"<path d="M6 3.5h12v17l-3-2-3 2-3-2-3 2z"/><path d="M9.5 8.5h5M9.5 12.5h5"/>"#);
line!(PLAN, "b-plan", r#"<rect x="4" y="5" width="16" height="15" rx="2.5"/><path d="M4 10h16M8.5 3v4M15.5 3v4"/>"#);
line!(ACCOUNTS, "b-accounts", r#"<rect x="3" y="6" width="18" height="13" rx="2.5"/><path d="M3 10.5h18M7 15h3"/>"#);
line!(LEFT, "b-left", r#"<path d="M15 6l-6 6 6 6"/>"#);
line!(RIGHT, "b-right", r#"<path d="M9 6l6 6-6 6"/>"#);
line!(DOWN, "b-down", r#"<path d="M6 9l6 6 6-6"/>"#);
line!(SEARCH, "b-search", r#"<circle cx="11" cy="11" r="6.5"/><path d="M16 16l4.5 4.5"/>"#);
line!(CROSS, "b-cross", r#"<path d="M7 7l10 10M17 7L7 17"/>"#);
line!(CHECK, "b-check", r#"<path d="M5 12.5l4.5 4.5L19 7.5"/>"#);
line!(ORDER, "b-order", r#"<path d="M7 5v14M3.5 15.5L7 19l3.5-3.5M17 19V5M13.5 8.5L17 5l3.5 3.5"/>"#);
line!(FILTER, "b-filter", r#"<path d="M4 7h16M7 12h10M10 17h4"/>"#);
line!(CHARTS, "b-charts", r#"<path d="M5 20v-7M12 20V4M19 20V9"/>"#);
line!(PERSON, "b-person", r#"<circle cx="12" cy="8.5" r="3.75"/><path d="M4.75 20a7.25 7.25 0 0 1 14.5 0"/>"#);
line!(UP, "b-up", r#"<path d="M6 15l6-6 6 6"/>"#);
line!(UNDO, "b-undo", r#"<path d="M3 10h10a7 7 0 0 1 7 7v1M8 5l-5 5 5 5"/>"#);
line!(TRASH, "b-trash", r#"<path d="M4 6h16M9 6V3h6v3M6 6l1 15h10l1-15m-8 4v7m4-7v7"/>"#);
line!(ARROW, "b-arrow", r#"<path d="M5 12h14m-5-5 5 5-5 5"/>"#);
line!(RULE, "b-rule", r#"<path d="M5 5v10q0 3 3 3h11m-4-4 4 4-4 4"/><circle cx="5" cy="5" r="2.5" fill="currentColor"/>"#);

// What a Category is for (`glyphs`).
line!(BASKET, "c-basket", r#"<path d="M2 10h20l-2.5 10h-15zM6 10l4-7m8 7-4-7m-4 11v2m4-2v2"/>"#);
line!(FORK, "c-fork", r#"<path d="M4 3v6a3 3 0 0 0 6 0V3M7 3v18M19 3c-3 2-4 5-4 10h4m0-10v18"/>"#);
line!(CUP, "c-cup", r#"<path d="M5 9h11v5a5 5 0 0 1-5 5h-1a5 5 0 0 1-5-5zM16 10.5h1.5a2.2 2.2 0 0 1 0 4.4H16M8.5 3.5v2M12.5 3.5v2"/>"#);
line!(GLASS, "c-glass", r#"<path d="M7 3.5h10l-.6 5a4.4 4.4 0 0 1-8.8 0zM12 13v7.5M8.5 20.5h7"/>"#);
line!(BAG, "c-bag", r#"<path d="M5 7h14l1.5 14h-17zM9 10V6a3 3 0 0 1 6 0v4"/>"#);
line!(HOUSE, "c-house", r#"<path d="m3 11 9-8 9 8m-16-2v11h5v-6h4v6h5V9"/>"#);
line!(ROLLER, "c-roller", r#"<rect x="4" y="3.5" width="13" height="5.5" rx="1.5"/><path d="M17 6.2h3v5.3h-8V15"/><rect x="10.2" y="15" width="3.6" height="6" rx="1"/>"#);
line!(CAR, "c-car", r#"<path d="M4 10l2.5-6h11l2.5 6M4 10h16l1 3v5H3v-5zM6 14h2m8 0h2M5 18v2m14-2v2"/>"#);
line!(SUITCASE, "c-suitcase", r#"<rect x="3.5" y="7.5" width="17" height="12.5" rx="2.5"/><path d="M8.5 7.5V5A1.5 1.5 0 0 1 10 3.5h4A1.5 1.5 0 0 1 15.5 5v2.5M8.5 7.5V20M15.5 7.5V20"/>"#);
line!(TICKET, "c-ticket", r#"<path d="M3 6h18v4a2 2 0 0 0 0 4v4H3v-4a2 2 0 0 0 0-4zm12 0v2m0 3v2m0 3v2"/>"#);
line!(HEALTH, "c-health", r#"<path d="M10 3h4v7h7v4h-7v7h-4v-7H3v-4h7z"/>"#);
line!(DUMBBELL, "c-dumbbell", r#"<path d="M7 7.5v9M3.5 10v4M17 7.5v9M20.5 10v4M7 12h10"/>"#);
line!(SCISSORS, "c-scissors", r#"<circle cx="6.5" cy="7" r="2.5"/><circle cx="6.5" cy="17" r="2.5"/><path d="M8.6 8.4L20 17M8.6 15.6L20 7"/>"#);
line!(SHIRT, "c-shirt", r#"<path d="M9 4L3.5 6.5 5 11l3-1v10.5h8V10l3 1 1.5-4.5L15 4a3 3 0 0 1-6 0z"/>"#);
line!(BOLT, "c-bolt", r#"<path d="M13 3L5 14h6l-1 7 9-11h-6.5z"/>"#);
line!(PHONE, "c-phone", r#"<rect x="6.5" y="3" width="11" height="18" rx="2.5"/><path d="M11 17.5h2"/>"#);
line!(REPEAT, "c-repeat", r#"<path d="M5 11a7 7 0 0 1 12-4l2 2M19 4.5V9h-4.5M19 13a7 7 0 0 1-12 4l-2-2M5 19.5V15h4.5"/>"#);
line!(BILL, "c-bill", r#"<rect x="3" y="4" width="18" height="16" rx="3"/><path d="M7 9h10m-10 5h6"/>"#);
line!(SHIELD, "c-shield", r#"<path d="M12 3l7.5 3v5.5c0 4.5-3 7.8-7.5 9.5-4.5-1.7-7.5-5-7.5-9.5V6z"/>"#);
line!(BANK, "c-bank", r#"<path d="M2 9l10-6 10 6H2zm2 12h16M6 12v6m6-6v6m6-6v6"/>"#);
line!(CASH, "c-cash", r#"<rect x="3" y="6" width="18" height="12" rx="2.5"/><circle cx="12" cy="12" r="2.5"/><path d="M6.5 12h.01M17.5 12h.01"/>"#);
line!(FACE, "c-face", r#"<circle cx="12" cy="12" r="8.75"/><path d="M9 9.8v.4M15 9.8v.4M8.3 14.2c2 2.6 5.4 2.6 7.4 0"/>"#);
line!(BOOK, "c-book", r#"<path d="M12 6.5C10 5 7 4.5 3.5 4.5v13c3.5 0 6.5.5 8.5 2 2-1.5 5-2 8.5-2v-13C17 4.5 14 5 12 6.5zm0 0v13"/>"#);
line!(PAW, "c-paw", r#"<path d="M12 12c-3 0-5.5 2.8-5.5 5.3 0 1.8 1.3 2.9 2.9 2.9 1 0 1.5-.4 2.6-.4s1.6.4 2.6.4c1.6 0 2.9-1.1 2.9-2.9C17.5 14.8 15 12 12 12z"/><g fill="currentColor" stroke="none"><circle cx="4.3" cy="11" r="1.9"/><circle cx="9" cy="6" r="2.1"/><circle cx="15" cy="6" r="2.1"/><circle cx="19.7" cy="11" r="1.9"/></g>"#);
line!(HEART, "c-heart", r#"<path d="M12 20C6 15.8 3.5 12.6 3.5 9.2A4.7 4.7 0 0 1 12 6.6a4.7 4.7 0 0 1 8.5 2.6c0 3.4-2.5 6.6-8.5 10.8z"/>"#);
line!(GIFT, "c-gift", r#"<path d="M4.5 11v9.5h15V11M3 7h18v4H3zM12 7v13.5M12 7c-5.5 0-5-4-2.7-4C11.5 3 12 7 12 7zm0 0c5.5 0 5-4 2.7-4C12.5 3 12 7 12 7z"/>"#);
line!(BOX, "c-box", r#"<path d="M4 8l8-4.5L20 8v8.5L12 21l-8-4.5zM4 8l8 4.5L20 8M12 12.5V21"/>"#);
line!(LEAF, "c-leaf", r#"<path d="M8 17.5C5 9 11 4.5 20 4.5 20.5 14 15.5 19 8 17.5zM5 20.5c1-4 4-7.5 8-9.5"/>"#);
line!(TAG, "c-tag", r#"<path d="M4 4.5h7.5L20.5 13l-7.5 7.5L4 11.8zM8.3 8.7v.2"/>"#);

/// Google's mark, in its own colours (developers.google.com/identity/branding-guidelines).
pub static GOOGLE: Icon = Icon {
    name: "b-google",
    view: 48.0,
    body: concat!(
        r##"<path fill="#EA4335" d="M24 9.5c3.54 0 6.71 1.22 9.21 3.6l6.85-6.85C35.9 2.38 30.47 0 24 0 14.62 0 6.51 5.38 2.56 13.22l7.98 6.19C12.43 13.72 17.74 9.5 24 9.5z"/>"##,
        r##"<path fill="#4285F4" d="M46.98 24.55c0-1.57-.15-3.09-.38-4.55H24v9.02h12.94c-.58 2.96-2.26 5.48-4.78 7.18l7.73 6c4.51-4.18 7.09-10.36 7.09-17.65z"/>"##,
        r##"<path fill="#FBBC05" d="M10.53 28.59c-.48-1.45-.76-2.99-.76-4.59s.27-3.14.76-4.59l-7.98-6.19C.92 16.46 0 20.12 0 24c0 3.88.92 7.54 2.56 10.78l7.97-6.19z"/>"##,
        r##"<path fill="#34A853" d="M24 48c6.48 0 11.93-2.13 15.89-5.81l-7.73-6c-2.15 1.45-4.92 2.3-8.16 2.3-6.26 0-11.57-4.22-13.47-9.91l-7.98 6.19C6.51 42.62 14.62 48 24 48z"/>"##
    ),
};
