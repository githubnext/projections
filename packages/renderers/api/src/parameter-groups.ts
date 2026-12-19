// A signature's top-level bracketed groups and the commas that separate their items, past nested brackets and strings.

import {opensString} from './single-quotes.js'

/** A top-level `(…)` group: where its text starts and ends, and the commas at its top level. */
export interface Group {
  open: number
  close: number
  commas: number[]
}

/** What closes each bracket. */
const closers: Record<string, string> = {'(': ')', '[': ']', '{': '}', '<': '>'}
/** What can come right before a generic's `<` (`Array<T>`, `f<T>`): an operator (`func < (lhs`) follows a space. */
const generic = /[\p{L}\p{N}_$]/u
/**
 * The `(…)` groups at a signature's top level, each with the commas at its own top level: a comma in a nested generic
 * (`Map<K, V>`), object type, list, call or string (`= ', '`) separates nothing. A `<` opens a generic only right after a
 * name and a `>` closes only a generic, so an arrow (`=>`, `->`) or an operator closes nothing.
 */
export function topLevelGroups(text: string): Group[] {
  const groups: Group[] = []
  const open: {bracket: string; group?: Group}[] = []
  let quote = ''
  for (let at = 0; at < text.length; at++) {
    const character = text.charAt(at)
    if (quote) {
      if (character === '\\') at++
      else if (character === quote) quote = ''
    } else if (character === '"' || character === '`') quote = character
    else if (character === "'") {
      if (opensString(text, at, open.at(-1)?.bracket)) quote = character
    } else if (character === '<') {
      if (generic.test(text.charAt(at - 1))) open.push({bracket: character})
    } else if (character === '>') {
      if (open.at(-1)?.bracket === '<' && !'-='.includes(text.charAt(at - 1))) open.pop()
    } else if (character === '(' || character === '[' || character === '{') {
      open.push(
        character === '(' && !open.length ? {bracket: character, group: {open: at + 1, close: at + 1, commas: []}} : {bracket: character},
      )
    } else if (character === ')' || character === ']' || character === '}') {
      // Closes its own bracket, and any generic left open inside it.
      const index = open.findLastIndex(entry => closers[entry.bracket] === character)
      const group = open[index]?.group
      if (index >= 0) open.length = index
      if (group && index === 0) groups.push({...group, close: at})
    } else if (character === ',' && open.length === 1 && open[0]?.group) open[0].group.commas.push(at)
  }
  return groups
}
