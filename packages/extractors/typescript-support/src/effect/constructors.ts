import type ts from 'typescript'
import {unwrapped} from './provision.js'
import {declaredTag, requiresScope, symbolAt, type EffectOperation} from './types.js'

/**
 * The resource scope a Layer constructor ties what it acquires to: a scoped constructor by its name (`Layer.scoped`,
 * Effect 3), or one that closes its effect's scope (`Layer.effect`, Effect 4) given an effect that requires `Scope`.
 */
export function resourceScope(checker: ts.TypeChecker, constructor: EffectOperation, args: readonly ts.Expression[]): string | undefined {
  const {name, release} = constructor
  if (release.scopedConstructors.has(name)) return `Layer.${name}`
  if (release.scopeClosing.has(name) && args.some(arg => requiresScope(checker, arg))) return `Layer.${name} scoped`
  return undefined
}

/** The key of the tag a Layer constructor is given first, directly or curried (`Layer.succeed(Tag)(value)`). */
export function constructedTag(checker: ts.TypeChecker, constructor: EffectOperation, call: ts.CallExpression): string | undefined {
  if (!constructor.release.taggedConstructors.has(constructor.name)) return undefined
  const [tag] = call.arguments
  const declaration = tag && symbolAt(checker, unwrapped(tag))?.valueDeclaration
  return declaration ? declaredTag(checker, declaration)?.key : undefined
}
