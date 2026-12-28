// What an ambient types package or module that isn't there could have added to
// (docs/design/typescript-public-api-syntax-first.md#ambient-types). The extraction records what each program lacks
// (`metadata.missingAmbient`), and each drawn declaration whose shape or type it could change records what it reaches
// (`contract.native.ambient`), in either analysis, so api-compatibility can tell a change to it from a change in what
// was installed.
import type * as TypeScript from 'typescript'
import {ambientReach, augmentationOf, code, missingOwn, type Json} from '@githubnext/projections-typescript-support/api'
import type {Api} from './api.ts'
import {MAX_MISSING_LISTED} from './constants.ts'

/** The contract fact (in `contract.native`) naming what a declaration reaches that a missing one could add to. */
export const AMBIENT_FACT = 'ambient'

/** What the program `checker` belongs to lacks, in text order. */
export function missingFor(api: Api, checker: TypeScript.TypeChecker): readonly string[] {
  const {missingAmbient: lacking, programs} = api.analysis.project
  const program = programs.find(item => item.getTypeChecker() === checker)
  return (program && lacking?.get(program)) ?? []
}

/**
 * Record what a drawn declaration reaches that its program's missing ambient declarations could add to (see
 * `ambientReach`): nothing while nothing is missing, so an extraction with everything installed doesn't change, but
 * for a declaration an augmentation adds (see `augmentationOf`), which records its own name: a revision without the
 * module that adds it lacks it.
 */
export function noteAmbient(
  api: Api,
  id: string,
  checker: TypeScript.TypeChecker,
  symbol: TypeScript.Symbol | undefined,
  declaration: TypeScript.Node | undefined,
): void {
  const missing = missingFor(api, checker)
  const added = symbol !== undefined && augmentationOf(symbol) ? [symbol.name] : []
  const reach = missing.length > 0 ? ambientReach(checker, symbol, declaration, missingOwn(missing)) : []
  if (missing.length > 0 || added.length > 0) api.note(id, AMBIENT_FACT, [...new Set([...reach, ...added])].toSorted())
}

/** What every program the extraction read lacks, in text order: its `metadata.missingAmbient`. */
export function missingAmbient(api: Api): string[] {
  return [...new Set([...(api.analysis.project.missingAmbient?.values() ?? [])].flat())].toSorted()
}

/** What missing ambient declarations leave out, as a limitation: what's missing, and how many declarations it reaches. */
export function ambientLimitation(missing: readonly string[], reached: number): string {
  const listed = missing.slice(0, MAX_MISSING_LISTED).map(code).join(', ')
  const more = missing.length > MAX_MISSING_LISTED ? ` and ${missing.length - MAX_MISSING_LISTED} more` : ''
  const what = `Ambient types or modules the project asks for aren't there (${listed}${more}, in \`metadata.missingAmbient\`), and could add to globals or to dependencies' declarations.`
  if (reached === 0) return `${what} No declaration of the public API reaches what they could add to.`
  const declarations =
    reached === 1 ? '1 declaration reaches what they could add to, or has' : `${reached} declarations reach what they could add to, or have`
  const where = `${declarations} an inferred type, each recorded in \`contract.native.${AMBIENT_FACT}\`: their members and types are as read without them,`
  const so =
    'so a comparison with a revision missing different ones classifies a change to them `unknown`. Install the dependencies, or run the steps that generate sources, to read them.'
  return `${what} ${where} ${so}`
}

/** The extraction's metadata about what's missing: `missingAmbient`, when anything is. */
export function ambientMetadata(missing: readonly string[]): Record<string, Json> {
  return missing.length ? {missingAmbient: [...missing]} : {}
}
