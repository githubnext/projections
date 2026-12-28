// What each drawn declaration's type is read from among the package's own declarations (see `Closure`), recorded where
// something didn't resolve or isn't there (docs/design/typescript-public-api-syntax-first.md#every-known-problem-case):
// syntax first, a declaration is marked with what those declarations name that didn't resolve, and, while ambient
// declarations are missing, with those wherever its type is inferred, as their overloads may decide it; and a marked
// one records a digest of all of them (`readFrom`). In either analysis, what they refer to that a missing declaration
// could add to joins what it reaches (`ambient`).
import type * as TypeScript from 'typescript'
import {
  Closure,
  computedWithin,
  INFERRED,
  inferredWithin,
  missingOwn,
  openReferences,
  readFrom,
  unresolvedIn,
  type Unresolved,
} from '@githubnext/projections-typescript-support/api'
import type {Api, Member} from './api.ts'
import {ANALYSIS} from './analysis.ts'
import {AMBIENT_FACT, missingAmbient, missingFor} from './ambient.ts'
import {READ_FROM_FACT, starsBehind} from './syntax-first-read-from.ts'

/**
 * How `metadata.missingAmbient` records a module only dependencies import for their names (`peer "sass"`, an optional
 * peer): it declares types of its own rather than adding to others', so what's inferred or computed isn't marked for it.
 */
const PEER = 'peer '

/**
 * The mark of a declaration whose type the checker computes (a conditional, an indexed access, a mapped type) from what
 * didn't resolve: the shape it has, its parameters included, isn't written, so the comparator trusts no break in it.
 */
export const COMPUTED = '<computed>'

/** The kind of declaration a member without a symbol is, by its contract's `declaration`. */
type Matches = (ts: typeof TypeScript, node: TypeScript.Node) => boolean
const UNNAMED: Readonly<Record<string, Matches>> = {
  constructor: (ts: typeof TypeScript, node: TypeScript.Node) => ts.isConstructorDeclaration(node),
  call: (ts: typeof TypeScript, node: TypeScript.Node) => ts.isCallSignatureDeclaration(node),
  construct: (ts: typeof TypeScript, node: TypeScript.Node) => ts.isConstructSignatureDeclaration(node),
  index: (ts: typeof TypeScript, node: TypeScript.Node) => ts.isIndexSignatureDeclaration(node),
}

/** A member's declarations: its symbol's, else its container's signatures of its kind, inherited ones too, or keyed as its label writes. */
function memberNodes(
  api: Api,
  member: Member,
  container: readonly TypeScript.Declaration[],
  checker: TypeScript.TypeChecker,
  symbol: TypeScript.Symbol,
): TypeScript.Node[] {
  if (member.symbol) return [...(member.symbol.declarations ?? [])]
  const ts = api.analysis.compiler
  const contract = member.entity.data?.contract
  const kind = typeof contract === 'object' && contract !== null && !Array.isArray(contract) ? contract.declaration : undefined
  const elements = container.flatMap(item => (ts.isClassLike(item) || ts.isInterfaceDeclaration(item) ? [...item.members] : []))
  const matches = typeof kind === 'string' ? UNNAMED[kind] : undefined
  if (matches) {
    const signatures = typeof kind === 'string' ? signatureNodes(checker, symbol, kind) : []
    return [...new Set([...elements.filter(element => matches(ts, element)), ...signatures])]
  }
  // A key written with spaces (`[ key ]`) is the one its label writes without them.
  const unspaced = (text: string): string => text.replaceAll(/\s/gu, '')
  return elements.filter(element => element.name !== undefined && unspaced(element.name.getText()) === unspaced(member.entity.label))
}

/**
 * The declarations of a container's signatures of a kind, as the checker gives them, a base's included (`constructor`
 * for a class that declares none, a base interface's call, construct and index signatures).
 */
function signatureNodes(checker: TypeScript.TypeChecker, symbol: TypeScript.Symbol, kind: string): TypeScript.Node[] {
  const [at] = symbol.declarations ?? []
  if (at === undefined) return []
  const instance = checker.getDeclaredTypeOfSymbol(symbol)
  const declared = (signatures: readonly TypeScript.Signature[]): TypeScript.Node[] =>
    signatures.flatMap(signature => (signature.declaration === undefined ? [] : [signature.declaration]))
  if (kind === 'constructor') return declared(checker.getTypeOfSymbolAtLocation(symbol, at).getConstructSignatures())
  else if (kind === 'call') return declared(instance.getCallSignatures())
  else if (kind === 'construct') return declared(instance.getConstructSignatures())
  else if (kind === 'index') return checker.getIndexInfosOfType(instance).flatMap(info => (info.declaration ? [info.declaration] : []))
  else return []
}

/**
 * An export's declarations as its type is read: a class's or interface's heritage and type parameters (its members are
 * their own), any other's declarations.
 */
function exportNodes(api: Api, declarations: readonly TypeScript.Declaration[]): TypeScript.Node[] {
  const ts = api.analysis.compiler
  return declarations.flatMap<TypeScript.Node>(declaration =>
    ts.isClassLike(declaration) || ts.isInterfaceDeclaration(declaration)
      ? [...(declaration.heritageClauses ?? []), ...(declaration.typeParameters ?? [])]
      : [declaration],
  )
}

