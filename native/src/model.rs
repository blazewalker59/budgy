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

impl Tag {
    pub const ALL: [Tag; 3] = [Tag::Need, Tag::Nice, Tag::Fluff];

    pub fn word(self) -> &'static str {
        match self {
            Tag::Need => "Need",
            Tag::Nice => "Nice to have",
            Tag::Fluff => "Fluff",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    #[serde(default)]
    pub person: Option<String>,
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
    pub rings: Rings,
    pub flow: Flow,
    /// Days pay lands in the month.
    pub paydays: Vec<String>,
    /// Bills due in the month, paid or not.
    pub due: Vec<MonthDue>,
}

/// The Stores behind a Category, over the Plan's months.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CategoryStores {
    pub months: u32,
    /// Purchases moved there one at a time, which aren't in `stores`.
    pub moved: u32,
    pub stores: Vec<StoreIn>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StoreIn {
    pub store: String,
    /// What the bank calls its purchases.
    pub source: String,
    pub amount: i64,
    pub purchases: u32,
    /// Where its own rule puts it, if it has one.
    pub rule: Option<String>,
    pub tag: Option<Tag>,
}

/// What Spending's charts are over.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Period {
    #[serde(rename = "month")]
    Month,
    #[default]
    #[serde(rename = "3")]
    Three,
    #[serde(rename = "6")]
    Six,
    #[serde(rename = "12")]
    Twelve,
}

impl Period {
    pub const ALL: [(Period, &'static str, &'static str); 4] = [(Period::Month, "Month", "month"), (Period::Three, "3 mo", "3"), (Period::Six, "6 mo", "6"), (Period::Twelve, "12 mo", "12")];

    /// As the server has it.
    pub fn id(self) -> &'static str {
        Period::ALL[self as usize].2
    }
}

