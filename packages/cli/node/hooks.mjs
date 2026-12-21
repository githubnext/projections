// The resolve hook register.cjs registers on Node versions without `module.registerHooks`, and the same rule: the
// installed package first, and the bundled module only when the project has none.
let specifiers
let url
let missing

export function initialize(data) {
  ;({specifiers, url, missing} = data)
}

/** Whether `request` failed with `error` because its package isn't installed at all, not because it is broken. */
async function absent(error, request, context, nextResolve) {
  if (!missing.includes(error?.code)) return false
  try {
    await nextResolve(`${request.slice(0, request.lastIndexOf('/'))}/package.json`, context)
  } catch (probe) {
    // A package that doesn't export its package.json is still installed.
    return missing.includes(probe?.code)
  }
  return false
}

export async function resolve(request, context, nextResolve) {
  if (!specifiers.includes(request)) return nextResolve(request, context)
  try {
    return await nextResolve(request, context)
  } catch (error) {
    if (await absent(error, request, context, nextResolve)) return {url, shortCircuit: true}
    throw error
  }
}
