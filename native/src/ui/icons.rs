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
