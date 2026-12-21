// The .NET helper's fact writer (packages/extractors/dotnet-support/helper/FactKinds.cs): a class per kind the
// helper gathers, and the records they hold, from the same private schemas the .NET extractors read them with, so the
// helper and its readers can't disagree. The helper targets net8.0 and its own style, so the classes are plain: each writes
// its kind and its fields, and `FactsWriter` orders and writes them.
import {commented, header, pascal} from '../contract.mjs'
import {dotnetFactsSchemas} from '../selection.mjs'
import {kindClass} from './csharp-facts.mjs'
import {csharpType, usingsFor} from './csharp-types.mjs'

const path = 'packages/extractors/dotnet-support/helper/FactKinds.cs'

/** The extractors whose kinds the helper gathers. */
const gathered = ['shared', 'dotnetServices', 'efCore', 'publicApi']

const comment = (text, indent) => commented(text.replaceAll('<', '&lt;').replaceAll('>', '&gt;'), `${indent}/// `)

/** A field as the helper writes it: required, or left out when null. */
function property(field, enums) {
  if (field.type.nullable) throw new Error(`${field.name} may be null, which the helper's writer doesn't write`)
  const type = csharpType(field.type, enums)
  const json = field.type.kind === 'json'
  if (field.required) return [`    public required ${type}${json ? '?' : ''} ${pascal(field.name)} { get; init; }`]
  return ['    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]', `    public ${type}? ${pascal(field.name)} { get; init; }`]
}

/** A class of `type`'s fields; a kind's writes its `kind` first. */
function declaration(type, kind, enums) {
  const lines = [...comment(type.description ?? `The ${type.name} record.`, ''), `internal sealed class ${type.name}`, '{']
  if (kind) lines.push(`    [JsonPropertyName("kind")]`, `    public string Kind { get; } = ${JSON.stringify(kind)};`, '')
  for (const field of type.fields.filter(each => each.name !== 'kind')) {
    lines.push(`    [JsonPropertyName(${JSON.stringify(field.name)})]`, ...property(field, enums), '')
  }
  lines.pop()
  lines.push('}', '')
  return lines
}

export function helperFacts(models, factKinds) {
  const body = []
  const seen = new Set()
  for (const library of gathered) {
    const model = models[library]
    const kinds = new Map(factKinds[library].map(kind => [kindClass(kind), kind]))
    const enums = new Set([...model.types.values()].filter(type => type.kind === 'enum').map(type => type.name))
    for (const type of model.types.values()) {
      if (type.kind !== 'record' || seen.has(type.name)) continue
      seen.add(type.name)
      body.push(...declaration(type, kinds.get(type.name), enums))
    }
  }
  return {
    [path]: [
      `// ${header.replace('packages/schemas/fixtures/sdk/contract.json', `${dotnetFactsSchemas}/`)}`,
      ...usingsFor(body),
      '',
      'namespace Projections.Dotnet.Facts;',
      '',
      ...body,
    ],
  }
}
