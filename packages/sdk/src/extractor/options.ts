// An extractor's options: the definition's `inputs`, read once, against a schema, into a typed value that the
// extractor's stage factories take. The schema is written with TypeBox (`import {Type} from 'typebox'`), whose schemas
// are JSON Schema as written: `JSON.stringify(schema)` is the schema to publish beside the extractor.
import type {Static, TSchema} from 'typebox'
import {Value} from 'typebox/value'

/** One thing wrong with the inputs: where (`inputs.tasks[0]`) and what. */
export interface OptionsProblem {
  readonly path: string
  readonly message: string
}

/** The inputs don't match the extractor's options schema; `problems` says where and how. */
export class OptionsError extends Error {
  readonly problems: readonly OptionsProblem[]

  constructor(problems: readonly OptionsProblem[]) {
    super(problems.map(problem => `${problem.path} ${problem.message}`).join('; '))
    this.name = 'OptionsError'
    this.problems = problems
  }
}

/** A JSON Pointer into the inputs as the definition writes it: `/tasks/0` is `inputs.tasks[0]`. */
function inputsPath(pointer: string): string {
  let path = 'inputs'
  for (const segment of pointer.split('/').slice(1)) {
    const key = segment.replaceAll('~1', '/').replaceAll('~0', '~')
    path += /^\d+$/u.test(key) ? `[${key}]` : `.${key}`
  }
  return path
}

interface Failure {
  readonly keyword: string
  readonly instancePath: string
  readonly params: Readonly<Record<string, unknown>>
  readonly message: string
}

/** The values a union of constants allows, when `failures` at one path are only that union's. */
function allowed(failures: readonly Failure[]): unknown[] | undefined {
  const constants = failures.filter(failure => failure.keyword === 'const')
  if (!constants.length || constants.length + 1 !== failures.length) return undefined
  return constants.map(failure => failure.params.allowedValue)
}

/** What's wrong with `value`, one problem per place, in words a definition's author acts on. */
function problemsIn(schema: TSchema, value: unknown): OptionsProblem[] {
  const failures: Failure[] = [...Value.Errors(schema, value)]
  const found: OptionsProblem[] = []
  const unknown = new Set<string>()
  for (const failure of failures) {
    if (failure.keyword !== 'additionalProperties') continue
    const keys = failure.params.additionalProperties
    for (const key of Array.isArray(keys) ? keys : []) {
      const pointer = `${failure.instancePath}/${String(key).replaceAll('~', '~0').replaceAll('/', '~1')}`
      unknown.add(pointer)
      found.push({path: inputsPath(pointer), message: "isn't an option of this extractor"})
    }
  }
  const byPath = new Map<string, Failure[]>()
  for (const failure of failures) {
    if (failure.keyword === 'additionalProperties') continue
    // The schema `false` an unknown property meets is reported once, above, by its object; any other stands.
    if (failure.keyword === 'boolean' && unknown.has(failure.instancePath)) continue
    byPath.set(failure.instancePath, [...(byPath.get(failure.instancePath) ?? []), failure])
  }
  for (const [pointer, [first, ...rest]] of byPath) {
    if (!first) continue
    const values = allowed([first, ...rest])
    const message = values ? `must be one of ${values.map(each => JSON.stringify(each)).join(', ')}` : first.message
    found.push({path: inputsPath(pointer), message})
  }
  return found
}

/**
 * The definition's `inputs` (`request.inputs`) as `schema`'s typed value: each property's `default` filled in, then
 * checked, so a property with a default can be required in the type and left out of the definition. Throws an
 * {@link OptionsError} naming each problem (`inputs.tasks[0] must be string`). Parse once, when the extractor starts,
 * and give the result to the factories that make its stages.
 */
export function parseOptions<Schema extends TSchema>(schema: Schema, inputs: unknown): Static<Schema> {
  const value = Value.Default(schema, structuredClone(inputs ?? {}))
  const found = problemsIn(schema, value)
  if (found.length) throw new OptionsError(found)
  // eslint-disable-next-line @typescript-eslint/no-unsafe-type-assertion -- The schema just checked it.
  return value as Static<Schema>
}
