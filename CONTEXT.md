# Budgy

A household budget for two people: where the money went, against what we
planned, and what's coming. This glossary defines the domain language; it is
not a spec.

## Language

**Household**:
The people who share one Ledger. Each Household's Ledger is isolated from
every other Household (docs/adr/0007). It has a name, a time zone (when its
day and month start) and its people: Joint plus the names spending is filed
to, which needn't be Members. Any Member can change these.

**Member**:
Someone in the Household, admitted through explicit membership
(docs/adr/0007). Registration is closed to allowlisted creators and invitees
during rollout (docs/adr/0008). Every Member sees
and edits everything in their Household, never another Household's Ledger.
An owner manages membership; this is separate from an Account's spending Owner.
A person belongs to one Household. An invitation is email-bound, expires
after seven days, and is accepted explicitly; it never merges Ledgers.
_Avoid_: user, viewer

**Demo persona**:
A made-up person at `demo.invalid` an admin acts as, to go through what a
new family sees (docs/adr/0015). Nobody can sign in as one; only an admin
acting as one makes it a Member, and only of a Demo Household.
_Avoid_: test user, fake account

**Demo Household**:
A Household a Demo persona made. Only Demo personas are in it, it is
marked demo for good, and it can be reset to the start (deleted with
everything in it). Never a real family's Household.

**Ledger**:
Everything Budgy knows: Transactions, Accounts and their Balances,
Categories, Store Rules, Targets, Planned Expenses and Pay Schedules.

**Transaction**:
One purchase (or refund) on one Account, from that Account's uploaded export
or posted by an Agent. Only spending is kept: card payments, transfers,
deposits, escrow payouts and investment contributions are left out (a bank
Account's deposits are kept apart, as Money in). Its id is
a hash of the row for exports without source IDs, or a stable connector
identity when available; overlapping updates add no duplicate source IDs.
_Avoid_: expense, charge

**Starting purchase**:
A Transaction from the whole-household export Budgy started from. An
Account's own upload can replace the ones over its dates (each handing its
Move and note to the new purchase that day for that amount); any left can
be removed from Accounts.

**Update receipt**:
One committed Account update: its source, dates, added or changed purchases,
skips, review issues, and whether it succeeded, failed or needs attention.
A successful check with no new purchases still has a receipt. The latest
attempt is separate from the last success. A recent check is not proof that
the source supplied complete data through today (docs/adr/0009).

**Bank connection**:
A Household's SimpleFIN Bridge access, whose bank accounts each feed one
Account once a Member links them (docs/adr/0010). A newly linked one brings
in up to 6 months of history, where the bank allows. A connection is
ready, needs attention, needs its Bridge subscription renewed, or needs
reconnecting with a new setup token; a linked account may need a new
sign-in at its bank (in Bridge) or a retry (docs/adr/0014).

**Pay Schedule**:
A paycheck the Household counts on, entered by hand: whose, how much lands in
the bank per paycheck, how often (every week, every 2 weeks, twice a month,
every month) and one payday to count from. Money in is never used for it.

**Money in**:
Money that came into a checking or savings Account, from its sync or
uploaded export (docs/adr/0011). It is never spending by itself. Each one is
To review, Income, a Transfer between the Household's accounts, or an
Offset: some or all of it taken off one Category, as a refund Transaction
it owns. Money from people (Venmo, Zelle) starts out To review.
_Avoid_: deposit, income (for the whole list)

**Take-home pay**:
Every Pay Schedule together, per month: each paycheck times paychecks per
year, over 12, so a month with a third paycheck doesn't move it. The Budget
shows each part of spending as a share of it.
_Avoid_: salary, gross income, income

**Account**:
A card, bank, investment, retirement, 529 or other account the Household
has. Each has a **kind**, an **Owner** (Joint, a person in this Household,
or anyone else, such as a child for a 529), and optionally an institution. Purchases come
from the card and bank Accounts.

**Account label**:
A coloured chip the Household puts on Accounts to group and name them
briefly on the Accounts screen ("Addie"), apart from the Owner: Addie's
529 is labelled Addie but owned by Joint. Each label has a name, unique in
any case, and one of ten colours. A rename follows to every Account with
it; deleting one takes it off them (docs/adr/0016).
_Avoid_: tag (that's a Category's), owner

**Shown as**:
An Account's short name beside its label on the Accounts screen: "529"
for Addie 529. It needn't be unique, since the label tells them apart; the
Account's name stays what it's known by everywhere else.

**Balance**:
What an Account held (or, for a card or loan, owed) on a day, recorded by a
Member or an Agent, or uploaded as a history when the Account is added.

**Home equity**:
A property Account (a home, at its estimated value) minus the loans marked as
against it, such as the mortgage.

**Net worth**:
Every open Account's latest Balance, held minus owed. By month, each Balance
counts until a newer one replaces it.

**Store**:
Who was paid, normalized from the bank's description ("Amazon", not
"Amazon Mktpl*AB12CD").
_Avoid_: merchant, payee

**Category**:
Where spending is counted: Groceries, Kids, Subscriptions… Each has a **Tag**
and a **Group**. A rename changes it everywhere it's named. A **hidden**
Category leaves pickers and the Budget but its purchases still count; only
one nothing is filed under can be deleted.

