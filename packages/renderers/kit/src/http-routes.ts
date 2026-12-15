// HTTP routes as labels name them, a request method then a path (`GET /api/cart`), for `HttpRoute` and renderers.

/**
 * The request methods a route names (`parseHttpRoute`), and `ANY`, a route that answers every method (Rails' `via: :all`,
 * a mount or a Phoenix `forward`).
 */
export const httpMethods = ['GET', 'HEAD', 'POST', 'PUT', 'PATCH', 'DELETE', 'OPTIONS', 'TRACE', 'CONNECT', 'ANY'] as const

/** Between the methods of a route several share, as Rails writes one (`POST|PUT /webhooks/:provider`). */
export const httpMethodSeparator = '|'

const routeLabel = /^(?<method>[A-Z]+(?:\|[A-Z]+)*) (?<path>\S.*)$/u
const knownMethods: ReadonlySet<string> = new Set(httpMethods)

/** The methods of a route's method: one (`GET`), or each of several it shares (`POST|PUT`). */
export function httpMethodsOf(method: string): string[] {
  return method.split(httpMethodSeparator)
}

/**
 * A route's label split into its method and path (`GET /api/cart`, or `POST|PUT /webhooks` for a route several methods
 * share), or nothing when it doesn't start with known methods and a space.
 */
export function parseHttpRoute(label: string): {method: string; path: string} | undefined {
  const {method, path} = routeLabel.exec(label)?.groups ?? {}
  if (method === undefined || path === undefined || !httpMethodsOf(method).every(each => knownMethods.has(each))) return undefined
  return {method, path}
}
