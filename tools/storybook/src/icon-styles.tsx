// The icon stories' stylesheets: the renderer kit's (with the SDK's icons.css) and the gallery's, in the document only
// while an icon story is shown, so no other story sees the kit's page-wide rules.
import type {ReactNode} from 'react'
import kitStyles from '@githubnext/projections-renderer-kit/react.css?inline'
import galleryStyles from './icon-gallery.css?inline'
import {ScopedStyles} from './scoped-styles.js'

/**
 * Its children, once the icon stories' stylesheets are in the document and every stylesheet has loaded; it removes them
 * when it unmounts.
 */
export function IconStyles({children}: {children: ReactNode}) {
  return (
    <ScopedStyles css={`${kitStyles}\n${galleryStyles}`} marker="icon-styles">
      {children}
    </ScopedStyles>
  )
}
