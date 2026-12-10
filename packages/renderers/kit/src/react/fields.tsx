// Raw data as a key-value list (`Fields`, `Field`): `Facts` whose keys, and by default values, are code.
import {use, type ReactNode} from 'react'
import {Identifier} from './components.js'
import type {TextFont} from './type.js'
import {codeValue, DeclaredValueFontContext, ValueFontContext} from './value-font.js'
import {declaredFont} from '@githubnext/projections-renderer-sdk/presentation'

const hasContent = (value: ReactNode) => value !== undefined && value !== null && value !== false && value !== ''

/**
 * Name and value rows whose names are data keys, such as an entity's raw `data`: `Facts` with code labels and, by
 * default, code values, since a raw value is what a person would search for. The names take a column at most half the
 * list's width, so a long one (`client_secret_expires_at`) wraps between its words beside its value. For human labels
 * ("Runs on"), use `Facts` and `Fact`; for values in words (a description), `valueFont="text"`, or `font="text"` on
 * one `Field`.
 */
export function Fields({children, valueFont}: {children: ReactNode; valueFont?: TextFont}) {
  return (
    <dl className="pk-fields pk-facts" data-label-font="code">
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
