// `{#code}…{/code}` markup in a formatted message: the pieces inside it are one piece of code, which a component draws as
// code and Markdown says as a code span.
import type {MessageMarkupPart} from 'messageformat'
import type {MessagePiece} from '../messages.js'

/** A formatted message's pieces with where its code markup opens and closes, before they are joined. */
export type MarkedPiece = MessagePiece | {type: 'open-code'} | {type: 'close-code'}

/** What markup marks: `{#code}` opens code and `{/code}` closes it; other markup, or standalone, marks nothing. */
export function markers(part: MessageMarkupPart): MarkedPiece[] {
  if (part.name !== 'code') return []
  else if (part.kind === 'open') return [{type: 'open-code'}]
  else if (part.kind === 'close') return [{type: 'close-code'}]
  else return []
}

/** `piece` after `pieces`: text joined to the text before it, anything else on its own. */
function append(pieces: MessagePiece[], piece: MessagePiece): void {
  const last = pieces.at(-1)
  if (piece.type === 'text' && last?.type === 'text') pieces[pieces.length - 1] = {type: 'text', value: last.value + piece.value}
  else pieces.push(piece)
}

/**
 * `marked` joined: each run of text and code between `{#code}` and `{/code}` one code piece (an element inside keeps
 * its place, splitting it), and adjacent text one piece. Code that isn't closed ends with the message.
 */
export function joinedPieces(marked: readonly MarkedPiece[]): MessagePiece[] {
  const pieces: MessagePiece[] = []
  let code: string | undefined
  const flush = () => {
    if (code) append(pieces, {type: 'code', value: code})
  }
  for (const piece of marked) {
    if (piece.type === 'open-code') {
      flush()
      code = ''
    } else if (piece.type === 'close-code') {
      flush()
      code = undefined
    } else if (code === undefined) append(pieces, piece)
    else if (piece.type === 'value') {
      flush()
      append(pieces, piece)
      code = ''
    } else code += piece.value
  }
  flush()
  return pieces
}
