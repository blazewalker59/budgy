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
line!(PLUS, "b-plus", r#"<path d="M12 5v14M5 12h14"/>"#);
line!(PERSON, "b-person", r#"<circle cx="12" cy="8.5" r="3.75"/><path d="M4.75 20a7.25 7.25 0 0 1 14.5 0"/>"#);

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
