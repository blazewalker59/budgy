# Budgy

Our household budget: import the finance app's transactions, see each month
against a Budget, and plan for the big known bills (car insurance twice a
year) before they land. Domain language lives in [CONTEXT.md](./CONTEXT.md);
decisions in [docs/adr](./docs/adr).

Deployed as a single Cloudflare Worker (TanStack Start + D1), the same setup
as sportsline. During rollout, Google sign-in admits allowlisted creators,
invitees and existing Members; explicit Household membership isolates each
Ledger. Creation and invitation details are in
[ADR 0008](docs/adr/0008-household-creation-and-invitations.md); migration
and the next sync slices are in [ADR 0007](docs/adr/0007-household-isolation.md).

New creators name their Household after signing in, with its time zone and
people, then land on **Setup** ([ADR 0013](docs/adr/0013-guided-setup.md)):
inviting a partner, reviewing Categories, connecting accounts, history,
categorizing spending, pay, Targets and bills, with a "Finish setup" checklist on
Overview until it's done. The invitation link is made on Setup or under
**Household** in the account menu. The partner signs in with the invited Google email and explicitly accepts. Links
expire after seven days; Budgy does not email them automatically. Owners can
revoke links, remove Members and transfer ownership. Public signup is not on:
add a friend's creator email to `ALLOWED_EMAILS`; partners need only an invite.

## Develop

```sh
bun install
bun run db:migrate:local
bun run dev                     # http://localhost:3000
```

`.dev.vars` (git-ignored) holds `BETTER_AUTH_SECRET`, `BETTER_AUTH_URL`,
`ALLOWED_EMAILS`, and optionally `ADMIN_EMAILS`, `GOOGLE_CLIENT_ID` / `GOOGLE_CLIENT_SECRET`.
Set `DEV_MEMBER_EMAIL` to skip Google locally (development builds only).

Add your own email to `ADMIN_EMAILS` in `.dev.vars` to use the demo
sandbox locally (it works with `DEV_MEMBER_EMAIL` too).

`bun run ci` runs format, lint, typecheck, the migration drift check, tests
(examples and tear properties), the tear model test and the build. Tests run
on Node 24 (`.node-version`), which `node:sqlite` needs.

## Demo sandbox

Admins (`ADMIN_EMAILS`) can replay a new family's first steps at
**/admin** (account menu → Demo sandbox), without touching any real
Household ([ADR 0015](docs/adr/0015-demo-sandbox.md)):

1. **New persona** makes a made-up person ("Sam (demo)",
   `sam-…@demo.invalid`). No one can sign in as them.
2. **Act as** makes you that persona everywhere, with a yellow banner on
   every screen. A new persona starts at "Start your Household"; then setup.
3. **Replay invite** (on an owner persona) makes a partner persona and an
   invitation from that Household, and shows the link. **Act as … and open
   the link** takes you to the join page as the partner, to accept.
4. **Reset to start** deletes an owner's Demo Household and everything in it
   (or takes a partner out of one). **Delete persona** also removes them.
5. **Exit demo** (banner) returns to your own Household; so does signing out.

The page and the banner offer sample exports (Apple Card, a checking CSV,
a savings balance history) dated up to today, and SimpleFIN's public demo
setup token. Only one Demo Household can hold that SimpleFIN connection at
a time; reset it to free it.

## Install

Budgy is a PWA, as sportsline: `public/manifest.json`, PNG icons (192,
512, maskable, Apple touch) and `public/sw.js`, registered in production
builds. Install from the account menu (Chrome, Edge, Android) or Share →
Add to Home Screen (iOS). The service worker caches nothing; the budget
is always read live.

## Agents

An MCP server at `/mcp` for AI agents (docs/adr/0004): make a token on the
Agents page (account menu), then e.g.
`claude mcp add --transport http budgy https://<host>/mcp --header "Authorization: Bearer bg_…"`.
Tools cover spending summaries, breakdowns, history, the Budget, upcoming
bills, Budget Alerts and a Daily Digest; write tokens can also add an
account's purchases, record balances, and Move or note purchases.

## Deploy

Merges to `main` deploy to production via GitHub Actions (no staging), through
the shared [`blazewalker59/ci`](https://github.com/blazewalker59/ci) workflow:
migrations, then the tested `dist/`, then a `/health` check. By hand:
`bun run ship`. Migrations alone: `bun run migrate:remote`.
Purchases come in per Account: upload its export on its Accounts sheet.
The routine update flow is **Accounts → Updates**: choose an
export, review its purchases, and confirm. This needs no known balance and keeps
an update receipt even if nothing new was added. See
[ADR 0009](docs/adr/0009-unified-account-updates.md). The Account sheet still
supports manual balances and historical backfills. Each card or bank Account
can also get an iPhone share-sheet Shortcut that sends its export straight to
`/api/updates/upload`, and SimpleFIN Bridge accounts can be linked to Budgy
Accounts, syncing posted purchases and balances every six hours. See
[ADR 0010](docs/adr/0010-shortcut-uploads-and-simplefin-connections.md). A
newly linked account brings in up to 6 months of history, and connection
problems say what to fix
([ADR 0014](docs/adr/0014-bank-history-health-and-retries.md)). The
six-hourly cron queues one sync per connection on the `budgy-sync` Cloudflare
Queue ([ADR 0012](docs/adr/0012-scheduled-sync-on-a-queue.md)); create it and
its dead-letter queue once, before the first deploy that needs them:
`wrangler queues create budgy-sync && wrangler queues create budgy-sync-dlq`.

Worker secrets (`wrangler secret put <NAME> --env production`; sign-in
refuses to run without `BETTER_AUTH_URL` and `BETTER_AUTH_SECRET`):
`BETTER_AUTH_SECRET`, `BETTER_AUTH_URL`, `GOOGLE_CLIENT_ID`,
`GOOGLE_CLIENT_SECRET`, `ALLOWED_EMAILS` (comma-separated; a secret so the
Household's addresses stay out of the repository), `ADMIN_EMAILS` (optional,
comma-separated: who may use the demo sandbox; each must also be admitted;
unset means no one), and `BANK_CONNECTION_KEY`
(32 random bytes, base64: `openssl rand -base64 32`; encrypts SimpleFIN access.
Losing it means reconnecting every bank connection). To rotate it, put the old
value in `BANK_CONNECTION_KEY_PREVIOUS` and a new one in `BANK_CONNECTION_KEY`;
each connection is resealed under the new key the next time it syncs. Once
every connection has synced (a day of crons), delete the previous key.

Every Worker response carries HSTS, a nonce-based Content-Security-Policy,
`X-Frame-Options`, `nosniff`, a Referrer-Policy and a Permissions-Policy
(`src/lib/securityHeaders.ts`). Loading a new third-party script, font or
image host means adding it there.

Rate limits: Better Auth counts sign-in attempts per client IP in D1 (the
`rate_limit` table), and the `MCP_RATE_LIMITER` / `UPLOAD_RATE_LIMITER`
Workers Rate Limiting bindings in `wrangler.jsonc` cap `/mcp` and
`/api/updates/upload` per IP and per token (no Cloudflare resource to create).
Also add these WAF rate limiting rules in the dashboard (Security → WAF →
Rate limiting rules), counting by IP:

- `starts_with(http.request.uri.path, "/api/auth/")`: 30 requests per minute,
  block for 10 minutes.
- `starts_with(http.request.uri.path, "/_serverFn/")`: 300 requests per
  minute, block for 1 minute (the app's own reads and writes).

The Google OAuth client needs `<origin>/api/auth/callback/google` as an
authorized redirect URI, for production and for `http://localhost:3000`.
