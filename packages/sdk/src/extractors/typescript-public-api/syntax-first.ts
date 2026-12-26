// Syntax first (docs/design/typescript-public-api-syntax-first.md): an export whose target didn't resolve is drawn and
// marked rather than failing, and the extraction is judged by one rule, failures local: a declaration that uses a type
// that didn't resolve is marked where it is, and only an entry point that can't be parsed fails the extraction.
import path from 'node:path'
import type * as TypeScript from 'typescript'
import {
  analysisFailure,
  attributed,
  code,
  evidence,
  native,
  slash,
  textOrder,
  toleratedErrors,
  toleratedErrorsText,
  toleratedWarning,
  UNRESOLVED_TEXT,
  type Diagnostic,
  type Entity,
  type Extraction,
  type Json,
  type Unresolved,
  type Warned,
} from '@githubnext/projections-typescript-support/api'
import {ENTITY, type Api, type ApiContext, type Export} from './api.ts'
import {MAX_UNRESOLVED_LISTED} from './constants.ts'
import {builtInLimitations, written} from './outcome.ts'
import {ORIGINS_FACT, originMark, originOf, withOrigin} from './syntax-first-origins.ts'

/**
 * Syntax first: an export whose target didn't resolve (`export {Client} from './generated'` before generating it), drawn
 * as a re-export of a type written {@link UNRESOLVED_TEXT}, where its entry point exports it (`site`), and marked with
 * what it asks for where that is named. Where it comes from is recorded ({@link ORIGINS_FACT}), every way an export with
 * its ID reaches it (a format condition's target each), so changing what it asks for is a change.
 */
export function declareUnresolved(api: Api, item: Export, site: TypeScript.Declaration, surfaces: Map<string, string>): void {
  const {entry} = item
  const signature = item.star === undefined ? `${item.name}: ${UNRESOLVED_TEXT}` : `export * from ${JSON.stringify(item.star)}`
  const surface = surfaces.get(item.id)
  if (surface !== undefined && surface !== signature) {
    throw new Error(
      `Conflicting public exports for ${code(`${entry.pkg.name}:${entry.subpath}:${item.name}`)}; give entrypoints distinct subpath keys`,
    )
  }
  surfaces.set(item.id, signature)
  if (!item.reported) return
  const at = item.unresolvedAt ?? site
  const source = at.getSourceFile()
  const place = {file: source.fileName, line: source.getLineAndCharacterOfPosition(at.getStart(source)).line + 1}
  if (item.star !== undefined) {
    const mark = {name: `import(${JSON.stringify(item.star)})`, ...place}
    if (!api.has(item.id)) api.drawUnresolved(unresolvedEntity(api, item, site, signature), [mark])
    return
  }
  const origin = originOf(api, item, site)
  if (!api.has(item.id)) api.drawUnresolved(unresolvedEntity(api, item, site, signature), [])
  // Each way to it (each format condition's target) adds its origin and mark, unless an export with its ID resolved.
  if (api.declaration(item.id) === undefined) {
    api.mark(item.id, [{name: originMark(origin), ...place}])
    api.note(item.id, ORIGINS_FACT, withOrigin(api.noted().get(item.id)?.[ORIGINS_FACT], origin))
  }
}

/** The entity of an export that didn't resolve: a re-export of a type written {@link UNRESOLVED_TEXT}. */
function unresolvedEntity(api: Api, item: Export, site: TypeScript.Declaration, signature: string): Entity {
  const {entry} = item
  return {
    id: item.id,
    kind: ENTITY.export,
    label: item.name,
    data: {
      signature,
      package: entry.pkg.name,
      subpath: entry.subpath,
      contract: {declaration: 're-export', term: 're-export', visibility: 'public', type: {text: UNRESOLVED_TEXT}},
    },
    evidence: evidence(api.analysis.project, site),
    confidence: 'authoritative',
  }
}

/** What `metadata.analysis` says a syntax-first extraction read. */
const SYNTAX_FIRST_ANALYSIS =
  'TypeScript public exports read syntax first: declarations as written, the checker for inferred types and resolution, with types that did not resolve marked; implementation bodies and private members excluded'

/** The contract fact (in `contract.native`) that lists the types a declaration uses that didn't resolve (syntax first). */
export const UNRESOLVED_FACT = 'unresolved'

/** What reading syntax first leaves out, said in every syntax-first extraction. */
const SYNTAX_FIRST_LIMITATION =
  'Read syntax first: the project is not type-checked as a whole, so type errors in it neither fail the extraction nor are listed; declarations are written as their source writes them.'

/**
 * Syntax first: the extraction of what the stages drew, whatever the compiler says about the project. Only an entry
 * point that doesn't parse fails it. A declaration that uses a type that didn't resolve is drawn as it is written and
 * marked (`contract.native.unresolved`, the names, in text order), so a comparison never calls a change to it
 * compatible; one declared in a file that doesn't parse is marked too. Those, and every error the compiler reported (its
 * options', globals' and syntax's, since nothing is type-checked as a whole), are limitations.
 */
