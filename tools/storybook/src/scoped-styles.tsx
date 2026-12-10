// Stylesheets in the document only while a story that needs them is shown (the renderer kit's page-wide rules, a
// gallery's), so no other story sees them.
import {useLayoutEffect, useState, type ReactNode} from 'react'

/**
 * Its children, once `css` is in the document (in a style marked `data-sb-<marker>`) and every stylesheet has
 * loaded; it removes the style when it unmounts.
 */
export function ScopedStyles({css, marker, children}: {css: string; marker: string; children: ReactNode}) {
  const [ready, setReady] = useState(false)
  useLayoutEffect(() => {
    const style = document.createElement('style')
    style.setAttribute(`data-sb-${marker}`, '')
    style.textContent = css
    document.head.append(style)
    // The kit's SvgIcon reads the icons' computed styles once, as it mounts: WebKit leaves them out while a stylesheet
    // (such as the VS Code frame's codicons) is still loading, so the story waits for every one.
    const pending = [...document.querySelectorAll<HTMLLinkElement>('link[rel="stylesheet"]')].filter(link => !link.sheet)
    const abort = new AbortController()
    void Promise.all(
      pending.map(
        link =>
          new Promise(settle => {
            for (const event of ['load', 'error']) link.addEventListener(event, settle, {once: true, signal: abort.signal})
          }),
      ),
    ).then(() => !abort.signal.aborted && setReady(true))
    return () => {
      abort.abort()
      style.remove()
    }
  }, [css, marker])
  return ready ? children : null
}
