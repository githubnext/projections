// Shapes the schemas package owns (packages/schemas): code that reads them takes their types, and their decoders, from
// `@githubnext/projections-schemas` rather than declaring or casting to a copy that can drift from what the CLI and
// the engine write. Each is an ESLint `no-restricted-syntax` entry, applied to the VS Code extension's source in
// eslint.config.js. Tests (schema-contracts.test.mjs) pin what each one catches.
import {readFileSync, readdirSync} from 'node:fs'
import path from 'node:path'

/** The schemas package's TypeScript sources, which declare every type it exports. */
const schemaSources = path.join(import.meta.dirname, '../../packages/schemas/src')

/** A type's declaration at the start of a line: `export interface Name` or `export type Name`. */
const exportedType = /^export\s+(?:interface|type)\s+(\w+)/gmu

/**
 * Every type the schemas package declares as an export, read from its sources so the rule needs no build: the names a
 * copy would most likely take.
 */
export function schemaTypeNames(root = schemaSources) {
  const names = new Set()
  for (const entry of readdirSync(root, {recursive: true, withFileTypes: true})) {
    if (!entry.isFile() || !entry.name.endsWith('.ts')) continue
    const text = readFileSync(path.join(entry.parentPath, entry.name), 'utf8')
    for (const [, name] of text.matchAll(exportedType)) names.add(name)
  }
  return [...names].toSorted()
}

const declared =
  'This name is a type the schemas own: import it from `@githubnext/projections-schemas` (or `/runner`, for the runner API), or derive a view of it with `Pick`, rather than declaring it again.'

const cast =
  'Casting to a type the schemas own checks nothing: decode the value with `decodeRunnerResponse` from `@githubnext/projections-schemas/runner`, which validates it against the schema.'

/** The `no-restricted-syntax` entries for `names`, the schema-owned type names (`schemaTypeNames()`). */
export function schemaContracts(names = schemaTypeNames()) {
  const owned = `/^(?:${names.join('|')})$/`
  return [
    {
      // `interface Sweep {…}`, `type WorkspaceChanges = {…}`: a second declaration of a shape the schemas own.
      selector: `:matches(TSInterfaceDeclaration, TSTypeAliasDeclaration)[id.name=${owned}]`,
      message: declared,
    },
    {
      // `body as Sweep`, `value as Partial<OnboardingWrite>`, `response.body as {sweep?: Sweep | null}`: a hand-decode.
      selector: `TSAsExpression > TSTypeReference.typeAnnotation[typeName.name=${owned}], TSAsExpression > .typeAnnotation TSTypeReference[typeName.name=${owned}]`,
      message: cast,
    },
  ]
}
