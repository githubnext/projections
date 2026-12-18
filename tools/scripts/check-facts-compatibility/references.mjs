// `$ref` resolution for the facts compatibility gate. A kind's schema refers to schemas this repository publishes
// (`facts/v0.json#/$defs/id`, `api/v0.json#/$defs/contract`) and to its own `$defs`; the comparator follows each
// reference into the schema it names, in the same revision as the schema that refers to it, so a change to a shared
// definition is compared as a change to every kind that uses it.

/** Where this repository's schemas are published; each one's file is at the same path under `schemaDirectory`. */
export const schemaHost = 'https://schemas.projections.githubnext.com/'
export const schemaDirectory = 'packages/schemas/schemas'

/** The repository path of a published schema's URL (`facts/v0.json`), or undefined for one published elsewhere. */
export function schemaPath(url) {
  return url.startsWith(schemaHost) ? `${schemaDirectory}/${url.slice(schemaHost.length)}` : undefined
}

/** `schema` with each `$ref` made absolute against `base` (its document's `$id`), so it resolves wherever it is used. */
function absolute(schema, base) {
  if (Array.isArray(schema)) return schema.map(item => absolute(item, base))
  if (typeof schema !== 'object' || schema === null) return schema
  return Object.fromEntries(
    Object.entries(schema).map(([key, value]) => [
      key,
      key === '$ref' && typeof value === 'string' ? new URL(value, base).href : absolute(value, base),
    ]),
  )
}

/** The value at a JSON pointer's fragment (`/$defs/id`, percent-encoded) in `document`, or undefined. */
function pointed(document, fragment) {
  const names = fragment ? fragment.split('/').slice(1) : []
  return names.reduce((value, name) => {
    const key = decodeURIComponent(name).replaceAll('~1', '/').replaceAll('~0', '~')
    return typeof value === 'object' && value !== null && Object.hasOwn(value, key) ? value[key] : undefined
  }, document)
}

/**
 * A function resolving a `$ref` to the schema it names, or undefined when it can't: in `root` (a kind's schema, which
 * a `#…` reference or its own `$id` names) or in a document `load` gives for an absolute URL (undefined for none).
 * `root` should be `rooted(root)`, so its references are absolute too.
 */
export function resolver(root, load = () => undefined) {
  const documents = new Map()
  const document = url => {
    if (url === '' || url === root?.$id) return root
    if (!documents.has(url)) {
      const loaded = load(url)
      documents.set(url, loaded === undefined ? undefined : absolute(loaded, url))
    }
    return documents.get(url)
  }
  return reference => {
    const hash = reference.indexOf('#')
    const url = hash < 0 ? reference : reference.slice(0, hash)
    const found = document(url)
    return found === undefined ? undefined : pointed(found, hash < 0 ? '' : reference.slice(hash + 1))
  }
}

/** A kind's schema with its references absolute against its `$id`, when it has one. */
export const rooted = schema => (typeof schema === 'object' && schema?.$id ? absolute(schema, schema.$id) : schema)
