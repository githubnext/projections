// Enums as code writes them: the checker spreads an enum into its members' literal types inside a union
// (`order?: AssetOrder` is `AssetOrder.Asc | AssetOrder.Desc | undefined`), and writes a member by its value.
import ts from 'typescript'
import {propertyKey} from './printing.js'

/** The enum an enum member's literal type belongs to, when the enum has more than that one member. */
export function enumOf(checker: ts.TypeChecker, value: ts.Type): ts.UnionType | undefined {
  if (!(value.flags & ts.TypeFlags.EnumLiteral) || value.isUnion()) return undefined
  const base = checker.getBaseTypeOfLiteralType(value)
  return base !== value && base.isUnion() ? base : undefined
}

/**
 * The enums among types, for an enum spelled by name (`spelled`: exported, say). An unexported enum's members keep
 * their values, which are its only record in the API.
 */
export function enumsOf(checker: ts.TypeChecker, spelled: (symbol: ts.Symbol) => boolean) {
  /** The enum a member's type belongs to, and its symbol, when it is spelled by name. */
  const named = (value: ts.Type): {owner: ts.UnionType; named: ts.Symbol} | undefined => {
    const owner = enumOf(checker, value)
    const symbol = owner && (owner.symbol as ts.Symbol | undefined)
    return owner && symbol && spelled(symbol) ? {owner, named: symbol} : undefined
  }
  return {
    /** A union's constituents with all the members of an enum spelled by name written as that enum. */
    constituents(types: readonly ts.Type[]): ts.Type[] {
      const owners = new Map<ts.Type, ts.UnionType>()
      for (const item of types) {
        const found = named(item)
        if (found) owners.set(item, found.owner)
      }
      const complete = new Set<ts.Type>([...new Set(owners.values())].filter(owner => owner.types.every(item => owners.has(item))))
      return [
        ...complete,
        ...types.filter(item => {
          const owner = owners.get(item)
          return !owner || !complete.has(owner)
        }),
      ]
    },
    /**
     * A member of an enum spelled by name: the enum, its symbol, and the member's key as code writes it, which is
     * `indexed` (`(typeof E)["a-b"]`) when it isn't an identifier.
     */
    member(value: ts.Type): {owner: ts.UnionType; named: ts.Symbol; key: string; indexed: boolean} | undefined {
      const found = named(value)
      const own = found && (value.symbol as ts.Symbol | undefined)
      if (!found || !own) return undefined
      const key = propertyKey(own)
      return {...found, key, indexed: key !== own.name}
    },
  }
}
