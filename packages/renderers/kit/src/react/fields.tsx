// Raw data as a key-value list (`Fields`, `Field`): `Facts` whose keys, and by default values, are code.
import {use, useLayoutEffect, useRef, useState, type ReactNode, type RefObject} from 'react'
import {Identifier} from './components.js'
import type {TextFont} from './type.js'
import {codeValue, DeclaredValueFontContext, ValueFontContext} from './value-font.js'
import {declaredFont} from '@githubnext/projections-renderer-sdk/presentation'

const hasContent = (value: ReactNode) => value !== undefined && value !== null && value !== false && value !== ''

/** A list's own names, not those of a list inside one of its values. */
const namesOf = (list: HTMLElement) => [...list.querySelectorAll<HTMLElement>(':scope > .pk-field > dt')]

/**
 * Whether a list of fields stacks: whether its longest name, set on one line, is wider than the names' column may be,
 * half the list's content width (`fit-content(50%)` in `layout.css`). Side by side helps only while every name fits on
 * one line there: a longer one wraps, its value wraps beside it into the other half, and the reader's eye zig-zags
 * between two narrow columns (a name as long as `InstanceModerationNote#destroy?` can leave its value too little room
 * to draw at all). The decision is the whole list's, so its rows stay aligned with each other, and it reads only the
 * names' own widths (measured at their widest, `data-pk-measuring`), never the layout it chooses, so it can't flip
 * back and forth.
 */
function stacksFields(list: HTMLElement): boolean {
  const style = getComputedStyle(list)
  const content = list.clientWidth - Number.parseFloat(style.paddingInlineStart) - Number.parseFloat(style.paddingInlineEnd)
  list.setAttribute('data-pk-measuring', '')
  const longest = Math.max(0, ...namesOf(list).map(name => name.getBoundingClientRect().width))
  list.removeAttribute('data-pk-measuring')
  return longest > content / 2
}

/** What a list's stacking depends on: its width and its names. */
const measuredBy = (list: HTMLElement) => [list.clientWidth, ...namesOf(list).map(name => name.textContent)].join('\n')

/**
 * Whether the list `list` holds stacks (`stacksFields`), measured again when its width or names change, or a font
 * loads after the first frame. Its values don't count, so a value that changes over a comparison never moves a name.
 */
function useStacked(list: RefObject<HTMLDListElement | null>): boolean {
  const [stacked, setStacked] = useState(false)
  const measured = useRef<string | null>(null)
  const measure = useRef<() => void>(() => undefined)
  useLayoutEffect(() => {
    const element = list.current
    if (!element) return
    measure.current = () => {
      measured.current = measuredBy(element)
      setStacked(stacksFields(element))
    }
    if (measured.current !== measuredBy(element)) measure.current()
  })
  useLayoutEffect(() => {
    const element = list.current
    if (!element || typeof ResizeObserver === 'undefined') return undefined
    const update = () => measure.current()
    const observer = new ResizeObserver(update)
    observer.observe(element)
    const fonts = element.ownerDocument.fonts as FontFaceSet | undefined
    fonts?.addEventListener('loadingdone', update)
    return () => {
      observer.disconnect()
      fonts?.removeEventListener('loadingdone', update)
    }
  }, [list])
  return stacked
}

/**
 * Name and value rows whose names are data keys, such as an entity's raw `data`: `Facts` with code labels and, by
 * default, code values, since a raw value is what a person would search for. While every name fits on one line in a
 * column half the list's width, names and values sit side by side; once one doesn't (`posting:default:language`,
 * `InstanceModerationNote#destroy?` in a narrow card), the whole list stacks, each name on its own line and its value
 * indented under it, rather than wrapping both into two narrow columns. For human labels ("Runs on"),
 * use `Facts` and `Fact`; for values in words (a description), `valueFont="text"`, or `font="text"` on one `Field`.
 */
export function Fields({children, valueFont}: {children: ReactNode; valueFont?: TextFont}) {
  const list = useRef<HTMLDListElement>(null)
  const stacked = useStacked(list)
  return (
    <dl ref={list} className="pk-fields pk-facts" data-label-font="code" {...(stacked ? {'data-stacked': ''} : {})}>
      <ValueFontContext value={valueFont ?? 'code'}>
        <DeclaredValueFontContext value={valueFont}>{children}</DeclaredValueFontContext>
      </ValueFontContext>
    </dl>
  )
}

/**
 * One row of `Fields`: the name is a code name, in the monospace font, and the value is in `font`, by default the
 * list's `valueFont` (code in `Fields`). A font given here or as the list's `valueFont` is declared (`declaredFont`): the
 * `code-font` check takes it at its word, so a message set in words that quotes a version isn't flagged.
 */
export function Field({name, font, children}: {name: string; font?: TextFont; children: ReactNode}) {
  const listFont = use(ValueFontContext)
  const listDeclared = use(DeclaredValueFontContext)
  const declared = font ?? listDeclared
  return (
    <div className="pk-field pk-fact">
      <dt className="pk-type-label">
        <Identifier>{name}</Identifier>
      </dt>
      <dd {...declaredFont(declared)}>{(font ?? listFont) === 'code' && hasContent(children) ? codeValue(children) : children}</dd>
    </div>
  )
}
