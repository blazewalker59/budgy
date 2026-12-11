import { afterEach, describe, expect, it, vi } from 'vitest'
import { testDatabase } from '../../helpers/d1'
import type { DatabaseSync } from 'node:sqlite'
import { serveMcp } from '@/lib/agents/endpoint'
import { createToken } from '@/lib/agents/tokens'
import { householdDatabase } from '@/lib/households/scope'
import { LEGACY_HOUSEHOLD_ID } from '@/lib/households/membership'
import { householdMembers, households, user } from '@/lib/db/schema'

const open: Array<DatabaseSync> = []
afterEach(() => {
  for (const db of open.splice(0)) db.close()
})

describe('serveMcp', () => {
  it('logs only the kind of an unexpected failure, never its message', async () => {
    const { db, d1, sqlite } = testDatabase()
    open.push(sqlite)
    await db.insert(households).values({ id: 'a', name: 'A' })
    await db.insert(user).values({
      id: 'alice',
      name: 'Alice',
      email: 'alice@example.com',
      emailVerified: true,
    })
    await db
      .insert(householdMembers)
      .values({ householdId: 'a', memberId: 'alice', role: 'owner' })
    const { token } = await createToken(
      householdDatabase(db, 'a'),
      { id: 'alice', email: 'alice@example.com' },
      'Agent',
    )
    // A real query failing mid-request: Drizzle's error carries the SQL and
    // its bound values, which must not reach the log.
    sqlite.exec('ALTER TABLE households RENAME COLUMN time_zone TO zone')
    const log = vi.spyOn(console, 'error').mockImplementation(() => {})
    const response = await serveMcp(
      new Request('https://budgy.test/mcp', {
        method: 'POST',
        headers: { authorization: `Bearer ${token}` },
        body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'ping' }),
      }),
      { DB: d1, ALLOWED_EMAILS: 'alice@example.com' },
    )
    const logged = JSON.stringify(log.mock.calls)
    log.mockRestore()
    expect(response.status).toBe(500)
    expect(await response.text()).toBe('Internal error')
    expect(logged).toContain('Error(Error)')
    expect(logged).not.toContain('alice@example.com')
    expect(logged).not.toContain('Failed query')
  })

  it('admits a token by its Member’s current email, not the one it was made with', async () => {
    // Only the original Household still gates Members by ALLOWED_EMAILS
    // (docs/adr/0008), so that's where a stale address would matter.
    const { db, d1, sqlite } = testDatabase()
    open.push(sqlite)
    await db.insert(user).values({
      id: 'alice',
      name: 'Alice',
      email: 'alice@example.com',
      emailVerified: true,
    })
    await db.insert(householdMembers).values({
      householdId: LEGACY_HOUSEHOLD_ID,
      memberId: 'alice',
      role: 'owner',
    })
    const { token } = await createToken(
      householdDatabase(db, LEGACY_HOUSEHOLD_ID),
      { id: 'alice', email: 'alice@example.com' },
      'Agent',
    )
    const call = () =>
      serveMcp(
        new Request('https://budgy.test/mcp', {
          method: 'POST',
          headers: { authorization: `Bearer ${token}` },
          body: JSON.stringify({ jsonrpc: '2.0', method: 'ping' }),
        }),
        // The old address is still allowlisted; the new one isn't.
        { DB: d1, ALLOWED_EMAILS: 'alice@example.com' },
      )
    expect((await call()).status).not.toBe(401)
    await db.update(user).set({ email: 'alice@elsewhere.example' })
    expect((await call()).status).toBe(401)
  })
})
