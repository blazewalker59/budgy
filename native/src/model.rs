//! What the server says (`/api/v1`, budgy-api's src/lib/api/views.ts). Money is whole cents, and every total here
//! was worked out there: this app adds nothing up.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tag {
    Need,
    #[default]
    Nice,
    #[serde(other)]
    Fluff,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub month: String,
    pub today: String,
    pub months: Vec<String>,
    pub everyday: Everyday,
    pub pace: Pace,
    pub categories: Vec<CategoryRow>,
    pub housing: Vec<CategoryRow>,
    pub stores: Vec<StoreRow>,
    pub bills: Bills,
    pub pay: Option<Pay>,
    pub coming_up: Vec<Coming>,
    pub behind: Vec<Behind>,
    pub to_sort: ToSort,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Everyday {
    pub spent: i64,
    pub target: i64,
    pub on_pace: i64,
    pub elapsed: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pace {
    pub daily: Vec<i64>,
    pub total: Vec<i64>,
    pub today: Option<i64>,
    pub usual: Option<Vec<f64>>,
    pub vs_usual: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryRow {
    pub name: String,
    pub tag: Tag,
    pub spent: i64,
    pub target: Option<i64>,
    pub purchases: u32,
    pub planned_paid: i64,
    pub planned_left: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StoreRow {
    pub store: String,
    pub amount: i64,
    pub purchases: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bills {
    pub paid: i64,
    pub expected: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pay {
    pub amount: i64,
    pub left: i64,
    pub next: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Coming {
    pub plan: String,
    pub name: String,
    pub category: String,
    pub due: String,
    pub amount: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Behind {
    pub account: String,
    pub last: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToSort {
    pub stores: u32,
    pub purchases: u32,
    pub amount: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Purchase {
    pub id: String,
    pub date: String,
    pub store: String,
    pub description: String,
    pub account: String,
    pub owner: String,
    pub category: String,
    /// Where to Move it, likeliest first.
    pub suggest: Vec<String>,
    pub usual: String,
    #[serde(rename = "move")]
    pub moved: Option<String>,
    /// Where its Store always goes, if anywhere: what "Always" says it saw.
    #[serde(default)]
    pub rule: Option<String>,
    pub tag: Tag,
    pub planned: bool,
    pub amount: i64,
    pub note: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Purchases {
    pub today: String,
    pub count: u32,
    pub total: i64,
    pub items: Vec<Purchase>,
    pub next: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Unsorted {
    pub store: String,
    pub purchases: u32,
    pub spent: i64,
    pub last: String,
    pub suggest: Vec<String>,
    pub recent: Vec<Purchase>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    pub name: String,
    pub tag: Tag,
    pub housing: bool,
    pub uses: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sort {
    pub today: String,
    pub stores: Vec<Unsorted>,
    pub categories: Vec<Choice>,
}

/// A Store Rule: where a Store always goes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub store: String,
    /// The bank's Category it's only for; None: every purchase.
    pub source: Option<String>,
    /// None: it only sets how much the Store matters, from the web.
    pub category: Option<String>,
    pub tag: Option<Tag>,
    /// What it covers, and the newest of them.
    pub purchases: u32,
    pub last: Option<String>,
}

/// A rule the Moves suggest.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Suggested {
    pub store: String,
    pub category: String,
    pub moved: u32,
    pub purchases: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rules {
    pub rules: Vec<Rule>,
    pub suggestions: Vec<Suggested>,
}

/// What undoing "Always" needs.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AlwaysWas {
    pub was: Option<String>,
    /// Moves it made redundant.
    pub cleared: Vec<String>,
}

/// The answer to a change: the totals and rows as they are now.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Changed {
    pub overviews: Vec<Overview>,
    pub sort: Sort,
    pub purchases: Vec<Purchase>,
    pub undo: Option<AlwaysWas>,
    /// After a change to them.
    #[serde(default)]
    pub rules: Option<Rules>,
    /// What the Household's reads are at now.
    pub tag: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Me {
    pub name: String,
    pub email: String,
    pub household: Option<Household>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Household {
    pub id: String,
    pub name: String,
}

/// `$1,234.56`, or `$1,235` without cents. A refund has a minus sign.
pub fn dollars(cents: i64, with_cents: bool) -> String {
    let size = cents.unsigned_abs();
    let whole = if with_cents { size / 100 } else { (size + 50) / 100 };
    let digits = whole.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    let sign = if cents < 0 && (with_cents || whole > 0) { "−" } else { "" };
    if with_cents { format!("{sign}${out}.{:02}", size % 100) } else { format!("{sign}${out}") }
}

/// "Today", "Yesterday", or "Wednesday, Dec 16": a day as Spending heads it.
pub fn day_title(date: &str, today: &str) -> String {
    let n = |d: &str| -> Option<i64> {
        // Days since a fixed one (Howard Hinnant's days_from_civil).
        let (y, m, d): (i64, i64, i64) = (d.get(..4)?.parse().ok()?, d.get(5..7)?.parse().ok()?, d.get(8..10)?.parse().ok()?);
        let y = if m <= 2 { y - 1 } else { y };
        let (era, yoe) = (y.div_euclid(400), y.rem_euclid(400));
        let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
        Some(era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468)
    };
    let (Some(a), Some(b)) = (n(date), n(today)) else { return day(date) };
    match b - a {
        0 => "Today".into(),
        1 => "Yesterday".into(),
        _ => {
            let week = ["Thursday", "Friday", "Saturday", "Sunday", "Monday", "Tuesday", "Wednesday"];
            format!("{}, {}", week[a.rem_euclid(7) as usize], day(date))
        }
    }
}

const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// "December" of `2026-12` or `2026-12-18`.
pub fn month_name(date: &str) -> &'static str {
    date.get(5..7).and_then(|m| m.parse::<usize>().ok()).and_then(|m| MONTHS.get(m.wrapping_sub(1))).copied().unwrap_or("")
}

/// "December", or "December 2025" once that's another year.
pub fn month_title(month: &str, today: &str) -> String {
    if month.get(..4) == today.get(..4) { month_name(month).into() } else { format!("{} {}", month_name(month), month.get(..4).unwrap_or("")) }
}

/// "Dec 18" of `2026-12-18`.
pub fn day(date: &str) -> String {
    let n = date.get(8..10).and_then(|d| d.parse::<u32>().ok()).unwrap_or(0);
    format!("{} {n}", month_name(date).get(..3).unwrap_or(""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_reads_as_the_web_writes_it() {
        assert_eq!(dollars(123_456, true), "$1,234.56");
        assert_eq!(dollars(-3_450, true), "−$34.50");
        assert_eq!(dollars(-3_450, false), "−$35");
        assert_eq!(dollars(100_000_000, false), "$1,000,000");
        assert_eq!(dollars(-20, false), "$0");
    }

    #[test]
    fn dates_read_short() {
        assert_eq!(day("2026-12-08"), "Dec 8");
        assert_eq!(month_name("2026-02"), "February");
        assert_eq!(month_name("nonsense"), "");
        assert_eq!(day_title("2026-12-18", "2026-12-18"), "Today");
        assert_eq!(day_title("2026-12-31", "2027-01-01"), "Yesterday");
        assert_eq!(day_title("2026-12-16", "2026-12-18"), "Wednesday, Dec 16");
        assert_eq!(day_title("2024-02-29", "2026-12-18"), "Thursday, Feb 29");
    }

    #[test]
    fn the_demo_is_what_the_server_sends() {
        let o: Vec<Overview> = serde_json::from_str(include_str!("demo/overview.json")).unwrap();
        let p: Purchases = serde_json::from_str(include_str!("demo/purchases.json")).unwrap();
        let s: Sort = serde_json::from_str(include_str!("demo/sort.json")).unwrap();
        assert!(!o.is_empty() && !p.items.is_empty() && !s.stores.is_empty());
    }
}
