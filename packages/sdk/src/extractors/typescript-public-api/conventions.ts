// Utilities for a team's conventions about its public API: the JSDoc tags its declarations carry (a release tag
// policy, `@internal` or `@beta`), the files that are generated, and where an export is declared (a barrel's
// re-exports).
import path from 'node:path'
import ts from 'typescript'
import {native, slash} from '@githubnext/projections-typescript-support/api'
import type {Api, Export} from './api.ts'
import {GENERATED_MARKERS} from './constants.ts'

/** A JSDoc tag a declaration is documented with: `@internal`, `@beta`, or `@deprecated Use other.` */
export interface Tag {
  /** Its name, without the `@`. */
  readonly name: string
  /** What follows its name, if anything. */
  readonly text: string
}

/** The JSDoc tags of every declaration of `symbol` (an export's or a member's), in source order. */
export function tagsOf(symbol: ts.Symbol | undefined): Tag[] {
  return (symbol?.declarations ?? []).flatMap(declaration =>
    ts.getJSDocTags(declaration).map(tag => ({name: tag.tagName.text, text: ts.getTextOfJSDocComment(tag.comment) ?? ''})),
  )
}

/** Whether a declaration of `symbol` is documented with the JSDoc tag `name` (`internal` for `@internal`). */
export function hasTag(symbol: ts.Symbol | undefined, name: string): boolean {
  return tagsOf(symbol).some(tag => tag.name === name)
}

/**
 * Whether a source file says it is generated in its leading comments: `@generated`, `DO NOT EDIT` or `auto-generated`
 * (`GENERATED_MARKERS`).
 */
export function generatedSource(source: ts.SourceFile): boolean {
  const comments = ts.getLeadingCommentRanges(source.text, 0) ?? []
  return comments.some(range => GENERATED_MARKERS.some(marker => marker.test(source.text.slice(range.pos, range.end))))
}

/** The file declaring `node`, relative to the project, with `/` separators. */
export function declaredIn(api: Api, node: ts.Node): string {
  return slash(path.relative(api.analysis.project.root, native(node.getSourceFile().fileName)))
}

/** Whether an entry point exports `item` from another module (a barrel's `export … from`), rather than declaring it. */
export function reexported(item: Export): boolean {
  return item.declaration !== undefined && native(item.declaration.getSourceFile().fileName) !== item.entry.file
}
