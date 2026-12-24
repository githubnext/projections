import type * as TypeScript from 'typescript'

let loaded: typeof TypeScript | undefined

/**
 * Where every name is looked up before a compiler is loaded, and any the loaded one lacks: an error that says so,
 * rather than an `undefined` that fails later.
 */
const unloaded = new Proxy<object>(
  {},
  {
    get(_target, key) {
      if (!loaded) throw new Error('The repository TypeScript compiler has not been loaded')
      return Reflect.get(loaded, key) as unknown
    },
  },
)

/**
 * The helper bundle substitutes this module for `typescript`, so the extractor
 * source keeps typing against the compiler API while every call reaches the
 * examined repository's installation, loaded only once its location is known.
 * Its exports are copied here once selected: they're read on every node a
 * printer visits, and a plain property is far cheaper to read than a proxy's.
 */
const compiler = {} as typeof TypeScript
Object.setPrototypeOf(compiler, unloaded)

/** Selects the repository's own compiler for every later `typescript` use in this helper. */
export function selectTypeScript(module: typeof TypeScript): void {
  if (loaded === module) return
  loaded = module
  for (const key of Object.keys(compiler)) Reflect.deleteProperty(compiler, key)
  for (const key of Object.keys(module)) {
    // Defined as its own, not set: setting would ask the prototype, the proxy, first.
    Object.defineProperty(compiler, key, {value: Reflect.get(module, key), writable: true, enumerable: true, configurable: true})
  }
}

export default compiler