/// Spending through a filter, a month on average, against everyone's and the Targets.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spend {
    pub months: Vec<String>,
    /// Every month there is to choose.
    pub every: Vec<String>,
    /// A filter is on: `selected` is its part of the `total`.
    pub selecting: bool,
    pub totals: Shares,
    /// Purchases in all of the period.
    pub count: u32,
    /// How many there are at other times, when there's none in it.
    pub elsewhere: u32,
    pub categories: Vec<CategoryShare>,
    pub sources: Vec<SourceShare>,
    /// Over all of the period, not a month.
    pub stores: Vec<StoreCount>,
    pub trend: Vec<MonthShare>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shares {
    pub total: i64,
    pub selected: i64,
    pub target: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CategoryShare {
    pub name: String,
    pub tag: Tag,
    pub total: i64,
    pub selected: i64,
    pub target: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SourceShare {
    pub account: String,
    pub amount: i64,
    pub selected: bool,
    /// What of it the filter finds; None from a server that doesn't say yet.
    #[serde(default)]
    pub part: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StoreCount {
    pub store: String,
    pub amount: i64,
    pub purchases: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MonthShare {
    pub month: String,
    pub total: i64,
    pub selected: i64,
}

/// Where it went, as two rings: Tags outside, their Categories inside.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rings {
    pub total: i64,
    pub tags: Vec<RingTag>,
    pub slices: Vec<RingSlice>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RingTag {
    pub tag: Tag,
    pub value: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RingSlice {
    pub name: String,
    pub tag: Tag,
    pub value: i64,
    /// The web's, "#2f7fc1".
    pub color: String,
    /// The Categories in it: itself, or the small ones together.
    pub holds: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Flow {
    pub nodes: Vec<FlowNode>,
    pub links: Vec<FlowLink>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FlowNode {
    pub id: String,
    pub column: usize,
    pub value: i64,
    pub label: String,
    pub kind: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FlowLink {
    pub from: String,
    pub to: String,
    pub value: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MonthDue {
    pub plan: String,
    pub name: String,
    pub category: String,
    pub due: String,
    pub amount: i64,
    pub paid: Option<DuePaid>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DuePaid {
    pub amount: i64,
    pub date: String,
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
    /// What most of the months before had spent by each day.
    pub low: Option<Vec<f64>>,
    pub high: Option<Vec<f64>>,
    /// How many months that's from.
    pub months: u32,
    pub target: i64,
    /// Over the Budget's even pace, or under it, by today.
    pub over_pace: i64,
    /// Each day's step of shade, 0 to 5.
    pub levels: Vec<u8>,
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
    /// What it's made of, biggest first.
    pub stores: Vec<CategoryStore>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CategoryStore {
    pub store: String,
    pub amount: i64,
    /// Its purchases.
    pub ids: Vec<String>,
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
    pub lines: Vec<MonthBill>,
}

/// A bill or Housing in the month: `status` is "paid", "due", or "usual" when it only usually posts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MonthBill {
    pub name: String,
    pub amount: i64,
    pub date: Option<String>,
    pub status: String,
    /// Paid so far, with about this much more usually still to come.
    #[serde(default)]
    pub more: Option<DuePaid>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pay {
    pub amount: i64,
    pub left: i64,
    pub next: Option<String>,
    #[serde(default)]
    pub paychecks: u32,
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

/// Plan: the Budget, its Categories, the bills and the pay.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub today: String,
    pub month: String,
    /// The months each Category's figures are for, oldest first; the last is the one before this.
    pub months: Vec<String>,
    /// What the less than monthly bills take a month.
    pub set_aside: i64,
    /// Every Everyday Target together.
    pub targets: i64,
    pub spans: Vec<Span>,
    pub categories: Vec<PlanCategory>,
    pub bills: Vec<BillLine>,
    /// Bills by how often they're paid; None from a copy kept before there was such a thing.
    #[serde(default)]
    pub by_cadence: Option<BillGroups>,
    /// Every due date of a year, and any of last month's that's still open.
    #[serde(default)]
    pub by_month: Vec<BillMonth>,
    pub forecast: Vec<Ahead>,
    pub suggestions: Vec<BillIdea>,
    pub pay: Pays,
}

/// The Budget against a typical month, averaged over this many.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Span {
    pub months: u32,
    pub typical: i64,
    pub spends: Split,
    pub budget: Split,
    pub mix: Vec<Slice>,
    /// Months that may read low: an Account's purchases stop early.
    pub low: Vec<String>,
}

/// What of take-home pay goes where.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Split {
    pub parts: Vec<Part>,
    pub spent: i64,
    pub left: i64,
    pub spent_share: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub part: String,
    pub amount: i64,
    pub share: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Slice {
    pub name: String,
    pub typical: i64,
    pub target: i64,
    pub typical_share: f32,
    pub target_share: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlanCategory {
    pub name: String,
    pub tag: Tag,
    pub housing: bool,
    pub hidden: bool,
    pub target: Option<i64>,
    /// For each of the Plan's spans.
    pub typical: Vec<i64>,
    /// Each month's, without the bills kept out of Targets, then with them.
    pub everyday: Vec<i64>,
    pub all: Vec<i64>,
    pub targets: Vec<TargetFrom>,
    /// Nothing names it, so it can be deleted.
    pub unused: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetFrom {
    pub starts_month: String,
    pub amount: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Cadence {
    Once,
    Monthly,
    Quarterly,
    Semiannual,
    Annual,
}

impl Cadence {
    pub const ALL: [Cadence; 5] = [Cadence::Monthly, Cadence::Quarterly, Cadence::Semiannual, Cadence::Annual, Cadence::Once];

    pub fn words(self) -> &'static str {
        match self {
            Cadence::Once => "Once",
            Cadence::Monthly => "Every month",
            Cadence::Quarterly => "Every 3 months",
            Cadence::Semiannual => "Twice a year",
            Cadence::Annual => "Once a year",
        }
    }

    /// Over its group.
    pub fn group(self) -> &'static str {
        match self {
            Cadence::Once => "One-off",
            Cadence::Monthly => "Monthly",
            Cadence::Quarterly => "Every 3 months",
            Cadence::Semiannual => "Twice a year",
            Cadence::Annual => "Yearly",
        }
    }

    pub fn months(self) -> i64 {
        match self {
            Cadence::Once => 0,
            Cadence::Monthly => 1,
            Cadence::Quarterly => 3,
            Cadence::Semiannual => 6,
            Cadence::Annual => 12,
        }
    }
}

/// A bill that's planned for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bill {
    pub id: String,
    pub name: String,
    pub category: String,
    /// Who it's paid to; None: whichever purchase is that much.
    pub store: Option<String>,
    pub amount: i64,
    pub cadence: Cadence,
    /// Any day it's due.
    pub anchor: String,
    pub active: bool,
}

impl Bill {
    pub fn new(today: &str) -> Bill {
        Bill { id: String::new(), name: String::new(), category: "Insurance".into(), store: None, amount: 0, cadence: Cadence::Monthly, anchor: today.into(), active: true }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Late,
    Soon,
    Later,
    Paused,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BillLine {
    pub plan: Bill,
    pub status: Status,
    pub next: Option<String>,
    pub more: u32,
    /// Its share of a month, kept out of Targets.
    pub monthly: i64,
    pub in_target: bool,
    /// When it's paid, as suits how often: "21st", "Feb 5 · Aug 5".
    #[serde(default)]
    pub when: String,
    /// Past due with no payment: why, as far as can be told.
    #[serde(default)]
    pub unpaid: Option<Unpaid>,
    pub paid: Vec<Due>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "why", rename_all = "lowercase")]
pub enum Unpaid {
    /// A charge can take a few days.
    Posting,
    /// What usually pays it has nothing since before it was due.
    Behind { account: String, last: String },
    /// This looks like it, under another name or Category.
    Maybe { charge: Payment },
    Late,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Payment {
    pub id: String,
    pub date: String,
    pub store: String,
    pub category: String,
    pub amount: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BillGroups {
    /// Every bill that repeats, a month and a year.
    pub monthly: i64,
    pub yearly: i64,
    pub groups: Vec<BillGroup>,
    /// One-offs over with, the latest first: in no group and no total. None from a server that doesn't say.
    #[serde(default)]
    pub done: Option<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BillGroup {
    pub cadence: Cadence,
    /// Each time they're all paid, and what that is a month.
    pub total: i64,
    pub monthly: i64,
    /// Their ids, in the order of the month or the year.
    pub plans: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BillMonth {
    pub month: String,
    /// Of bills paid every month, and of the rest.
    pub monthly: i64,
    pub rest: i64,
    pub bills: Vec<DueDate>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DueDate {
    pub plan: String,
    pub due: String,
    pub amount: i64,
    pub paid: Option<String>,
}

/// A day a bill was due, and the payment if there was one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Due {
    pub due: String,
    pub amount: Option<i64>,
    pub date: Option<String>,
    pub waiting: bool,
}

/// A month to come.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ahead {
    pub month: String,
    pub everyday: i64,
    pub housing: i64,
    pub planned: i64,
    pub bills: Vec<AheadBill>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AheadBill {
    pub name: String,
    pub due: String,
    pub amount: i64,
    pub paid: bool,
}

/// Charges that look like a bill.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BillIdea {
    pub store: String,
    pub category: String,
    pub cadence: Cadence,
    pub amount: i64,
    pub next_due: String,
    /// The last few it's known by.
    #[serde(default)]
    pub charges: Vec<Charge>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Charge {
    pub date: String,
    pub amount: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pays {
    pub monthly: i64,
    pub schedules: Vec<PayLine>,
    pub months: Vec<PayMonth>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PayLine {
    pub schedule: PaySchedule,
    pub monthly: i64,
    pub next: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PayMonth {
    pub month: String,
    pub received: i64,
    pub spent: i64,
    pub left: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PayCadence {
    Weekly,
    Biweekly,
    Semimonthly,
    Monthly,
}

impl PayCadence {
    pub const ALL: [PayCadence; 4] = [PayCadence::Biweekly, PayCadence::Semimonthly, PayCadence::Weekly, PayCadence::Monthly];

    pub fn words(self) -> &'static str {
        match self {
            PayCadence::Weekly => "Every week",
            PayCadence::Biweekly => "Every 2 weeks",
            PayCadence::Semimonthly => "Twice a month",
            PayCadence::Monthly => "Every month",
        }
    }

    pub fn a_year(self) -> i64 {
        match self {
            PayCadence::Weekly => 52,
            PayCadence::Biweekly => 26,
            PayCadence::Semimonthly => 24,
            PayCadence::Monthly => 12,
        }
    }
}

/// A paycheck the Household counts on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaySchedule {
    pub id: String,
    pub name: String,
    pub amount: i64,
    pub cadence: PayCadence,
    /// Any one payday.
    pub anchor: String,
    /// Twice a month only: the other day, 31 for the last.
    pub second_day: Option<u32>,
}

/// Accounts: what each holds or owes, net worth over time, and Money in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Accounts {
    pub today: String,
    pub worth: Worth,
    pub baseline: Option<Baseline>,
    pub time: Time,
    pub groups: Vec<Group>,
    pub closed: Vec<String>,
    pub accounts: Vec<Account>,
    pub owners: Vec<String>,
    pub labels: Vec<Label>,
    pub money_in: MoneyIn,
    /// One purchase that looks to be here twice; None from a copy kept before there was such a thing.
    #[serde(default)]
    pub duplicates: Option<Vec<Twin>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Twin {
    pub key: String,
    pub account: String,
    pub amount: i64,
    pub stays: Copy,
    pub goes: Copy,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Copy {
    pub id: String,
    pub date: String,
    pub store: String,
    pub category: String,
    /// `bank`, `upload` or `starting`.
    pub from: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Worth {
    pub assets: i64,
    pub debts: i64,
    pub net: i64,
}

/// The day net worth is counted from; `auto` when nobody chose it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Baseline {
    pub date: String,
    pub auto: bool,
    pub change: i64,
    pub late: Vec<String>,
}

/// From the baseline to today.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Time {
    pub dates: Vec<String>,
    pub net: Vec<i64>,
    pub assets: Vec<i64>,
    pub debts: Vec<i64>,
    /// Each kind of Account toward net worth, and its Accounts.
    #[serde(default)]
    pub groups: Vec<KindLine>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KindLine {
    pub title: String,
    pub debt: bool,
    pub values: Vec<i64>,
    pub accounts: Vec<AccountLine>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AccountLine {
    pub name: String,
    pub values: Vec<i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub title: String,
    pub debt: bool,
    pub total: i64,
    /// Homes: what's left after their loans.
    pub equity: Option<i64>,
    pub accounts: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Checking,
    Savings,
    Credit,
    Brokerage,
    Retirement,
    Education,
    Loan,
    Property,
    #[serde(other)]
    Other,
}

impl Kind {
    pub const ALL: [Kind; 9] = [Kind::Checking, Kind::Savings, Kind::Credit, Kind::Brokerage, Kind::Retirement, Kind::Education, Kind::Property, Kind::Loan, Kind::Other];

    pub fn words(self) -> &'static str {
        match self {
            Kind::Checking => "Checking",
            Kind::Savings => "Savings",
            Kind::Credit => "Credit card",
            Kind::Brokerage => "Investments",
            Kind::Retirement => "Retirement",
            Kind::Education => "Education (529)",
            Kind::Loan => "Loan",
            Kind::Property => "Home & property",
            Kind::Other => "Other",
        }
    }

    /// The group it stands in.
    pub fn group(self) -> &'static str {
        match self {
            Kind::Checking | Kind::Savings => "Cash",
            Kind::Credit => "Credit cards",
            Kind::Brokerage => "Investments",
            Kind::Retirement => "Retirement",
            Kind::Education => "Education",
            Kind::Property => "Home & property",
            Kind::Loan => "Loans",
            Kind::Other => "Other",
        }
    }

    /// What's in it is owed, not held.
    pub fn debt(self) -> bool {
        matches!(self, Kind::Credit | Kind::Loan)
    }
}

/// What a person can change about an Account; its name is for good.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fields {
    pub owner: String,
    pub kind: Kind,
    pub institution: Option<String>,
    pub closed: bool,
    /// A loan's home.
    pub secured_by: Option<String>,
    pub label: Option<String>,
    /// "Shown as", beside its label.
    pub display_name: Option<String>,
}

impl Fields {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Fields {
        Fields { owner: "Joint".into(), kind: Kind::Checking, institution: None, closed: false, secured_by: None, label: None, display_name: None }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub name: String,
    #[serde(flatten)]
    pub is: Fields,
    pub balance: Option<i64>,
    pub as_of: Option<String>,
    pub stale: bool,
    pub equity: Option<Equity>,
    pub purchases: u32,
    pub last_purchase: Option<String>,
    /// From the first bulk import, before its own updates.
    #[serde(default)]
    pub starting: u32,
    /// Each month's last Balance, oldest first.
    pub months: Vec<Point>,
    /// The newest Balances, newest first.
    pub balances: Vec<Balance>,
}

impl Account {
    pub fn shown(&self) -> &str {
        self.is.display_name.as_deref().unwrap_or(&self.name)
    }

    pub fn on(&self, date: &str) -> Option<i64> {
        self.balances.iter().find(|b| b.date == date).map(|b| b.amount)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Equity {
    pub owed: i64,
    pub left: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub month: String,
    pub value: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Balance {
    pub date: String,
    pub amount: i64,
}

/// A coloured name for a few Accounts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Label {
    pub name: String,
    pub color: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoneyIn {
    pub to_review: u32,
    /// Newest first.
    pub months: Vec<MoneyMonth>,
    pub items: Vec<Money>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoneyMonth {
    pub month: String,
    pub income: i64,
    pub offsets: i64,
    pub transfers: i64,
    pub to_review: i64,
    pub total: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Use {
    Income,
    Transfer,
    /// It pays the Household back: it comes off a Category.
    Offset,
    #[serde(other)]
    Review,
}

/// What a Member said one Money in is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Filing {
    #[serde(rename = "use")]
    pub is: Use,
    pub category: Option<String>,
    pub offset: Option<i64>,
    pub note: Option<String>,
}

/// Money that came into a bank Account.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Money {
    pub id: String,
    pub account: String,
    pub date: String,
    pub month: String,
    pub description: String,
    pub store: String,
    pub amount: i64,
    #[serde(flatten)]
    pub filing: Filing,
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
    #[serde(default)]
    pub lenses: Option<Vec<crate::lens::Saved>>,
    /// After a change to it.
    #[serde(default)]
    pub plan: Option<Plan>,
    #[serde(default)]
    pub accounts: Option<Accounts>,
    /// What the Household's reads are at now.
    pub tag: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Me {
    pub name: String,
    pub email: String,
    pub household: Option<Household>,
    /// The server takes an invitation from a phone.
    #[serde(default)]
    pub joins: bool,
    /// This person may start one from here.
    #[serde(default)]
    pub starts: bool,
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

/// Days since January 1, 1970, a Thursday (Howard Hinnant's days_from_civil).
pub fn serial(d: &str) -> Option<i64> {
    let (y, m, d): (i64, i64, i64) = (d.get(..4)?.parse().ok()?, d.get(5..7)?.parse().ok()?, d.get(8..10)?.parse().ok()?);
    let y = if m <= 2 { y - 1 } else { y };
    let (era, yoe) = (y.div_euclid(400), y.rem_euclid(400));
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    Some(era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468)
}

/// The day with that number.
pub fn day_of(n: i64) -> String {
    let z = n + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{m:02}-{:02}", yoe + era * 400 + i64::from(m <= 2), doy - (153 * mp + 2) / 5 + 1)
}

/// `2026-12` moved by `n` months.
pub fn next_month(month: &str, n: i64) -> String {
    let at = |a: std::ops::Range<usize>| month.get(a).and_then(|x| x.parse::<i64>().ok()).unwrap_or(1);
    let m = at(0..4) * 12 + at(5..7) - 1 + n;
    format!("{:04}-{:02}", m.div_euclid(12), m.rem_euclid(12) + 1)
}

/// A month's first weekday (0 is Sunday) and how many days it has.
pub fn month_shape(month: &str) -> (usize, u32) {
    let first = |m: &str| serial(&format!("{m}-01")).unwrap_or(0);
    let a = first(month);
    ((a + 4).rem_euclid(7) as usize, (first(&next_month(month, 1)) - a) as u32)
}

/// "in 12 days", "today", "3 days ago".
pub fn away(date: &str, today: &str) -> String {
    match serial(date).zip(serial(today)).map_or(0, |(a, b)| a - b) {
        0 => "today".into(),
        1 => "tomorrow".into(),
        -1 => "yesterday".into(),
        n if n < 0 => format!("{} days ago", -n),
        n if n < 60 => format!("in {n} days"),
        n => format!("in {} months", (n + 15) / 30),
    }
}

/// Cents of what someone typed: `1,250`, `$42.5`, and `42,50` from a keypad with a comma.
pub fn parse_dollars(typed: &str) -> Option<i64> {
    parse_money(typed, 100_000_000)
}

/// A balance can be a house, or below zero.
/// Whether a balance is typed.
pub fn is_balance(typed: &str) -> bool {
    parse_balance(typed).is_some()
}

pub fn parse_balance(typed: &str) -> Option<i64> {
    let t = typed.trim();
    match t.strip_prefix(['-', '−']) {
        Some(rest) => parse_money(rest, 10_000_000_000).map(|x| -x),
        None => parse_money(t, 10_000_000_000),
    }
}

fn parse_money(typed: &str, most: i64) -> Option<i64> {
    let t: String = typed.chars().filter(|c| !c.is_whitespace() && *c != '$').collect();
    let comma = !t.contains('.') && t.matches(',').count() == 1 && t.split(',').nth(1).is_some_and(|c| c.len() < 3);
    let t = if comma { t.replace(',', ".") } else { t.replace(',', "") };
    let (whole, part) = t.split_once('.').unwrap_or((&t, ""));
    let digits = |x: &str| x.chars().all(|c| c.is_ascii_digit());
    if (whole.is_empty() && part.is_empty()) || !digits(whole) || !digits(part) || part.len() > 2 || whole.len() > 9 {
        return None;
    }
    let cents: i64 = format!("{part:0<2}").parse().ok()?;
    let all = whole.parse::<i64>().unwrap_or(0) * 100 + cents;
    (all <= most).then_some(all)
}

/// "Today", "Yesterday", or "Wednesday, Dec 16": a day as Spending heads it.
pub fn day_title(date: &str, today: &str) -> String {
    let (Some(a), Some(b)) = (serial(date), serial(today)) else { return day_named(date) };
    match b - a {
        0 => "Today".into(),
        1 => "Yesterday".into(),
        _ => {
            let week = ["Thursday", "Friday", "Saturday", "Sunday", "Monday", "Tuesday", "Wednesday"];
            format!("{}, {}", week[a.rem_euclid(7) as usize], day(date, today))
        }
    }
}

const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// "December" of `2026-12` or `2026-12-18`.
pub fn month_name(date: &str) -> &'static str {
    date.get(5..7).and_then(|m| m.parse::<usize>().ok()).and_then(|m| MONTHS.get(m.wrapping_sub(1))).copied().unwrap_or("")
}

/// Whether a date, or a month, reads right without its year: it's within 11 months of today. In January, December is
/// last month.
pub fn near(date: &str, today: &str) -> bool {
    let now = today.get(..7).unwrap_or("");
    let on: u32 = today.get(8..10).and_then(|d| d.parse().ok()).unwrap_or(1);
    let edge = |n: i64| {
        let m = next_month(now, n);
        if date.len() > 7 { format!("{m}-{:02}", on.min(month_shape(&m).1)) } else { m }
    };
    (edge(-11).as_str()..=edge(11).as_str()).contains(&date)
}

/// "December", or "December 2025" where that could be another.
pub fn month_title(month: &str, today: &str) -> String {
    if near(month, today) { month_name(month).into() } else { format!("{} {}", month_name(month), month.get(..4).unwrap_or("")) }
}

/// "Dec 18", or "Dec 18 ’25" where that could be another: how every date in the app is written.
pub fn day(date: &str, today: &str) -> String {
    if near(date, today) { day_named(date) } else { format!("{} ’{}", day_named(date), date.get(2..4).unwrap_or("")) }
}

/// "Sat".
pub fn weekday(date: &str) -> &'static str {
    ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"][serial(date).unwrap_or(0).rem_euclid(7) as usize]
}

impl BillLine {
    /// When it's paid, as its list says it.
    pub fn said(&self, today: &str) -> String {
        if self.plan.cadence == Cadence::Once { day(&self.plan.anchor, today) } else { self.when.clone() }
    }

    /// A one-off over with: its day has gone by, and it was paid or someone said it's done, which keeps it as paused.
    pub fn done(&self, today: &str) -> bool {
        self.plan.cadence == Cadence::Once && self.plan.anchor.as_str() < today && (!self.plan.active || self.paid.iter().any(|x| x.date.is_some()))
    }

    /// A one-off whose day has gone by, and whether it was paid: it isn't still to come.
    pub fn over(&self, today: &str) -> Option<bool> {
        (self.plan.cadence == Cadence::Once && self.plan.active && self.plan.anchor.as_str() < today).then(|| self.paid.iter().any(|x| x.date.is_some()))
    }
}

/// "Dec 18" of `2026-12-18`, where the month it's in is on screen already.
pub fn day_named(date: &str) -> String {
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
        assert_eq!(day_named("2026-12-08"), "Dec 8");
        assert_eq!(month_name("2026-02"), "February");
        assert_eq!(month_name("nonsense"), "");
        assert_eq!(day_title("2026-12-18", "2026-12-18"), "Today");
        assert_eq!(day_title("2026-12-31", "2027-01-01"), "Yesterday");
        assert_eq!(day_title("2026-12-16", "2026-12-18"), "Wednesday, Dec 16");
        assert_eq!(day_title("2024-02-29", "2026-12-18"), "Thursday, Feb 29 ’24");
    }

    #[test]
    fn a_year_is_said_only_where_it_could_be_another() {
        let days = |today: &str, all: &[&str]| all.iter().map(|d| day(d, today)).collect::<Vec<_>>().join(", ");
        assert_eq!(days("2027-01-01", &["2026-12-31", "2026-12-30", "2026-02-01", "2026-01-31", "2025-12-30", "2027-12-01", "2027-12-02"]), "Dec 31, Dec 30, Feb 1, Jan 31 ’26, Dec 30 ’25, Dec 1, Dec 2 ’27");
        assert_eq!(days("2027-01-31", &["2026-12-31", "2026-02-28", "2026-03-01", "2025-12-31"]), "Dec 31, Feb 28, Mar 1, Dec 31 ’25");
        assert_eq!(days("2028-02-29", &["2027-12-31", "2027-03-29", "2027-03-28", "2027-02-28"]), "Dec 31, Mar 29, Mar 28 ’27, Feb 28 ’27");
        assert_eq!(days("2026-12-31", &["2026-12-30", "2026-02-01", "2026-01-31", "2026-01-30", "2027-01-15"]), "Dec 30, Feb 1, Jan 31, Jan 30 ’26, Jan 15");
        assert_eq!(["2026-12", "2026-02", "2026-01", "2025-12", "2027-12"].map(|m| month_title(m, "2027-01-01")), ["December", "February", "January 2026", "December 2025", "December"]);
    }

    #[test]
    fn months_turn_and_typed_money_is_read() {
        assert_eq!((next_month("2026-12", 1), next_month("2026-01", -1)), ("2027-01".into(), "2025-12".into()));
        assert_eq!((month_shape("2026-12"), month_shape("2028-02")), ((2, 31), (2, 29)));
        let cents = ["1,250", "$42.5", "42,50", ".5", "0", "1,234.56", "1,2"].map(parse_dollars);
        assert_eq!(cents, [Some(125_000), Some(4250), Some(4250), Some(50), Some(0), Some(123_456), Some(120)]);
        assert_eq!(["418,000", "-12.5", "1,250,000", "−3", "100000001"].map(parse_balance), [Some(41_800_000), Some(-1250), Some(125_000_000), Some(-300), None]);
        assert_eq!(["", ".", "abc", "-5", "1.234", "99999999"].map(parse_dollars), [None; 6]);
        assert_eq!((away("2027-01-01", "2026-12-31"), away("2026-12-01", "2026-12-04")), ("tomorrow".into(), "3 days ago".into()));
    }

    #[test]
    fn the_demo_is_what_the_server_sends() {
        let o: Vec<Overview> = serde_json::from_str(include_str!("demo/overview.json")).unwrap();
        let p: Purchases = serde_json::from_str(include_str!("demo/purchases.json")).unwrap();
        let s: Sort = serde_json::from_str(include_str!("demo/sort.json")).unwrap();
        assert!(!o.is_empty() && !p.items.is_empty() && !s.stores.is_empty());
    }
}