/** Record, for each drawn entity, what its type is read from (see the file's comment). */
export function noteClosures(api: Api): void {
  const missing = missingAmbient(api)
  const syntaxFirst = api.analysis.mode === ANALYSIS.syntaxFirst
  // Syntax first, a name that didn't resolve may be anywhere a type is read from (`normalize(missing)`), so it's read.
  if (!syntaxFirst && !missing.length) return
  const closures = new Map<TypeScript.TypeChecker, Closure>()
  const root = api.analysis.project.root
  // Closures share most of their declarations, so what each holds is looked at once per checker.
  const unresolvedOf = cached((checker, node) => unresolvedIn(checker, node, undefined, true))
  const computesIn = cached((_checker, node) => (computedWithin([node]) ? [node] : []))
  const computes = (checker: TypeScript.TypeChecker, nodes: Iterable<TypeScript.Node>): boolean =>
    [...nodes].some(node => computesIn(checker, node).length > 0)
  const openOf = new Map<boolean, ReturnType<typeof cached<string>>>()
  const references = (checker: TypeScript.TypeChecker, nodes: Iterable<TypeScript.Node>, own: boolean): string[] => {
    const of = openOf.get(own) ?? cached((at, node) => openReferences(at, [node], own))
    openOf.set(own, of)
    return [...new Set([...nodes].flatMap(node => of(checker, node)))].toSorted()
  }
  const record = (id: string, checker: TypeScript.TypeChecker, nodes: readonly TypeScript.Node[]): void => {
    const [first] = nodes
    if (first === undefined) return
    const closure = closures.get(checker) ?? new Closure(checker)
    closures.set(checker, closure)
    const {own: read, dependencies} = closure.reads(nodes)
    const lacking = missingFor(api, checker)
    const own = missingOwn(lacking)
    const inferred = inferredWithin(read)
    if (syntaxFirst) {
      api.mark(
        id,
        [...read, ...dependencies].flatMap(node => unresolvedOf(checker, node)),
      )
      // What the checker computes, under what's missing, may not be what it would compute with it, though both are.
      const augmenting = lacking.filter(name => !name.startsWith(PEER))
      // A computation reaches what's open through any alias or argument, so any in what it reads counts.
      const computedOpen = (): boolean => computes(checker, read) && references(checker, read, own).length > 0
      if (augmenting.length && (inferred || computedOpen())) {
        api.mark(
          id,
          augmenting.map(name => placed(first, name)),
        )
      }
      // A computed or inferred type's shape (a callable's parameters, from the overload a call picked) is the checker's,
      // not written, so no break in it stands.
      if (api.marked().has(id) && shapedByItsType(api, first) && (inferred || computes(checker, [...read, ...dependencies]))) {
        api.mark(id, [placed(first, COMPUTED)])
      }
      // What its imports ask a local barrel for may come through the barrel's `export *`, so those are read too.
      const behind = [...read].flatMap(node => starsBehind(api.analysis.compiler, checker, node))
      if (api.marked().has(id)) api.note(id, READ_FROM_FACT, readFrom(checker, [...read, ...behind], root))
    }
    if (lacking.length) {
      const reached = [...references(checker, read, own), ...(inferred ? [INFERRED] : [])]
      const known = api.noted().get(id)?.[AMBIENT_FACT]
      const merged = [
        ...new Set([...(Array.isArray(known) ? known.filter((item): item is string => typeof item === 'string') : []), ...reached]),
      ]
      api.note(id, AMBIENT_FACT, merged.toSorted())
    }
  }
  for (const {exported, entity} of api.declarations()) {
    const declarations = exported.symbol.declarations ?? [exported.declaration]
    record(entity.id, exported.checker, exportNodes(api, declarations))
    for (const member of api.members(entity.id)) {
      record(member.entity.id, exported.checker, memberNodes(api, member, declarations, exported.checker, exported.symbol))
    }
  }
}

/** Whether a declaration's shape is the type it's given (a variable's, a property's), not its own syntax's (a function's, a container's). */
function shapedByItsType(api: Api, node: TypeScript.Node): boolean {
  const ts = api.analysis.compiler
  return !ts.isFunctionLike(node) && !ts.isHeritageClause(node) && !ts.isTypeParameterDeclaration(node)
}

/** `of`, remembered for each checker and node. */
function cached<T>(
  of: (checker: TypeScript.TypeChecker, node: TypeScript.Node) => readonly T[],
): (checker: TypeScript.TypeChecker, node: TypeScript.Node) => readonly T[] {
  const known = new WeakMap<TypeScript.TypeChecker, Map<TypeScript.Node, readonly T[]>>()
  return (checker, node) => {
    const nodes = known.get(checker) ?? new Map<TypeScript.Node, readonly T[]>()
    known.set(checker, nodes)
    const found = nodes.get(node) ?? of(checker, node)
    nodes.set(node, found)
    return found
  }
}

/** Where a node is written, recorded by `name`. */
function placed(node: TypeScript.Node, name: string): Unresolved {
  const source = node.getSourceFile()
  return {name, file: source.fileName, line: source.getLineAndCharacterOfPosition(node.getStart(source)).line + 1}
}
