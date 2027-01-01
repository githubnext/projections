// The comment command's images of one projection (comment.mjs): its stills, or with the compare command's apng its
// animated images, light switching to dark with the reader's color mode. URLs and text are escaped. No dependencies.
import {animationName, imageName} from './lib.mjs'

const attribute = value => String(value).replaceAll('&', '&amp;').replaceAll('"', '&quot;').replaceAll('<', '&lt;').replaceAll('>', '&gt;')

/**
 * A projection's images: light, switching to dark with the reader's color mode, linked to the full-size light image. With
 * apng, a changed projection whose animated images were published shows them in place of its stills, and links the
 * still under them: one image a projection keeps the comment short, and a reader that doesn't play animated PNGs (an
 * email client, say) shows an animation's first frame, the before side. A reader who prefers reduced motion sees the
 * light still instead. `say` words its alt text and caption (commentWords).
 * @param {(id: string, args?: Record<string, unknown>) => string} say
 */
export function picture(projection, images, say) {
  const still = colorMode => images?.[imageName(projection.id, colorMode)]
  if (!still('light')) return []
  const animation = colorMode => images?.[animationName(projection.id, colorMode)]
  const animated = Boolean(animation('light') && animation('dark'))
  const url = animated ? animation : still
  const alt = say('action.image-alt', {
    title: projection.title ?? projection.id,
    changed: projection.status === 'changed' ? 'yes' : 'no',
    animated: animated ? 'yes' : 'no',
  })
  // A reader who asks for reduced motion gets the light still in every color mode. Its query names no color scheme: GitHub
  // turns a source whose query names one on or off by the site's color mode alone, dropping the rest of the query.
  const calm = animated ? `<source media="(prefers-reduced-motion: reduce)" srcset="${attribute(still('light'))}">` : ''
  const dark = url('dark') ? `<source media="(prefers-color-scheme: dark)" srcset="${attribute(url('dark'))}">` : ''
  const lines = [
    '',
    `<a href="${attribute(still('light'))}"><picture>${calm}${dark}<img src="${attribute(url('light'))}" alt="${attribute(alt)}"></picture></a>`,
  ]
  if (animated) {
    const stillLink = `<a href="${attribute(still('light'))}">${say('action.still-image')}</a>`
    lines.push('', `<sub>${say('action.image-caption', {stillLink})}</sub>`)
  }
  return lines
}
