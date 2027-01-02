/**
 * Light or dark theme. The Viewer's choice is remembered in this browser;
 * before they choose, the device's preference picks the starting theme.
 * Applied before paint by the inline script in __root.tsx (THEME_BOOT), so
 * a dark-mode Viewer never sees a light flash.
 */

import { PALETTE } from './palette'

export type Theme = 'light' | 'dark'

const THEME_KEY = 'budgy.theme'

export function currentTheme(): Theme {
  return document.documentElement.classList.contains('dark') ? 'dark' : 'light'
}

export function setTheme(theme: Theme): void {
  try {
    localStorage.setItem(THEME_KEY, theme)
  } catch {
    // Storage unavailable (private mode): the choice lasts for this page.
  }
  document.documentElement.classList.toggle('dark', theme === 'dark')
  for (const meta of document.querySelectorAll('meta[name="theme-color"]'))
    // Which one applies changes, never its color: React finds its own metas
    // by their content, and would add another for one that changed.
    meta.setAttribute(
      'media',
      meta.getAttribute('content') === PALETTE[theme].background
        ? 'all'
        : 'not all',
    )
}

/** Runs inline in <head> before first paint. */
export const THEME_BOOT = `(function(){try{var t=localStorage.getItem('${THEME_KEY}');var d=t==='dark'||(t!=='light'&&window.matchMedia('(prefers-color-scheme: dark)').matches);if(d)document.documentElement.classList.add('dark')}catch(e){}})();`

/** The browser's own bars, by the device's preference (the head's metas). */
export const THEME_COLOR_META = (['light', 'dark'] as const).map((theme) => ({
  name: 'theme-color',
  media: `(prefers-color-scheme: ${theme})`,
  content: PALETTE[theme].background,
}))

/**
 * Runs inline right after the head's meta tags: match theme-color (which
 * colors the iOS status bar and browser chrome) to the theme already set,
 * which the Member may have chosen over the device's.
 */
export const THEME_COLOR_BOOT = `(function(){try{var c=document.documentElement.classList.contains('dark')?'${PALETTE.dark.background}':'${PALETTE.light.background}';document.querySelectorAll('meta[name="theme-color"]').forEach(function(m){m.setAttribute('media',m.getAttribute('content')===c?'all':'not all')})}catch(e){}})();`
