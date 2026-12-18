// The runner's Python module's types (packages/cli/python/projections/schema.py), from the intermediate model: the
// protocol's messages and each domain kind's data as TypedDicts, for type checkers; the module itself reads and writes
// plain dicts. Python 3.9, like the module, so every field is optional to the type and the required ones are listed.
import {capitalized, commented, header} from '../contract.mjs'

/** A type's Python spelling; `prefix` names the domain a named type belongs to. */
function pythonType(type, prefix) {
  const spelled = plain(type, prefix)
  return type.nullable ? `Optional[${spelled}]` : spelled
}

function plain(type, prefix) {
  switch (type.kind) {
    case 'string':
      return 'str'
    case 'boolean':
      return 'bool'
    case 'integer':
      return 'int'
    case 'number':
      return 'float'
    case 'json':
      return 'Any'
    // A JSON object as Mapping, which a TypedDict (a domain kind's data) is too.
    case 'opaque':
      return 'Mapping[str, Any]'
    case 'enum':
      return `Literal[${type.values.map(value => JSON.stringify(value)).join(', ')}]`
    case 'array':
      return `list[${pythonType(type.items, prefix)}]`
    case 'map':
      return `Mapping[str, ${pythonType(type.values, prefix)}]`
    case 'named':
      return JSON.stringify(`${prefix}${type.name}`)
    default:
      throw new Error(`Python has no spelling for a ${type.kind}`)
  }
}

/** Every named type of a model, as Python declarations. */
function declarations(model, prefix) {
  return [...model.types.values()].flatMap(type => {
    const name = `${prefix}${type.name}`
    const docs = type.description ? commented(type.description, '# ') : []
    if (type.kind === 'enum') return [...docs, `${name} = ${plain(type, prefix)}`, '']
    const required = type.fields.filter(field => field.required && !field.type.nullable).map(field => field.name)
    return [
      ...docs,
      ...(required.length ? [`# Required: ${required.join(', ')}.`] : []),
      `${name} = TypedDict(`,
      `    ${JSON.stringify(name)},`,
      '    {',
      ...type.fields.flatMap(field => [
        ...(field.description ? commented(field.description, '        # ') : []),
        `        ${JSON.stringify(field.name)}: ${pythonType(field.type, prefix)},`,
      ]),
      '    },',
      '    total=False,',
      ')',
      '',
    ]
  })
}

export function pythonTypes(protocol, domains) {
  return {
    'packages/cli/python/projections/schema.py': [
      `# ${header.replace('contract.json', 'contract.json and the published schemas')}`,
      '"""The protocol and its domain schemas as TypedDicts, for type checkers: the request and an extraction (`Request`,',
      "`Extraction`, `Entity`, ...), and each domain kind's `data` (`DatabaseColumnData`). The module reads and writes plain",
      'dicts, which these describe."""',
      '',
      'from collections.abc import Mapping',
      'from typing import Any, Literal, Optional, TypedDict',
      '',
      ...declarations(protocol, ''),
      ...domains.flatMap(({document, model}) => declarations(model, capitalized(document.replace(/\/v0\.json$/u, '')))),
    ]
      .slice(0, -1)
      .concat(['']),
  }
}