export function localized(api: Api, context: ApiContext): Warned<Extraction> {
  const {project} = api.analysis
  const root = project.root
  const relative = (file: string): string => slash(path.relative(root, native(file)))
  // What doesn't parse, by file, its first syntax error: an entry point fails the extraction; any other file marks what
  // it declares.
  const unparsed = new Map<string, TypeScript.Diagnostic>()
  for (const diagnostic of project.programs.flatMap(program => program.getSyntacticDiagnostics())) {
    const file = relative(diagnostic.file.fileName)
    if (!unparsed.has(file)) unparsed.set(file, diagnostic)
  }
  const brokenEntries = api.entries.filter(entry => unparsed.has(relative(entry.file)))
  if (brokenEntries.length) {
    const fatal = brokenEntries.flatMap(entry => unparsed.get(relative(entry.file)) ?? [])
    throw analysisFailure(project, fatal, true, [], fatal)
  }
  for (const entity of api.entities()) {
    const source = (entity.evidence ?? []).map(item => item.source).find(file => unparsed.has(file))
    const diagnostic = source === undefined ? undefined : unparsed.get(source)
    if (source !== undefined && diagnostic) {
      const {line} = attributed(root, diagnostic)
      api.mark(entity.id, [{name: `${source} doesn't parse`, file: path.join(root, source), line: line ?? 0}])
    }
  }
  const drawn = new Map(api.entities().map(entity => [entity.id, entity]))
  const marked = [...api.marked()].filter(([id]) => drawn.has(id))
  const facts = new Map<string, Record<string, Json>>([...api.noted()].map(([id, noted]) => [id, {...noted}]))
  for (const [id, items] of marked) {
    facts.set(id, {...facts.get(id), [UNRESOLVED_FACT]: [...new Set(items.map(item => item.name))].toSorted()})
  }
  for (const [id, recorded] of facts) {
    const entity = drawn.get(id)
    const contract = entity?.data?.contract
    if (!entity || typeof contract !== 'object' || contract === null || Array.isArray(contract)) continue
    const own = (contract as Record<string, Json>).native
    const nativeFacts = typeof own === 'object' && own !== null && !Array.isArray(own) ? own : {}
    entity.data = {...entity.data, contract: {...contract, native: {...nativeFacts, ...recorded}}}
  }
  const limitations = [...builtInLimitations(api), SYNTAX_FIRST_LIMITATION]
  const warnings: Diagnostic[] = []
  if (marked.length) {
    const places = marked.flatMap(([, items]) => items)
    limitations.push(unresolvedLimitation(root, marked.length, places))
    warnings.push(unresolvedWarning(root, marked.length, places))
  }
  if (project.errors.length) {
    process.stderr.write(`Warning: ${toleratedErrorsText(root, project.errors)}\n`)
    limitations.push(toleratedErrors(root, project.errors))
    warnings.push(toleratedWarning(root, project.errors))
  }
  return written(api, context, limitations, warnings, SYNTAX_FIRST_ANALYSIS)
}

/** Where unresolved types are, relative to the repository: `Name (src/index.ts:3)`, the first few. */
function unresolvedPlaces(root: string, places: readonly Unresolved[]): string {
  const where = (item: Unresolved): string => {
    const file = slash(path.relative(root, native(item.file)))
    return file.startsWith('../') ? '' : ` (${file}:${item.line})`
  }
  const unique = [...new Map(places.map(item => [`${item.file}:${item.line}:${item.name}`, item])).values()]
  return unique
    .toSorted((a, b) => textOrder(a.file, b.file) || a.line - b.line || textOrder(a.name, b.name))
    .slice(0, MAX_UNRESOLVED_LISTED)
    .map(item => `${code(item.name)}${where(item)}`)
    .join(', ')
}

/** How many declarations use types that didn't resolve. */
function unresolvedCount(count: number): string {
  return `${count} ${count === 1 ? 'declaration uses' : 'declarations use'} types that didn't resolve`
}

/** Declarations marked as using types that didn't resolve, as a limitation: how many, where, and what that misses. */
function unresolvedLimitation(root: string, count: number, places: readonly Unresolved[]): string {
  const where = `${unresolvedCount(count)}, each marked in \`contract.native.${UNRESOLVED_FACT}\`: ${unresolvedPlaces(root, places)}.`
  const misses = `Each is written as its declaration writes it, or \`${UNRESOLVED_TEXT}\` where its type is inferred, so a change to what it stands for isn't seen, and a comparison classifies a change to it \`unknown\`.`
  return `${where} ${misses} Install the dependencies, or run the steps that generate sources, to read them.`
}

/** Declarations marked as using types that didn't resolve, as a warning: how many, at the first. */
function unresolvedWarning(root: string, count: number, places: readonly Unresolved[]): Diagnostic {
  const [first] = [...places].toSorted((a, b) => textOrder(a.file, b.file) || a.line - b.line)
  const message = `${unresolvedCount(count)}; each is marked and written as declared`
  const file = first && slash(path.relative(root, native(first.file)))
  if (!first || file === undefined || file.startsWith('../')) return {message}
  else return {message: `${message}. The first is ${code(first.name)}`, path: file, line: first.line}
}
