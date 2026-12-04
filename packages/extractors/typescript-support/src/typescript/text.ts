import path from 'node:path'
import ts from 'typescript'
import {memberName, modifiers, privateMember, uniqueSymbolName} from './symbols.js'

/** What a type's text is being rendered inside: the types and the declared symbols around it, outermost first. */
export type Trail = ReadonlySet<ts.Type | ts.Symbol>

/** Nested types rendered at most: deeper than this a type is spelled by name, or the checker's own text. */
const MAX_DEPTH = 24
/** Characters a declared type that has no public name may expand to; a longer one is spelled by name. */
export const EXPANSION_BUDGET = 320

/**
 * Renders types, signatures and members as stable declaration text. A type is spelled by name when it is exported,
 * comes from a declaration file, or is a type alias, interface, class or enum another package declares. One its own
 * package declares without exporting has no public name, so it is expanded, unless that would take more than
 * {@link EXPANSION_BUDGET} characters or it recurs inside its own expansion. Anonymous object types are expanded.
 * `local` says whether a source file belongs to the package whose API this is.
 */
export function typeText(checker: ts.TypeChecker, exported: Set<ts.Symbol>, local: (file: string) => boolean = () => true) {
  const DECLARED = ts.SymbolFlags.Interface | ts.SymbolFlags.Class | ts.SymbolFlags.TypeAlias | ts.SymbolFlags.Enum
  const typeParameters = (parameters: readonly ts.TypeParameterDeclaration[] | undefined, seen: Trail): string =>
    parameters?.length !== undefined && parameters.length > 0
      ? `<${parameters.map(parameter => `${parameter.name.text}${parameter.constraint ? ` extends ${type(checker.getTypeFromTypeNode(parameter.constraint), seen)}` : ''}${parameter.default ? ` = ${type(checker.getTypeFromTypeNode(parameter.default), seen)}` : ''}`).join(', ')}>`
      : ''
  const returns = (value: ts.Signature, seen: Trail = new Set()): string => {
    const predicate = checker.getTypePredicateOfSignature(value)
    return predicate
      ? `${predicate.kind === ts.TypePredicateKind.AssertsIdentifier || predicate.kind === ts.TypePredicateKind.AssertsThis ? 'asserts ' : ''}${predicate.kind === ts.TypePredicateKind.This || predicate.kind === ts.TypePredicateKind.AssertsThis ? 'this' : predicate.parameterName}${predicate.type ? ` is ${type(predicate.type, seen)}` : ''}`
      : type(checker.getReturnTypeOfSignature(value), seen)
  }
  const signature = (value: ts.Signature, seen: Trail = new Set()): string => {
    const declaration = signatureDeclaration(value)
    const parameters = [...(value.thisParameter ? [value.thisParameter] : []), ...value.getParameters()]
    const returnType = returns(value, seen)
    return `${typeParameters(declaration?.typeParameters, seen)}(${parameters
      .map(parameter => {
        const at = parameter.valueDeclaration ?? parameter.declarations?.[0] ?? declaration
        if (!at) return parameter.name
        const parameterDeclaration = ts.isParameter(at) ? at : undefined
        return `${parameterDeclaration?.dotDotDotToken ? '...' : ''}${parameter.name}${parameter.flags & ts.SymbolFlags.Optional || parameterDeclaration?.questionToken || parameterDeclaration?.initializer ? '?' : ''}: ${type(checker.getTypeOfSymbolAtLocation(parameter, at), seen)}`
      })
      .join(', ')}): ${returnType}`
  }
  const member = (symbol: ts.Symbol, seen: Trail = new Set()): string => {
    const at = symbol.valueDeclaration ?? symbol.declarations?.[0]
    // A mapped type's members are synthesized: they have a type but no declaration.
    const value = at ? checker.getTypeOfSymbolAtLocation(symbol, at) : checker.getTypeOfSymbol(symbol)
    const calls = value.getCallSignatures()
    const prefix = `${modifiers(symbol)} ${JSON.stringify(memberName(symbol))}${symbol.flags & ts.SymbolFlags.Optional ? '?' : ''}`.trim()
    return calls.length && symbol.flags & ts.SymbolFlags.Method
      ? calls.map(call => `${prefix}${signature(call, seen)}`).join('; ')
      : `${prefix}: ${type(value, seen)}`
  }
  const tuple = (value: ts.Type, next: Trail): string => {
    const reference = value as ts.TypeReference
    const target = reference.target as ts.TupleType
    return `${target.readonly ? 'readonly ' : ''}[${checker
      .getTypeArguments(reference)
      .map((argument, index) => {
        const flag = target.elementFlags[index] ?? ts.ElementFlags.Required
        return `${flag & (ts.ElementFlags.Rest | ts.ElementFlags.Variadic) ? '...' : ''}${type(argument, next)}${flag & ts.ElementFlags.Optional ? '?' : ''}${flag & ts.ElementFlags.Rest ? '[]' : ''}`
      })
      .join(', ')}]`
  }
  /** The declared symbol a type is spelled by, unless it is `expand`, the declaration being written out. */
  const declaredSymbol = (value: ts.Type, expand: ts.Symbol | undefined): ts.Symbol | undefined => {
    const named = value.aliasSymbol ?? symbolOf(value)
    return named && named !== expand && named.name !== '__type' && named.name !== '__object' ? named : undefined
  }
  const declaredIn = (symbol: ts.Symbol, test: (source: ts.SourceFile) => boolean): boolean =>
    (symbol.declarations ?? []).some(declaration => test(declaration.getSourceFile()))
  /** The symbol a type is always spelled by: exported, from a declaration file, or another package's declared type. */
  const nameOf = (value: ts.Type, expand: ts.Symbol | undefined): ts.Symbol | undefined => {
    const named = declaredSymbol(value, expand)
    return named &&
      (exported.has(named) ||
        declaredIn(named, source => source.isDeclarationFile) ||
        (named.flags & DECLARED && !declaredIn(named, source => local(source.fileName))))
      ? named
      : undefined
  }
  /** A type alias, interface, class or enum this package declares without exporting: expanded while it is short. */
  const unexported = (value: ts.Type, expand: ts.Symbol | undefined): ts.Symbol | undefined => {
    const named = declaredSymbol(value, expand)
    return named && named.flags & DECLARED ? named : undefined
  }
  const reference = (value: ts.Type, named: ts.Symbol, next: Trail, recurring = false): string => {
    // An alias takes its own arguments, never those of the type it stands for (`type Names = Array<string>`).
    const arguments_ =
      named === value.aliasSymbol
        ? (value.aliasTypeArguments ?? [])
        : value.flags & ts.TypeFlags.Object && (value as ts.ObjectType).objectFlags & ts.ObjectFlags.Reference
          ? checker.getTypeArguments(value as ts.TypeReference)
          : []
    // A recurring type's arguments that are recurring too (a type that is its own argument) are spelled by name alone.
    const argument = (item: ts.Type): string =>
      recurring && next.has(item) ? (item.aliasSymbol?.name ?? symbolOf(item)?.name ?? 'recursive') : type(item, next)
    return `${named.name}${arguments_.length ? `<${arguments_.map(argument).join(', ')}>` : ''}`
  }
  const object = (value: ts.Type, next: Trail): string => {
    const parts = value
      .getProperties()
      .filter(symbol => !privateMember(symbol))
      .map(symbol => member(symbol, next))
    parts.push(
      ...checker
        .getIndexInfosOfType(value)
        .map(info => `${info.isReadonly ? 'readonly ' : ''}[key: ${type(info.keyType, next)}]: ${type(info.type, next)}`),
    )
    // Property order is irrelevant, but overload order controls resolution and inference.
    const calls = value.getCallSignatures().map(call => signature(call, next))
    const constructs = value.getConstructSignatures().map(call => `new ${signature(call, next)}`)
    return `{ ${[...parts.toSorted(), ...calls, ...constructs].join('; ')} }`
  }
  // The compiler printer handles conditional/mapped/template-literal and primitive types.
  // It is tokenized to erase formatting; quoted import paths are normalized separately.
  const printed = (value: ts.Type): string =>
    checker
      .typeToString(value, undefined, ts.TypeFormatFlags.NoTruncation | ts.TypeFormatFlags.InTypeAlias)
      .replaceAll(
        /import\("([^"]+)"\)/gu,
        (_match, module: string) =>
          `import(${JSON.stringify(path.isAbsolute(module) ? path.basename(module).replace(/\.[cm]?[jt]sx?$/u, '') : module)})`,
      )
  /** An object type's members, or the checker's text for any other type (and for a mapped type, which it keeps whole). */
  const structure = (value: ts.Type, next: Trail): string =>
    value.flags & ts.TypeFlags.Object && !((value as ts.ObjectType).objectFlags & ts.ObjectFlags.Mapped)
      ? object(value, next)
      : printed(value)
  /**
   * A type's text. `seen` holds the types and declared symbols being rendered around it: a type or declaration that
   * recurs, as a generic's instantiations do (`Observable<Observable<T>>`), is spelled by name instead of expanded.
   */
  function type(value: ts.Type, seen: Trail = new Set(), expand?: ts.Symbol): string {
    const next = new Set(seen).add(value)
    if (seen.has(value)) {
      const named = value.aliasSymbol ?? symbolOf(value)
      return named ? reference(value, named, next, true) : 'recursive'
    }
    const unique = value.flags & ts.TypeFlags.UniqueESSymbol ? symbolOf(value) : undefined
    if (unique) return `typeof ${uniqueSymbolName(unique)}`
    // An alias names a union or intersection as well as an object: its name is what the declaration says.
    if (value.aliasSymbol) {
      const named = nameOf(value, expand)
      if (named) return reference(value, named, next)
    }
    if (value.isUnion()) {
      return value.types
        .map(item => type(item, next))
        .toSorted()
        .join(' | ')
    }
    if (value.isIntersection()) return value.types.map(item => type(item, next)).join(' & ')
    if (value.flags & ts.TypeFlags.TypeParameter) return symbolOf(value)?.name ?? 'unknown'
    if (value.flags & ts.TypeFlags.StringLiteral) return JSON.stringify((value as ts.StringLiteralType).value)
    if (value.flags & ts.TypeFlags.NumberLiteral) return String((value as ts.NumberLiteralType).value)
    if (checker.isTupleType(value)) return tuple(value, next)
    if (checker.isArrayType(value)) {
      return `Array<${checker
        .getTypeArguments(value as ts.TypeReference)
        .map(item => type(item, next))
        .join(', ')}>`
    }
    const named = nameOf(value, expand)
    if (named) return reference(value, named, next)
    const hidden = unexported(value, expand)
    if (hidden) {
      if (seen.has(hidden) || seen.size > MAX_DEPTH) return reference(value, hidden, next)
      const expanded = structure(value, new Set(next).add(hidden))
      return expanded.length > EXPANSION_BUDGET ? reference(value, hidden, next) : expanded
    }
    // The checker's text bounds its own depth.
    if (seen.size > MAX_DEPTH) return printed(value)
    const anonymous = value.flags & ts.TypeFlags.Object ? symbolOf(value) : undefined
    if (anonymous && seen.has(anonymous)) return printed(value)
    return structure(value, anonymous ? new Set(next).add(anonymous) : next)
  }
  return {type, signature, member, typeParameters, returns}
}

export type TypeText = ReturnType<typeof typeText>

/** A type's symbol: anonymous and primitive types have none, whatever the compiler's types say. */
export function symbolOf(value: ts.Type): ts.Symbol | undefined {
  return value.symbol
}

/** A signature's declaration: a synthetic signature (a default constructor's, a mapped type's) has none. */
export function signatureDeclaration(value: ts.Signature): ts.SignatureDeclaration | undefined {
  return value.getDeclaration()
}
