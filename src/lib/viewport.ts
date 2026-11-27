/**
 * iOS 26 WebKit bug: after the keyboard closes, an installed web app's
 * layout viewport can stay offset from what's on screen, so `position:
 * fixed; bottom: 0` bars float partway up while scrolling. This keeps
 * `--viewport-shift` on <html> at the gap between the two (0 everywhere
 * the bug isn't), for fixed bars to translate by, and nudges WebKit to
 * re-measure once the keyboard is gone.
 */
import { useEffect } from 'react'

function editing(): boolean {
  const el = document.activeElement
  if (!(el instanceof HTMLElement)) return false
  return (
    el.isContentEditable ||
    el instanceof HTMLTextAreaElement ||
    (el instanceof HTMLInputElement &&
      !['button', 'checkbox', 'radio', 'submit', 'range'].includes(el.type))
  )
}

export function useViewportFix() {
  useEffect(() => {
    const vv = window.visualViewport
    if (!vv) return
    const root = document.documentElement
    let frame = 0
    const measure = () => {
      frame = 0
      // While typing, the keyboard owns the bottom; leave the bar alone.
      const gap = editing()
        ? 0
        : Math.round(vv.offsetTop + vv.height - window.innerHeight)
      // Pinch zoom also moves the visual viewport; only fix small gaps.
      const shift = vv.scale > 1.01 || Math.abs(gap) > 400 ? 0 : gap
      root.style.setProperty('--viewport-shift', `${shift}px`)
    }
    const schedule = () => {
      if (!frame) frame = requestAnimationFrame(measure)
    }
    const keyboardClosed = () =>
      // After the blur settles: a no-op scroll makes WebKit re-measure.
      setTimeout(() => {
        if (editing()) return
        window.scrollTo(window.scrollX, window.scrollY)
        schedule()
      }, 300)
    vv.addEventListener('resize', schedule)
    vv.addEventListener('scroll', schedule)
    window.addEventListener('scroll', schedule, { passive: true })
    document.addEventListener('focusout', keyboardClosed)
    schedule()
    return () => {
      cancelAnimationFrame(frame)
      vv.removeEventListener('resize', schedule)
      vv.removeEventListener('scroll', schedule)
      window.removeEventListener('scroll', schedule)
      document.removeEventListener('focusout', keyboardClosed)
      root.style.removeProperty('--viewport-shift')
    }
  }, [])
}
