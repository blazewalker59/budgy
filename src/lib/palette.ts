/**
 * The few colors needed before the stylesheet or without it: the browser's
 * own bars, and the small page phone sign-in shows. Everything else uses
 * src/styles.css; a test keeps both, and the iPhone app, alike.
 */
export const PALETTE = {
  light: {
    background: '#f5f5f6',
    surface: '#ffffff',
    border: '#dededf',
    foreground: '#0a0a0b',
    muted: '#5d5e62',
    accent: '#0b4fd8',
  },
  dark: {
    background: '#000000',
    surface: '#101112',
    border: '#28292b',
    foreground: '#ffffff',
    muted: '#9c9da1',
    accent: '#2f7fff',
  },
} as const
