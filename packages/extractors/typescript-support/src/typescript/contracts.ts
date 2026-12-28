import ts from 'typescript'
import type {Json} from '../types.js'
import {arrayKind, type ArrayKind} from './arrays.js'
import {signatureDeclaration, typeText, type TypeText} from './text.js'
import type {UntypedModule} from './untyped.js'
import {annotation, unwrap} from './written.js'
import {textOrder} from './printing.js'
import {unresolvedType} from './errors.js'

/** api/v0 contract facts without the ones that are false or empty, which mean the same as absent ones. */
export function facts(values: Record<string, Json | undefined>): Json {
  return Object.fromEntries(
    Object.entries(values).filter(
      ([, value]) =>
        value !== undefined &&
        value !== false &&
        !(Array.isArray(value) && !value.length) &&
        !(typeof value === 'object' && value !== null && !Array.isArray(value) && !Object.keys(value).length),
    ),
  ) as Json
}

/** A declaration's kind in api/v0 terms, TypeScript's own word for it, and who can use it: `public` unless a member says otherwise. */
export function apiKind(term: string): {declaration: string; term: string; visibility: string} {
  return {declaration: term === 'namespace' ? 'module' : term, term, visibility: 'public'}
}

/**
 * A constant's value, as TypeScript writes it (`"1.2.3"`, `42`), when its type is a string or number literal, as a
 * `const` initialized with one is: the api/v0 `value` fact, so a release that only moves a version constant can be told
 * apart (`presentation.versionAttributes`). None for any other type, an enum member's included.
 */
export function literalValue(value: ts.Type): string | undefined {
  if (value.flags & ts.TypeFlags.EnumLiteral) return undefined
  if (value.isStringLiteral()) return JSON.stringify(value.value)
  if (value.isNumberLiteral()) return String(value.value)
  return undefined
}

/** The primitive a constituent is, or a literal widens to; enum literals are not widened. */
function primitive(value: ts.Type): string | undefined {
  const flags = value.flags
  if (flags & ts.TypeFlags.EnumLiteral) return undefined
  if (flags & (ts.TypeFlags.String | ts.TypeFlags.StringLiteral)) return 'string'
  if (flags & (ts.TypeFlags.Number | ts.TypeFlags.NumberLiteral)) return 'number'
  if (flags & (ts.TypeFlags.Boolean | ts.TypeFlags.BooleanLiteral)) return 'boolean'
  if (flags & (ts.TypeFlags.BigInt | ts.TypeFlags.BigIntLiteral)) return 'bigint'
  if (flags & (ts.TypeFlags.ESSymbol | ts.TypeFlags.UniqueESSymbol)) return 'symbol'
  if (flags & ts.TypeFlags.Null) return 'null'
  if (flags & ts.TypeFlags.Undefined) return 'undefined'
  if (flags & ts.TypeFlags.Void) return 'void'
  return undefined
}

