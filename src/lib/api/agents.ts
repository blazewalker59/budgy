/**
 * A Member's tokens for Agents, from the iPhone (docs/adr/0004, 0017): only
 * ever their own, as on the web's Agents page. A phone's own token still
 * isn't taken where an Agent's is, nor the other way round.
 */
import { and, desc, eq, isNull } from 'drizzle-orm'
import { z } from 'zod'
import type { HouseholdDatabase } from '@/lib/households/scope'
import { createToken } from '@/lib/agents/tokens'
import { apiTokens } from '@/lib/db/schema'
import { inHousehold } from '@/lib/households/scope'

const DAILY = `Every morning: if you have an account’s new posted purchases, add them to Budgy with add_transactions (commit true), leaving out payments and transfers. Then call get_daily_digest for yesterday and send me a short summary: what we spent by person and account, anything unusual, and every Budget Alert, most urgent first. Do not invent or assume bank access; mention any account whose source data looks out of date.`

const mine = (scope: HouseholdDatabase, memberId: string) =>
  and(inHousehold(scope, apiTokens), eq(apiTokens.memberId, memberId))

export async function agentsView(
  scope: HouseholdDatabase,
  memberId: string,
  origin: string,
) {
  const tokens = await scope
    .select({
      id: apiTokens.id,
      name: apiTokens.name,
      starts: apiTokens.prefix,
      scopes: apiTokens.scopes,
      used: apiTokens.lastUsedAt,
    })
    .from(apiTokens)
    .where(and(mine(scope, memberId), isNull(apiTokens.revokedAt)))
    .orderBy(desc(apiTokens.createdAt))
  return {
    url: `${origin}/mcp`,
    /** What to ask an Agent to do each morning. */
    daily: DAILY,
    tokens: tokens.map(({ scopes, ...t }) => ({
      ...t,
      edits: scopes.includes('write'),
    })),
  }
}
export type AgentsView = Awaited<ReturnType<typeof agentsView>>

export const agentInput = z.object({
  name: z.string().trim().min(1).max(60),
  edits: z.boolean(),
})

/** The token is in this answer and nowhere else. */
export async function makeAgent(
  scope: HouseholdDatabase,
  member: { id: string; email: string },
  { name, edits }: z.infer<typeof agentInput>,
) {
  const scopes = edits ? (['read', 'write'] as const) : (['read'] as const)
  const { token } = await createToken(scope, member, name, [...scopes])
  return { token }
}

export async function dropAgent(
  scope: HouseholdDatabase,
  memberId: string,
  id: string,
) {
  await scope
    .update(apiTokens)
    .set({ revokedAt: new Date().toISOString() })
    .where(and(mine(scope, memberId), eq(apiTokens.id, id)))
}
