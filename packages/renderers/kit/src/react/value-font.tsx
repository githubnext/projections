// The font of a value in the kit's key-value lists (`Facts`, `Fields`): the list's, shared with its rows, and a value
// set as code.
import {createContext, type ReactNode} from 'react'
import {identifier as identifierAttributes} from '@githubnext/projections-renderer-sdk/presentation'
import {BreakableText} from './breakable.js'
import type {TextFont} from './type.js'

/** The font of the values in the `Facts` (or `Fields`) around a row: its `valueFont`. */
export const ValueFontContext = createContext<TextFont>('text')

/**
 * A value set as code: marked as an identifier, in the monospace font, and, as text, wrapping only between its words
 * and separators (`BreakableText`), never inside a word.
 */
export function codeValue(content: ReactNode): ReactNode {
  return <span {...identifierAttributes}>{typeof content === 'string' ? <BreakableText text={content} /> : content}</span>
}
