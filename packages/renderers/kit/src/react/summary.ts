import {useEffect, useState} from 'react'
import type {SummaryNouns} from '@githubnext/projections-renderer-sdk/presentation'

/** Each function a noun object holds (a kind's `distinct` key), numbered once, so its identity is part of the key. */
const functionIds = new WeakMap<object, number>()
let nextFunctionId = 0
const functionId = (value: object) => {
  let id = functionIds.get(value)
  if (id === undefined) functionIds.set(value, (id = nextFunctionId++))
  return id
}

/**
 * Names the renderer's kinds in the host's summary bar (`RendererProps.declareNouns`): `{package: {singular:
 * 'workspace', plural: 'workspaces'}}`, `false` to leave a kind out, `{noun, distinct}` to count it by key. The kinds an object lists come first, in its
 * order. Pass a stable value (memoize a function); `undefined` returns to `MountOptions.nouns`.
 */
export function useSummaryNouns(declare: (nouns: SummaryNouns | undefined) => void, nouns: SummaryNouns | undefined): void {
  // The nouns as they were when their value last changed, so an equal object passed again declares nothing.
  const key = nounsKey(nouns)
  const [declared, setDeclared] = useState({key, nouns})
  if (declared.key !== key) setDeclared({key, nouns})
  useEffect(() => {
    declare(declared.nouns)
  }, [declare, declared])
}

/**
 * What tells one value of nouns from another: a function itself, else the object's JSON, in which a kind counted by
 * key with another function is another value.
 */
export function nounsKey(nouns: SummaryNouns | undefined): SummaryNouns | string {
  if (typeof nouns === 'function') return nouns
  return JSON.stringify(nouns ?? null, (_name, value: unknown) => (typeof value === 'function' ? `function:${functionId(value)}` : value))
}
