// The run of text a text node is set in: the line of inline content around it, between blocks.

/** Whether a node flows inline with the text around it: text, or an inline box (not an inline block, which is atomic). */
function flowsInline(node: Node | undefined): boolean {
  if (node instanceof Text) return true
  return node instanceof Element && node.localName !== 'br' && ['inline', 'contents'].includes(getComputedStyle(node).display)
}

/**
 * The text of the run a text node is set in, within `unit`: from its outermost inline ancestor, the inline siblings
 * around it up to a block, an atomic inline box (a badge, a tab) or a line break. A name set a word to a text node
 * ("Send ", "Removed ", "Email") is one run; a status word in a box of its own is a run of its own. In SVG, the run
 * is the text element.
 */
export function inlineRun(text: Node, unit: Element): string {
  // In SVG each text element is a line of its own, set where its coordinates put it.
  if (text.parentElement instanceof SVGElement) return text.parentElement.closest('text')?.textContent ?? text.textContent ?? ''
  let start: Node = text
  while (start.parentElement && start.parentElement !== unit && flowsInline(start.parentElement)) start = start.parentElement
  const siblings: Node[] = [...(start.parentNode?.childNodes ?? [])]
  const at = siblings.indexOf(start)
  let first = at
  let last = at
  while (first > 0 && flowsInline(siblings[first - 1])) first--
  while (last < siblings.length - 1 && flowsInline(siblings[last + 1])) last++
  return siblings
    .slice(first, last + 1)
    .map(node => node.textContent ?? '')
    .join('')
}