/** Types and signatures as the api/v0 contract facts compatibility compares. */
export function typeFacts(checker: ts.TypeChecker, text: TypeText) {
  const {type, returns} = text
  /** One constituent: its text, the primitive it is or widens to, and the language's own array it is. */
  const constituent = (value: ts.Type, expand?: ts.Symbol): {text: string; primitive?: string; array?: ArrayKind} => {
    const kind = primitive(value)
    const printed = type(value, new Set(), expand)
    // Only an array written as one (`Array<E>`, `ReadonlyArray<E>`, its elements in the text) is marked: the text is its
    // alias written out, as the printer writes an alias it doesn't spell by name. One spelled by an alias's name is
    // judged where the alias is declared.
    const array = arrayKind(checker, value)
    const written =
      array !== undefined &&
      (value.aliasSymbol === undefined || value.aliasSymbol === expand || printed === type(value, new Set(), value.aliasSymbol))
    return {text: printed, ...(kind ? {primitive: kind} : {}), ...(written ? {array} : {})}
  }
  /** A type a declaration writes by reference (`ClientOptions['options']`), as its signature writes it, and its members. */
  const writtenFact = (node: ts.TypeNode): Json | undefined => {
    const written = text.written(node, new Set())
    if (written === undefined) return undefined
    const whole = unwrap(node)
    // A member written by reference is opaque: what it resolves to (its primitive) changes with its target.
    const union = (ts.isUnionTypeNode(whole) ? whole.types : [whole])
      .map(member => {
        const reference = text.written(member, new Set())
        if (reference !== undefined) return {text: reference}
        return constituent(checker.getTypeFromTypeNode(member))
      })
      .toSorted((a, b) => textOrder(a.text, b.text))
    return {text: written, union}
  }
  /** A type's union constituents as the checker gives them. */
  const checkerUnion = (value: ts.Type, expand?: ts.Symbol): ReturnType<typeof constituent>[] => {
    // As signatures write them: an enum spelled by name is one constituent, so a member added to it changes it alone.
    const constituents = value.isUnion() ? text.constituents(value.types) : [value]
    // A type alias's one constituent is the type it names, written out as its text is, not by the alias's name.
    const alias = !value.isUnion() && expand !== undefined && (expand.flags & ts.SymbolFlags.TypeAlias) !== 0
    return constituents.map(item => constituent(item, alias ? expand : undefined)).toSorted((a, b) => textOrder(a.text, b.text))
  }
  /** A type as the checker gives it: its text and its union constituents. */
  const checkerFact = (value: ts.Type, expand?: ts.Symbol): {text: string; union: ReturnType<typeof constituent>[]} => {
    const union = checkerUnion(value, expand)
    return {text: type(value, new Set(), expand), union}
  }
  /**
   * Syntax first: the type a declaration writes (`node`) as it writes it. Its constituents are the checker's, which
   * compatibility judges, unless a name in it didn't resolve: then each of the union the declaration writes, as written,
   * with what the checker knows of those that resolved (their primitive and array kind). Nothing for an annotation the
   * checker writes (see `syntaxWrittenOf`).
   */
  const syntaxFact = (value: ts.Type, expand: ts.Symbol | undefined, node: ts.TypeNode): Json | undefined => {
    const {value: written, unresolved} = text.collect(() => text.written(node, new Set()))
    if (written === undefined) return undefined
    // The text is the declaration's; only the checker's constituents are needed.
    if (!unresolved.length) return {text: written, union: checkerUnion(value, expand)}
    const whole = unwrap(node)
    const union = (ts.isUnionTypeNode(whole) ? whole.types : [whole])
      .map(member => {
        const memberText = text.written(member, new Set()) ?? written
        const memberType = checker.getTypeFromTypeNode(member)
        if (unresolvedType(memberType)) return {text: memberText}
        return {...text.quietly(() => constituent(memberType)), text: memberText}
      })
      .toSorted((a, b) => textOrder(a.text, b.text))
    return {text: written, union}
  }
  /**
   * A type as compatibility compares it: the checker's text and its union constituents, or, for the type a declaration
   * writes (`node`) by reference, that reference; syntax first, the type it writes (`syntaxFact`).
   */
  const fact = (value: ts.Type, expand?: ts.Symbol, node?: ts.TypeNode): Json => {
    const syntax = text.syntaxFirst && node ? syntaxFact(value, expand, node) : undefined
    if (syntax !== undefined) return syntax
    const written = node && !text.syntaxFirst ? writtenFact(node) : undefined
    if (written !== undefined) return written
    return checkerFact(value, expand)
  }
  const textFact = (written: string): Json => ({text: written, union: [{text: written}]})
  /**
   * A constraint's or default's type as compatibility compares it: as the checker gives it, as the checked analysis
   * writes it, so the same type spelled two ways (an alias and what it names) compares the same; syntax first, as written
   * where a name in it didn't resolve.
   */
  const named = (node: ts.TypeNode): string => {
    const checked = (): string => type(checker.getTypeFromTypeNode(node), new Set())
    if (!text.syntaxFirst) return text.written(node, new Set()) ?? checked()
    const {value: written, unresolved} = text.collect(() => text.written(node, new Set()))
    if (written !== undefined && unresolved.length) return written
    else return checked()
  }
  /**
   * Generic parameters as api/v0 contract facts: each name, its constraint and its default, which merged declarations
   * may give in any of them (`interface Box<T> {}` then `interface Box<T = string> {}`).
   */
  const typeParameterFacts = (parameters: readonly ts.TypeParameterDeclaration[] | undefined): Json[] =>
    (parameters ?? []).map(parameter => {
      const declarations = (checker.getTypeAtLocation(parameter).symbol as ts.Symbol | undefined)?.declarations
      const merged = declarations?.filter(ts.isTypeParameterDeclaration) ?? [parameter]
      const constraint = merged.find(declaration => declaration.constraint)?.constraint
      const fallback = merged.find(declaration => declaration.default)?.default
      return {
        name: parameter.name.text,
        constraints: constraint ? [named(constraint)] : [],
        ...(fallback ? {default: named(fallback)} : {}),
      }
    })
  /** One call signature's parameters and return type, for callers. */
  const declaredSignatureFact = (value: ts.Signature, declaration: ts.SignatureDeclaration | undefined): Json => {
    const predicate = checker.getTypePredicateOfSignature(value)
    const generics = typeParameterFacts(declaration?.typeParameters)
    return {
      parameters: value.getParameters().map(parameter => {
        const at = parameter.valueDeclaration ?? parameter.declarations?.[0] ?? declaration
        const parameterDeclaration = at && ts.isParameter(at) ? at : undefined
        return {
          name: parameter.name,
          type: at
            ? text.within(at, () => fact(checker.getTypeOfSymbolAtLocation(parameter, at), undefined, annotation(at)))
            : textFact('unknown'),
          optional:
            (parameter.flags & ts.SymbolFlags.Optional) !== 0 ||
            parameterDeclaration?.questionToken !== undefined ||
            parameterDeclaration?.initializer !== undefined,
          variadic: Boolean(parameterDeclaration?.dotDotDotToken),
          passing: 'value',
        }
      }),
      returns: predicate ? textFact(returns(value)) : fact(checker.getReturnTypeOfSignature(value), undefined, annotation(declaration)),
      ...(generics.length ? {typeParameters: generics} : {}),
    }
  }
  const signatureFact = (value: ts.Signature): Json => {
    const declaration = signatureDeclaration(value)
    return text.within(declaration, () => text.withTypeParameters(declaration, () => declaredSignatureFact(value, declaration)))
  }
  return {fact, textFact, signatureFact, typeParameterFacts}
}

/**
 * Declaration text and contract facts for the types `checker` sees; `local` says which files are the API's own package,
 * `qualified` names namespace members by their namespace, and `untyped` which module specifiers resolved to JavaScript
 * the compiler types as an implicit `any`. `syntaxFirst` writes annotations from their syntax (see `typeText`), and
 * `names` the names the entry points export symbols by, and `read` a file's text as the compiler read it.
 */
export function renderer(
  checker: ts.TypeChecker,
  exported: Set<ts.Symbol>,
  local?: (file: string) => boolean,
  qualified?: ReadonlyMap<ts.Symbol, string>,
  untyped?: UntypedModule,
  syntaxFirst = false,
  names?: ReadonlyMap<ts.Symbol, string>,
  read?: (fileName: string) => string | undefined,
) {
  const text = typeText(checker, exported, local, qualified, untyped, syntaxFirst, names, read)
  return {...text, ...typeFacts(checker, text)}
}

/** Declaration text and contract facts for one checker's types, with the unresolved types and named files it met. */
export type Renderer = ReturnType<typeof renderer>
