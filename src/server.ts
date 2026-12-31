/// <reference types="@cloudflare/workers-types" />
/**
 * Custom Cloudflare Worker entry (same shape as sportsline).
 *
 * Serves Better Auth (`/api/auth/*`), the health check and the MCP server
 * for Agents (`/mcp`, docs/adr/0004) directly, and consumes the SimpleFIN
 * sync queue (docs/adr/0012);
 * everything else falls through to TanStack Start inside a per-request
 * context carrying the env.
 */

import {
  createStartHandler,
  defaultStreamHandler,
} from '@tanstack/react-start/server'
import type { CloudflareEnv } from '@/lib/db'
import { getAuth } from '@/lib/auth/server'
import { canonicalRedirect } from '@/lib/canonical'
import { newNonce, withSecurityHeaders } from '@/lib/securityHeaders'
import { serverRequestContext } from '@/lib/db'
import { MCP_PATH, serveMcp } from '@/lib/agents/endpoint'
import { serveUpload } from '@/lib/updates/uploadEndpoint'
import { API_PREFIX, serveApiV1 } from '@/lib/api/v1'
import { CONNECT_PATH, serveNativeConnect } from '@/lib/native/connect'
import {
  APPLE_APP_SITE_PATH,
  serveAppleAppSite,
} from '@/lib/native/appleAppSite'
import { consumeSyncBatch, enqueueSyncs } from '@/lib/updates/syncQueue'
import { bankKeys } from '@/lib/updates/crypto'
import { UPLOAD_PATH } from '@/lib/updates/exports'

const startFetch = createStartHandler(defaultStreamHandler) as (
  request: Request,
  options: { context: { nonce: string } },
) => Promise<Response>

/** Everything the Worker serves, before its security headers. */
async function route(
  request: Request,
  env: CloudflareEnv,
  nonce: string,
): Promise<Response> {
  const url = new URL(request.url)

  // One canonical address (one sign-in): other hosts permanently redirect
  // to the same path on CANONICAL_HOST, when one is set.
  const redirect = canonicalRedirect(url, request.method, env.CANONICAL_HOST)
  if (redirect) return redirect

  if (url.pathname === '/health') {
    try {
      await env.DB.prepare('SELECT 1').first()
      return Response.json({
        ok: true,
        version: __BUDGY_VERSION__ || undefined,
      })
    } catch {
      return Response.json({ ok: false }, { status: 503 })
    }
  }

  // Agents sign in with an API token, not a session (docs/adr/0004).
  if (url.pathname === MCP_PATH) return serveMcp(request, env)
  if (url.pathname === UPLOAD_PATH) return serveUpload(request, env)

  // The iPhone app: its API, its sign-in, and Apple's proof that it's ours
  // (docs/adr/0017).
  if (url.pathname.startsWith(API_PREFIX)) return serveApiV1(request, env)
  if (
    url.pathname === CONNECT_PATH ||
    url.pathname.startsWith(`${CONNECT_PATH}/`)
  )
    return serveNativeConnect(request, env)
  if (url.pathname === APPLE_APP_SITE_PATH) return serveAppleAppSite(env)

  if (url.pathname.startsWith('/api/auth')) {
    return getAuth(env).handler(request)
  }

  // The nonce reaches the router through Start's request context.
  return serverRequestContext.run({ headers: request.headers, env }, () =>
    startFetch(request, { context: { nonce } }),
  )
}

export default {
  async fetch(request: Request, env: CloudflareEnv): Promise<Response> {
    const nonce = newNonce()
    return withSecurityHeaders(await route(request, env, nonce), request, nonce)
  },

  // Cron (wrangler.jsonc): queue a sync of each linked SimpleFIN connection
  // (docs/adr/0012), so each runs in its own invocation.
  scheduled(
    _controller: ScheduledController,
    env: CloudflareEnv,
    ctx: ExecutionContext,
  ): void {
    if (!env.SYNC_QUEUE) {
      console.error('SimpleFIN sync: no SYNC_QUEUE binding')
      return
    }
    ctx.waitUntil(enqueueSyncs(env.DB, env.SYNC_QUEUE))
  },

  // The sync queue's consumer: one connection per message.
  async queue(batch: MessageBatch<unknown>, env: CloudflareEnv): Promise<void> {
    await consumeSyncBatch(env.DB, batch, bankKeys(env), fetch, env.SYNC_QUEUE)
  },
}