**Categorize**:
Giving a purchase a Category. On the iPhone a tap does it for that purchase
alone, a Move; doing it for a whole Store is a Store Rule, always asked for
by itself. "Sort" is only the order of a list.
_Avoid_: sort, sorting, unsorted

**Bank category**:
The category a bank or finance app gave a purchase ("Restaurants"), kept as
it came. One with a Category's name is that Category. For the rest, a
Member can say which Category it means: its purchases still Uncategorized,
and every later import, are filed there as their import Category, so Moves
and Store Rules still win. A renamed Category's old name means the new one.

**Tag**:
How much a Category (or a Store) matters: **Need**, **Nice to have**, or
**Fluff**. "Wants" means everything that isn't a Need.

**Group**:
**Everyday** Categories are what the Budget steers; **Housing** (mortgage,
utilities, upkeep) is shown apart.

**Move**:
Putting one Transaction in a different Category than its Store's (the Best
Buy thermostat goes to Household). A Move wins over a Store Rule.

**Store Rule**:
Filing every Transaction from a Store somewhere else, past and future
(every upload too); it can also re-Tag that Store. A store-wide rule covers
the Store whatever Category its purchases came in with, and is what Moving a
purchase and choosing "Always" makes; a rule for one import Category wins
over it. Store names match in any case. Members manage them on Filing rules,
where Stores Moved to one Category again and again are suggested as rules;
a dismissed suggestion stays away for the whole Household.

**Setup**:
The steps a new Household walks through: its basics, inviting a partner,
reviewing Categories, connecting money, bringing in history,
categorizing spending, pay, Targets and bills. Each is done when the Ledger shows it
(an Account, a Pay Schedule, a Target…); a Member can skip one, or put the
"Finish setup" checklist away (docs/adr/0013).

**Note**:
A Member's few words on a Transaction, usually why it was Moved.

**Target**:
What a Category should cost in a month, from a starting month on, until a
later Target replaces it. Targets have history: changing one from October
leaves September's as it was.
_Avoid_: limit, allowance

**Budget**:
The Everyday Targets together.

**Typical month**:
A Category's average monthly spending over the last 3, 6 or 12 full months
(3 unless a Member picks otherwise), leaving out set-aside Planned Expense
payments. A Category that started inside that span is averaged over the
months since its first purchase, so a new expense isn't diluted. The fair
starting point for a Target; its trend shows the last 12 months beside it.

**Pace**:
Everyday spending adding up through a month, against the Budget's **even
pace** (the Budget spread evenly over the month's days) and against the
**usual**: what the last 6 months with spending had spent by the same day,
each stretched to this month's length. Unlike a Typical month, the usual is
for all everyday spending together and says _when_ in a month it lands.
_Avoid_: typical (for the usual)

**Planned Expense**:
A known, usually lumpy bill (car insurance twice a year, an annual renewal)
with an amount, a cadence and a due date. Less frequent than monthly, it is
**set aside**: budgeted on its due dates instead of in a monthly Target. A
monthly one has its due dates tracked but counts toward its Category's Target
(docs/adr/0002).
_Avoid_: bill (in code), recurring

**Due date**:
One occurrence of a Planned Expense. It is **paid** once a matching
Transaction is imported (same Store and at least 40% of the amount, or, with
no Store, within 10% of the amount; within three weeks of the date).

**Coming up**:
Due dates not yet paid, from a few days ago through the next weeks.
Overview groups them by the month they fall in.

**Overdue**:
A due date gone by with no payment, when nothing explains it: not a charge
still posting, an Account that's behind, or a purchase that looks like it
under another Store or Category (the bill then "looks paid").

**Set-aside**:
A set-aside Planned Expense spread over the months between due dates: what
to save each month so the bill is covered.

**Selection**:
What the Lens picks out on Spending. It is always shown inside the whole,
per Category and against the Targets, so its part of the plan is plain
("Blaze Apple Card is 93% of Groceries and uses 90% of its Target").

**Lens**:
The filters a Member is looking through: people, accounts, account types,
Stores, Categories, Tags, kinds of purchase, an amount range, dates and
text. It follows them between Overview, Spending, Plan and Accounts, each of
which uses what makes sense (docs/adr/0006). Built by tapping, or by typing
in the ⌘K palette.
_Avoid_: filter set, query

**Saved Lens**:
A Lens kept under a name ("Alex fun money"), shared by the Household and
found again in the palette.

**Gap**:
An Account in regular use with nothing near the end of a month, which usually
means the export is missing it.

**Agent**:
A Member's AI assistant using Budgy over MCP with an **API Token** the
Member made on the Agents page (docs/adr/0004). A read token sees
everything; a write token may also add an Account's purchases, record
Balances, and Move or note purchases.

**Budget Alert**:
Something worth hearing about unasked: a Category over its Target or on
pace to be, everyday spending on pace past the Budget, a Planned Expense due
within two weeks or late, a large purchase in the last week, or an Account
whose imports look out of date.

**Daily Digest**:
One day's purchases across every Account, by person, Account and Category,
with the month so far and the current Budget Alerts: what a scheduled Agent
sends each morning.
