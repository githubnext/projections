// The resolve hook register.cjs registers on Node versions without `module.registerHooks`.
let specifiers
let url

export function initialize(data) {
  ;({specifiers, url} = data)
}

export async function resolve(request, context, nextResolve) {
  return specifiers.includes(request) ? {url, shortCircuit: true} : nextResolve(request, context)
}
