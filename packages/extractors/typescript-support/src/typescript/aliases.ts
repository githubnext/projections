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
  const origin = originOf(value)
  if (!origin) return [...value.types]
  return origin.types.flatMap(item => {
    if (!item.isUnion()) return [item]
    return item.aliasSymbol && spelled(item.aliasSymbol) ? [item] : namedConstituents(item, spelled)
  })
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
 * them out (`ReactElement`, not `ReactElement<unknown, string | JSXElementConstructor<any>>`). An argument equals its
 * default when it is the default's type, or, for a default naming an earlier parameter (`B = A`), that parameter's
 * argument. An argument a default depends on otherwise is kept, as it can't be told apart from one written.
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

function isDefault(checker: ts.TypeChecker, arguments_: readonly ts.Type[], parameters: readonly ts.Type[], index: number): boolean {
  const parameter = parameters[index]
  const fallback = parameter && checker.getDefaultFromTypeParameter(parameter)
  if (!fallback) return false
  if (fallback === arguments_[index]) return true
  const earlier = parameters.indexOf(fallback)
  return earlier >= 0 && earlier < index && arguments_[earlier] === arguments_[index]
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
