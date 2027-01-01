# 17. The iPhone app's API, sign-in and shared edits

## Status

Accepted and live.

## Context

Budgy is getting a native iPhone app. Two people in one Household will each
use it on their own phone, beside the web. It needs the same figures as the
web, its own sign-in, and a way for two people's edits not to overwrite each
other unseen. Until now the last save won, silently.

## Decision

- **`/api/v1` answers with finished views** (`src/lib/api/views.ts`), made
  from the same Ledger and model code as the web's screens. The phone adds
  nothing up. Money is whole cents; "today" is the Household's.
- **Changes share the web's functions.** `moveTransaction`,
  `noteTransaction`, `saveStoreRule`, `saveTarget` and `savePlannedExpense`
  serve both; the web's server functions are thin wrappers.
- **An edit says what the person saw** (`was`). If something else is there
  now, nothing is saved: the phone gets a 409 with what's there, the web its
  usual failed-save message and a fresh Ledger. If it already holds what they
  asked for, that's a success, so a retry after a lost answer is safe. On the
  web this covers Moves, notes, Targets and Planned Expenses, and those edits
  are sent one at a time. Agents' edits carry no `was` and save as before.
- **A change number per Household** (`household_revs`) is kept by database
  triggers on every Ledger table, so no writer can forget it: the web, a
  phone, an Agent, a Shortcut, a bank sync. With the Household's day it's the
  ETag of every read. An open phone asks `GET changes` every few seconds and
  reads again only when it's new. Each Ledger row written costs one more row
  write. The tag also holds a number (`VIEWS`) raised whenever a read is added
  or grows: without it a phone that has the newest tag never asks for what's
  new, and goes on without it.
- **Phone tokens** (`device_tokens`) name a person, not a Household.
  Admission and membership are checked on each request, as for a browser.
  `/mcp` and the Shortcut upload refuse them, and `/api/v1` refuses theirs.
  Only a hash is kept. A person has at most five; the web's Household page
  lists them and signs one out.
- **Sign-in** is the web's Google sign-in, in the system's sheet, with PKCE
  and a one-use code (`src/lib/native/connect.ts`), as Sportsline does it.
  No new Google client. `/.well-known/apple-app-site-association` names the
  app that may be returned to (`IOS_APP_IDS`), and opens `/join/…` in the
  app where it's installed. Without the app an invitation is the web's page.
- **"Always" keeps the Move it began with** where the Store also has a rule
  for one import Category. Clearing it sent the purchase back.

- **The Household's own page** is read fresh, without an ETag: who's in it
  isn't the Ledger's, so the change number says nothing of it. Any Member may
  change its name, time zone and people, as on the web (0013), and is told if
  someone else just did.
- **Who's in the Household** changes from a phone through the same functions
  as the web, so the same people may do it: the owner invites, removes and
  hands over; an invitation is taken once, within its week, by the verified
  Google address it names, and only by someone in no Household (0008). The
  link is in the answer that makes it and nowhere else.

- **Bank connections** (`src/lib/api/banks.ts`) go through the web's own
  functions, for any Member, as on the web. A phone never gets the
  credential or a setup token back. What feeds an Account changes in one
  batch and only from what the person saw, so a switch that fails keeps the
  old link and its history.

## Undoing it

Everything is additive: two tables and the triggers, no column changed. The
earlier Worker runs unchanged on the migrated database, so rolling back is
redeploying it. To remove the rest: drop the triggers named `*_rev*`, then
`household_revs` and `device_tokens`.
