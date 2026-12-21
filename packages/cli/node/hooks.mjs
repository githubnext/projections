// The resolve hook register.cjs registers on Node versions without `module.registerHooks`.
let specifiers
let url
let missing

export function initialize(data) {
  ;({specifiers, url, missing} = data)
}

export async function resolve(request, context, nextResolve) {
  if (!specifiers.includes(request)) return nextResolve(request, context)
  try {
    return await nextResolve(request, context)
  } catch (error) {
    if (missing.includes(error?.code)) return {url, shortCircuit: true}
    throw error
  }
}
