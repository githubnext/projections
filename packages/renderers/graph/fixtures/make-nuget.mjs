// Writes the NuGet-style dependency graph fixtures: two projects whose package IDs, like the NuGet extractor's, are independent of the resolved
// version, which is package data (nuget-before.json and nuget-after.json), and one library with long dotted package IDs, a project reference and a
// transitive package, which moves from Polly to Polly.Core and drops Newtonsoft.Json (nuget-library-before.json and nuget-library-after.json).
import {writeFileSync} from 'node:fs'

const key = parts => parts.map(part => encodeURIComponent(part)).join(':')
function state(packages) {
  const entities = [], relationships = []
  const rel = (kind, from, to) => relationships.push({id: key([kind, from, to]), kind, from, to})
  for (const project of ['Api', 'Worker']) {
    const projectId = key(['nuget-project', project]), framework = key(['nuget-target', project, 'net9.0'])
    entities.push({id: projectId, kind: 'project', label: project, confidence: 'authoritative'},
      {id: framework, kind: 'target-framework', label: 'net9.0', data: {framework: '.NETCoreApp,Version=v9.0'}, confidence: 'authoritative'})
    rel('targets', projectId, framework)
    const ids = new Map()
    for (const [owner, name, version, direct, dependsOn] of packages) {
      if (owner !== project) continue
      const id = key(['nuget-library', project, 'net9.0', name.toLowerCase()])
      ids.set(name, id)
      entities.push({id, kind: 'package', label: name, data: {version, target: 'net9.0', type: 'package'}, confidence: 'authoritative',
        evidence: [{kind: 'source', source: `src/${project}/packages.lock.json`}]})
      rel('resolved', framework, id)
      if (direct) rel('direct-dependency', framework, id)
    }
    for (const [owner, name, , , dependsOn] of packages) {
      if (owner === project && dependsOn && ids.has(dependsOn)) rel('depends-on', ids.get(name), ids.get(dependsOn))
    }
  }
  return {protocolVersion: 0, schema: 'graph/v0', entities, relationships,
    metadata: {limitations: ['Synthetic fixture modelled on the NuGet extractor; no repository was examined.']}}
}
const before = state([
  ['Api', 'FluentValidation', '11.9.2', true],
  ['Api', 'Serilog', '3.1.1', true],
  ['Api', 'Serilog.Sinks.Console', '4.1.0', false, 'Serilog'],
  ['Api', 'Newtonsoft.Json', '13.0.1', true],
  ['Api', 'Polly', '8.2.0', true],
  ['Api', 'Shared.Contracts', '8.0.0', true],
  ['Worker', 'Shared.Contracts', '8.0.2', true],
  ['Worker', 'Azure.Messaging.ServiceBus', '7.17.0', true],
  ['Worker', 'Azure.Core', '1.36.0', false, 'Azure.Messaging.ServiceBus'],
])
const after = state([
  ['Api', 'FluentValidation', '12.0.0', true],
  ['Api', 'Serilog', '3.1.1', true],
  ['Api', 'Serilog.Sinks.Console', '5.0.0', false, 'Serilog'],
  ['Api', 'System.Text.Json', '9.0.0', true],
  ['Api', 'Polly', '8.1.0', true],
  ['Api', 'Shared.Contracts', '9.0.0', true],
  ['Worker', 'Shared.Contracts', '9.0.0', true],
  ['Worker', 'Azure.Messaging.ServiceBus', '7.18.1', true],
  ['Worker', 'Azure.Core', '1.36.0', false, 'Azure.Messaging.ServiceBus'],
  ['Worker', 'OpenTelemetry', '1.9.0', true],
])
function library(packages) {
  const entities = [], relationships = []
  const rel = (kind, from, to) => relationships.push({id: key([kind, from, to]), kind, from, to, confidence: 'authoritative'})
  const project = 'Orders.Storage'
  const projectId = key(['nuget-project', project]), framework = key(['nuget-target', project, 'net9.0'])
  entities.push({id: projectId, kind: 'project', label: project, data: {}, confidence: 'authoritative'},
    {id: framework, kind: 'target-framework', label: 'net9.0', data: {framework: 'net9.0'}, confidence: 'authoritative'})
  rel('targets', projectId, framework)
  const id = name => key(['nuget-library', project, 'net9.0', name.toLowerCase()])
  entities.push({id: id('Orders.Domain'), kind: 'project-reference', label: 'Orders.Domain', data: {version: '1.0.0', target: 'net9.0', type: 'project'},
    confidence: 'authoritative'})
  rel('resolved', framework, id('Orders.Domain'))
  for (const [name, version, direct] of packages) {
    entities.push({id: id(name), kind: 'package', label: name, data: {version, target: 'net9.0', type: 'package'}, confidence: 'authoritative'})
    rel('resolved', framework, id(name))
    if (direct) rel('direct-dependency', framework, id(name))
  }
  const names = new Set(packages.map(([name]) => name))
  for (const [from, to] of [
    ['Microsoft.Extensions.Logging.Abstractions', 'Microsoft.Extensions.DependencyInjection.Abstractions'],
    ['Microsoft.Extensions.Options', 'Microsoft.Extensions.DependencyInjection.Abstractions'],
    ['Microsoft.Extensions.Options', 'Microsoft.Extensions.Primitives'],
  ]) if (names.has(from) && names.has(to)) rel('depends-on', id(from), id(to))
  return {protocolVersion: 0, schema: 'graph/v0', entities, relationships,
    metadata: {limitations: ['Synthetic fixture modelled on the NuGet extractor; no repository was examined.']}}
}
const shared = [
  ['Microsoft.Extensions.DependencyInjection.Abstractions', '8.0.2', true],
  ['Microsoft.Extensions.Logging.Abstractions', '8.0.2', true],
  ['Microsoft.Extensions.Options', '8.0.2', true],
  ['Microsoft.Extensions.Primitives', '8.0.0', false],
]
const write = (name, value) => writeFileSync(new URL(`./${name}`, import.meta.url), JSON.stringify(value, null, 2) + '\n')
write('nuget-before.json', before)
write('nuget-after.json', after)
write('nuget-library-before.json', library([...shared, ['Newtonsoft.Json', '13.0.3', true], ['Polly', '7.2.4', true]]))
write('nuget-library-after.json', library([...shared, ['Polly.Core', '8.5.0', true]]))
