/**
 * `/.well-known/apple-app-site-association`: names the iPhone app that may
 * receive our sign-in redirect, and opens Household invitations where it's
 * installed (docs/adr/0017). Every other link stays the browser's. Apple's
 * servers fetch it, without redirects, and iPhones ask Apple.
 */

import type { CloudflareEnv } from '@/lib/db'

export const APPLE_APP_SITE_PATH = '/.well-known/apple-app-site-association'

/** `<Team ID>.<bundle id>`. */
const APP_ID = /^[A-Z0-9]{10}\.[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)+$/

/**
 * The association for IOS_APP_IDS (comma-separated). A 404 until it's set,
 * or if any of it is malformed: Apple caches what it's told, so a typo
 * should be told nothing.
 */
export function serveAppleAppSite(
  env: Pick<CloudflareEnv, 'IOS_APP_IDS'>,
): Response {
  const apps = (env.IOS_APP_IDS ?? '')
    .split(',')
    .map((id) => id.trim())
    .filter(Boolean)
  if (apps.length === 0 || !apps.every((id) => APP_ID.test(id)))
    return new Response('Not found', { status: 404 })
  const association = {
    webcredentials: { apps },
    applinks: {
      details: [{ appIDs: apps, components: [{ '/': '/join/*' }] }],
    },
  }
  return new Response(JSON.stringify(association), {
    headers: {
      'content-type': 'application/json',
      'cache-control': 'public, max-age=3600',
    },
  })
}
