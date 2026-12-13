/**
 * The graph renderers' word for each kind the built-in extractors draw, on its cards' kind line and a boundary's
 * heading (`GraphCanvasProps.kindLabel`), written out as drawn: no casing is derived from a kind. A kind not here is
 * shown as written (`entityKindLine`).
 */
export const kindLabels: Readonly<Record<string, string>> = {
  route: 'Route',
  handler: 'Handler',
  middleware: 'Middleware',
  function: 'Function',
  database: 'Database',
  cache: 'Cache',
  search: 'Search',
  storage: 'Storage',
  queue: 'Queue',
  'web-service': 'Web service',
  service: 'Service',
  'cloud-service': 'Cloud service',
  mail: 'Mail',
  flag: 'Flag',
  module: 'Module',
  package: 'Package',
  'app-host': 'App host',
  project: 'Project',
  container: 'Container',
  executable: 'Executable',
  parameter: 'Parameter',
  'connection-string': 'Connection string',
  'external-service': 'External service',
  'database-server': 'Database server',
  broker: 'Broker',
  topic: 'Topic',
  subscription: 'Subscription',
  environment: 'Environment',
  resource: 'Resource',
  source: 'Source',
  'test-source': 'Test source',
  type: 'Type',
  artifact: 'Artifact',
  file: 'File',
  job: 'Job',
  trigger: 'Trigger',
  'data-source': 'Data source',
  'resource-group': 'Resource group',
  variable: 'Variable',
  output: 'Output',
  local: 'Local',
  workspace: 'Workspace',
  'external-package': 'External package',
  'project-reference': 'Project reference',
  'target-framework': 'Target framework',
  target: 'Target',
  product: 'Product',
  // The architecture schema's component, which a module contains.
  component: 'Component',
  // The dependencies renderer's summary card of the packages a direct dependency brings in.
  transitive: 'Transitive',
}

/** A kind's word on the graph renderers' cards (`kindLabels`), or `undefined` for a kind they don't name. */
export const graphKindLabel = (kind: string): string | undefined => (Object.hasOwn(kindLabels, kind) ? kindLabels[kind] : undefined)
