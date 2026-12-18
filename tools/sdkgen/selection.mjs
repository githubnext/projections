// What sdkgen generates types for: the protocol's messages, named as the SDKs name them, and the domain schemas whose
// kinds' data each SDK types. Every record they reach is named here or after the field that holds it.

/** The protocol's messages: the request, and an extraction's items. */
export const protocolTypes = [
  {name: 'Request', at: 'extractor-request/v0.json#'},
  {name: 'Projection', at: 'extractor-request/v0.json#/properties/projection'},
  {name: 'Repository', at: 'extractor-request/v0.json#/properties/repository'},
  {name: 'GitObjects', at: 'extractor-request/v0.json#/properties/repository/properties/git'},
  {name: 'FileList', at: 'extractor-request/v0.json#/properties/repository/properties/files'},
  {name: 'Capabilities', at: 'extractor-request/v0.json#/properties/capabilities'},
  {name: 'GenerationSnapshot', at: 'extractor-request/v0.json#/properties/generations'},
  {name: 'ExtractorCache', at: 'extractor-request/v0.json#/properties/cache'},
  {name: 'Revision', at: 'extraction-document/v0.json#/$defs/revision'},
  {name: 'Extraction', at: 'extraction/v0.json#'},
  {name: 'Entity', at: 'extraction/v0.json#/$defs/entity'},
  {name: 'Relationship', at: 'extraction/v0.json#/$defs/relationship'},
  {name: 'Evidence', at: 'extraction/v0.json#/$defs/evidence'},
  {name: 'Location', at: 'extraction/v0.json#/$defs/evidence/properties/location'},
  {name: 'Volatile', at: 'extraction/v0.json#/$defs/volatile'},
  {name: 'Tolerance', at: 'extraction/v0.json#/$defs/tolerance'},
  {name: 'Confidence', at: 'extraction/v0.json#/$defs/confidence'},
  {name: 'Presence', at: 'extraction/v0.json#/properties/presence'},
]

/** What the protocol carries without typing it: a definition, which the SDKs read as JSON. */
export const opaqueTypes = ['definition/v0.json#']

/** The domain schemas whose kinds' data the SDKs type. */
export const domainSchemas = [
  'graph/v0.json',
  'dag/v0.json',
  'treemap/v0.json',
  'metrics/v0.json',
  'api/v0.json',
  'database/v0.json',
  'architecture/v0.json',
]

/** The facts envelope: a document a gatherer writes and a library reads, its facts as JSON objects a library types. */
export const factsTypes = [
  {name: 'FactsDocument', at: 'facts/v0.json#'},
  {name: 'Gatherer', at: 'facts/v0.json#/properties/gatherer'},
]

/** What the envelope holds without typing it: each fact, which a library's reader types by its kind. */
export const factsOpaque = ['facts/v0.json#/$defs/fact']

/** The fact kinds each library reads, by library (`shared`: the kinds every library reads, in each SDK's core). */
export const factKinds = {
  shared: ['source.location'],
  dotnetServices: ['di.registration', 'di.type'],
  efCore: [
    'efcore.table',
    'efcore.column',
    'efcore.key',
    'efcore.index',
    'efcore.check-constraint',
    'efcore.foreign-key',
    'efcore.entity',
    'efcore.property',
  ],
  publicApi: ['api.assembly', 'api.symbol'],
}

/** What a fact kind carries without typing it: a domain schema's record the drawn item's data holds as it is. */
export const factsKindsOpaque = ['api/v0.json#/$defs/contract']
