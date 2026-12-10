// Types as the source names them: the checker flattens a union an alias names into the unions around it, and fills in
// the type arguments a reference leaves out with their parameters' defaults. Both are recovered here, so a signature
// writes `children: ReactElement` as its declaration does, not the 400 characters its defaults expand to.
import ts from 'typescript'

/**
 * A union's constituents with each union an alias spelled by name stands for kept whole (`string |
 * JSXElementConstructor<any>`, not the call and construct signatures it stands for). The checker flattens nested
 * unions, but records the named ones it flattened as the union's origin; any other union in it is flattened.
 */
export function namedConstituents(value: ts.UnionType, spelled: (symbol: ts.Symbol) => boolean): ts.Type[] {
  // Each union is recovered once, however many of the unions around it name it.
  const recovered = new Map<ts.UnionType, ts.Type[]>()
  const recover = (union: ts.UnionType): ts.Type[] => {
    const known = recovered.get(union)
    if (known) return known
    const origin = originOf(union)
    const flattened = origin
      ? origin.types.flatMap(item => {
          if (!item.isUnion()) return [item]
          return item.aliasSymbol && spelled(item.aliasSymbol) ? [item] : recover(item)
        })
      : [...union.types]
    // Unions flattened from overlapping aliases (`A | B`, both holding `true`) give a constituent once, as the checker's do.
    const constituents = [...new Set(flattened)]
    recovered.set(union, constituents)
    return constituents
  }
  return recover(value)
}

/** The union a union was written as, before the checker flattened the named unions in it, when it had any. */
function originOf(value: ts.UnionType): ts.UnionType | undefined {
  const origin: unknown = Reflect.get(value, 'origin')
  return isUnion(origin) ? origin : undefined
}

/** Whether a value is a union type: an origin is a bare type, which a union's flags alone tell apart. */
function isUnion(value: unknown): value is ts.UnionType {
  return value instanceof Object && 'flags' in value && typeof value.flags === 'number' && (value.flags & ts.TypeFlags.Union) !== 0
}

/**
 * A reference's type arguments without the trailing ones equal to their parameters' defaults, as the source leaves
 * them out (`ReactElement`, not `ReactElement<unknown, string | JSXElementConstructor<any>>`). The checker gives a
 * reference written with an argument equal to its default the same type as one leaving it out, so both are written
 * without it. See `isDefault` for when an argument is its default.
 */
export function withoutDefaults(
  checker: ts.TypeChecker,
  arguments_: readonly ts.Type[],
  parameters: readonly ts.Type[],
): readonly ts.Type[] {
  let length = arguments_.length
  while (length > 0 && isDefault(checker, arguments_, parameters, length - 1)) length -= 1
  return arguments_.slice(0, length)
}

/**
 * Whether an argument is its parameter's default. A default naming an earlier parameter (`B = A`) is that parameter's
 * argument. Any other default depending on the parameters (`B = Box<A>`) is kept, since inside the declaration the
 * same text means something else (`Pair<string, A>` isn't `Pair<string>`), and an independent one is its own type.
 */
function isDefault(checker: ts.TypeChecker, arguments_: readonly ts.Type[], parameters: readonly ts.Type[], index: number): boolean {
  const parameter = parameters[index]
  const fallback = defaultNode(parameter)
  if (!parameter || !fallback) return false
  const resolved = checker.getTypeFromTypeNode(fallback)
  const earlier = parameters.indexOf(resolved)
  if (ts.isTypeReferenceNode(fallback) && earlier >= 0) return earlier < index && arguments_[earlier] === arguments_[index]
  if (dependsOn(checker, fallback, parameters)) return false
  return checker.getDefaultFromTypeParameter(parameter) === arguments_[index]
}

/**
 * A type parameter's default as a declaration of it writes one: merged declarations may give it in any of them
 * (`interface Box<T> {}` then `interface Box<T = string> {}`).
 */
function defaultNode(parameter: ts.Type | undefined): ts.TypeNode | undefined {
  const symbol: ts.Symbol | undefined = parameter?.symbol
  return symbol?.declarations?.filter(ts.isTypeParameterDeclaration).find(declaration => declaration.default)?.default
}

/** Whether a type node names any of the parameters. */
function dependsOn(checker: ts.TypeChecker, node: ts.Node, parameters: readonly ts.Type[]): boolean {
  if (ts.isTypeReferenceNode(node) && parameters.includes(checker.getTypeFromTypeNode(node))) return true
  return ts.forEachChild(node, child => dependsOn(checker, child, parameters) || undefined) ?? false
}

/**
 * The type parameters a reference's arguments are for: an alias's own, or those of the generic interface or class it
 * instantiates. Nothing when they can't be told, and the arguments are then written as they are.
 */
export function parametersOf(checker: ts.TypeChecker, value: ts.Type, named: ts.Symbol): readonly ts.Type[] {
  if (named === value.aliasSymbol) {
    const declaration = named.declarations?.find(ts.isTypeAliasDeclaration)
    return (declaration?.typeParameters ?? []).map(parameter => checker.getTypeAtLocation(parameter))
  }
  const declared = checker.getDeclaredTypeOfSymbol(named)
  return declared.isClassOrInterface() ? (declared.typeParameters ?? []) : []
}
