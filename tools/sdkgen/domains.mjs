// The kinds each domain schema refines, and where the record their `data` holds is, for the model to name.
import {pascal as pascalWords} from './contract.mjs'
import {schemaBase} from './model.mjs'

/**
 * Each kind a domain schema refines, with the record its `data` holds: `database/v0`'s `column` entity holds
 * `ColumnData` (`type`, `databaseType`, …). Kinds that share a refinement (`foreign-key`, `relation`) share its record.
 */
export function domainKinds(schemas, document) {
  const id = `${schemaBase}${document}`
  const schema = schemas.get(id)
  if (!schema) throw new Error(`No published schema has the $id ${id}`)
  const refinement = schema.$defs?.refinement?.properties ?? {}
  const named = []
  const kinds = []
  for (const collection of ['entities', 'relationships']) {
    const items = refinement[collection]?.items
    if (!items) continue
    const base = `${document}#/$defs/refinement/properties/${collection}/items`
    const branches = items.allOf ? items.allOf.map((branch, index) => [branch, `${base}/allOf/${index}`]) : [[items, base]]
    // A branch without a condition refines every kind's data (`api/v0`'s `contract`).
    const shared = branches.filter(([branch]) => !branch.if && branch.properties?.data).map(([, at]) => `${at}/properties/data`)
    for (const [branch, at] of branches) {
      if (!branch.if) {
        if (!branch.properties?.data && branch.properties) {
          throw new Error(`${at} refines ${collection} other than by their data, which sdkgen doesn't map`)
        }
        continue
      }
      const kind = branch.if.properties?.kind
      const values = kind?.enum ?? (kind?.const === undefined ? undefined : [kind.const])
      const data = branch.then?.properties?.data
      if (!values || !data) {
        throw new Error(`${at} is a conditional other than on an item's kind, refining its data, which sdkgen doesn't map`)
      }
      const name = `${pascalWords(values[0])}Data`
      named.push({name, at: `${at}/then/properties/data`, also: shared})
      kinds.push({collection, kinds: values, data: name})
    }
  }
  return {named, kinds}
}
