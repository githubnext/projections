// The bundled fonts an exported page's renderer documents, built-in and custom, share with its page script. The CLI
// writes each renderer document with every font the page script also holds named by a placeholder,
// `projections-font:<length>` (the font's `data:` URL's length, which the CLI checks tells the page's fonts apart),
// rather than holding a second copy; the page puts its own copy back before a frame loads the document.
import {bundledFontUrls} from '../fonts.js'

/** A bundled font's placeholder in a renderer document, by its `data:` URL's length. */
const placeholder = /projections-font:(\d+)/gu

/** `source` with each bundled font's placeholder replaced by the font it names; one the page lacks stays as it is. */
export function withBundledFonts(source: string): string {
  const fonts = new Map(bundledFontUrls.map(url => [String(url.length), url]))
  return source.replaceAll(placeholder, (found, length: string) => fonts.get(length) ?? found)
}
