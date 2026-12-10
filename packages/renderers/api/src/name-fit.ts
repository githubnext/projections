// How a compact row draws its name: wrapped when the row has room for it, or cut to one line where wrapping would
// make a one-line row taller. A compact list names each declaration by its qualified name, and in a list of overloads
// the part that tells them apart is at its end (`WithHostPort(IResourceBuilder<RedisCommanderResource>, Int32?)`), so
// a cut name hides it. A row already taller than a line (its signature wraps, or its signature is stacked under its
// name in a narrow frame) has the room, and its name wraps where the kit's `BreakableText` breaks data text.
import {useLayoutEffect, useState, type RefObject} from 'react'
import {oneLineFactor} from './constants.js'

/** A compact row's name wrapped onto as many lines as it needs, or cut to one. */
export type NameFit = 'wrap' | 'cut'

/** Where a row's name and signature cells are, and the height of one line of each, in CSS pixels. */
export interface RowLayout {
  name: {top: number; line: number}
  signature: {top: number; height: number; line: number}
}

/**
 * How a compact row draws its name: cut only when the row is otherwise one line, its signature beside its name (it
 * starts on the name's first line) and no taller than a line; else wrapped. Which it is never depends on the name's
 * own height, so drawing it one way or the other can't change it.
 */
export function nameFit({name, signature}: RowLayout): NameFit {
  const beside = signature.top < name.top + name.line
  const oneLine = signature.height <= Math.max(signature.line, name.line) * oneLineFactor
  return beside && oneLine ? 'cut' : 'wrap'
}

/** An element's line height in pixels: its `line-height`, or its font size where that is `normal`. */
function lineHeight(element: Element): number {
  const style = getComputedStyle(element)
  const height = Number.parseFloat(style.lineHeight)
  return Number.isFinite(height) ? height : Number.parseFloat(style.fontSize)
}

/**
 * The row's layout, from its name cell and signature cell, in the CSS pixels of its own layout: `offsetTop` and
 * `offsetHeight`, which a host's scale (a stage zoomed to fit its frame) leaves alone, as it does line heights. The
 * cells share the row as their offset parent.
 */
function layoutOf(name: HTMLElement, signature: HTMLElement): RowLayout {
  return {
    name: {top: name.offsetTop, line: lineHeight(name)},
    signature: {top: signature.offsetTop, height: signature.offsetHeight, line: lineHeight(signature.firstElementChild ?? signature)},
  }
}

/**
 * How a compact row draws its name (`nameFit`), measured before paint and again as the row resizes. `active` is false
 * for a row that isn't compact, which names itself otherwise. Until measured (a page drawn without layout) the name
 * wraps, so what tells it apart is never hidden.
 */
export function useNameFit(name: RefObject<HTMLElement | null>, signature: RefObject<HTMLElement | null>, active: boolean): NameFit {
  const [fit, setFit] = useState<NameFit>('wrap')
  useLayoutEffect(() => {
    const nameCell = name.current
    const signatureCell = signature.current
    if (!active || !nameCell || !signatureCell) return undefined
    const measure = () => setFit(nameFit(layoutOf(nameCell, signatureCell)))
    measure()
    const observer = new ResizeObserver(measure)
    observer.observe(signatureCell)
    observer.observe(nameCell)
    return () => observer.disconnect()
  }, [name, signature, active])
  return fit
}

/** Whether a row's compact name (`compact`, none when the row isn't compact) wraps (`useNameFit`). */
export function useNameWraps(
  name: RefObject<HTMLElement | null>,
  signature: RefObject<HTMLElement | null>,
  compact: string | undefined,
): boolean {
  const fit = useNameFit(name, signature, compact !== undefined)
  return compact !== undefined && fit === 'wrap'
}
