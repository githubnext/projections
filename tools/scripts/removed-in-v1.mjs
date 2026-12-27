// The "removed in v1" ledger (packages/schemas/removed-in-v1.json) against the published schemas: every node a schema
// marks `deprecated` has an entry, and every entry names a node its schema has, with what replaces it, how v1 upgrades a
// v0 document, and the decision behind it. See decision 0093 and docs/contracts.md#versioning-and-publishing.

const FIELDS = ['schema', 'pointer', 'replacement', 'upgrade', 'decision']
// Keywords whose values are literal data, not subschemas: a `deprecated` inside them deprecates nothing.
const LITERAL_KEYWORDS = new Set(['const', 'default', 'enum', 'examples'])
// Keywords whose values map names to subschemas: their keys are names, even one spelled like a keyword.
const NAMED_SCHEMAS = new Set(['properties', 'patternProperties', '$defs', 'definitions', 'dependentSchemas'])

/** Every node in `schema` with `deprecated: true`, as RFC 6901 pointers, in document order. */
export function deprecatedPointers(schema) {
  const found = []
  const walk = (node, pointer) => {
    if (Array.isArray(node)) {
      node.forEach((child, index) => walk(child, `${pointer}/${index}`))
    } else if (node && typeof node === 'object') {
      if (node.deprecated === true) found.push(pointer)
      for (const [key, child] of Object.entries(node)) {
        const at = `${pointer}/${escape(key)}`
        if (NAMED_SCHEMAS.has(key) && child && typeof child === 'object' && !Array.isArray(child)) {
          for (const [name, subschema] of Object.entries(child)) walk(subschema, `${at}/${escape(name)}`)
        } else if (!LITERAL_KEYWORDS.has(key)) {
          walk(child, at)
        }
      }
    }
  }
  walk(schema, '')
  return found
}

/** The node `pointer` names in `document`, or undefined. */
export function resolve(document, pointer) {
  if (pointer === '') return document
  if (!pointer.startsWith('/')) return undefined
  let node = document
  for (const raw of pointer.slice(1).split('/')) {
    const key = raw.replaceAll('~1', '/').replaceAll('~0', '~')
    if (!node || typeof node !== 'object' || !Object.hasOwn(node, key)) return undefined
    node = node[key]
  }
  return node
}

/**
 * Problems, each `{schema, pointer, message}` (schema is null for the ledger's own shape), given the schemas by ID
 * (`extraction/v0`) and the parsed ledger.
 */
export function ledgerProblems(schemas, ledger) {
  const problems = []
  const removals = Array.isArray(ledger?.removals) ? ledger.removals : []
  if (!Array.isArray(ledger?.removals)) problems.push({schema: null, pointer: '', message: 'the ledger needs a removals list'})
  const listed = new Set()
  for (const entry of removals) {
    // An empty pointer is RFC 6901's pointer to the whole document; every other field needs text.
    const missing = FIELDS.filter(field => typeof entry?.[field] !== 'string' || (field !== 'pointer' && !entry[field].trim()))
    if (missing.length) {
      problems.push({schema: entry?.schema ?? null, pointer: entry?.pointer ?? '', message: `entry lacks ${missing.join(', ')}`})
      continue
    }
    const key = `${entry.schema}#${entry.pointer}`
    if (listed.has(key)) problems.push({schema: entry.schema, pointer: entry.pointer, message: 'listed twice'})
    listed.add(key)
    if (!(entry.schema in schemas)) {
      problems.push({schema: entry.schema, pointer: entry.pointer, message: `no schema ${entry.schema}`})
    } else if (!/\/v0$/u.test(entry.schema)) {
      problems.push({schema: entry.schema, pointer: entry.pointer, message: 'only a v0 schema has fields removed in v1'})
    } else if (`${entry.schema.slice(0, -'v0'.length)}v1` in schemas) {
      problems.push({
        schema: entry.schema,
        pointer: entry.pointer,
        message: `${entry.schema.slice(0, -'v0'.length)}v1 has shipped without it: remove the entry`,
      })
    } else if (resolve(schemas[entry.schema], entry.pointer) === undefined) {
      problems.push({schema: entry.schema, pointer: entry.pointer, message: `${entry.schema} has no node at ${entry.pointer}`})
    }
  }
  // The ledger covers what v1 leaves out, so only a v0 schema with no v1 yet needs entries for its deprecations.
  const pendingV0 = ([schemaId]) => /\/v0$/u.test(schemaId) && !(`${schemaId.slice(0, -'v0'.length)}v1` in schemas)
  for (const [id, schema] of Object.entries(schemas).filter(pendingV0)) {
    for (const pointer of deprecatedPointers(schema)) {
      if (!listed.has(`${id}#${pointer}`)) {
        problems.push({
          schema: id,
          pointer,
          message: `${id} marks ${pointer} deprecated, but packages/schemas/removed-in-v1.json has no entry for it: add its replacement, its v1 upgrade and its decision`,
        })
      }
    }
  }
  return problems
}

function escape(key) {
  return key.replaceAll('~', '~0').replaceAll('/', '~1')
}
