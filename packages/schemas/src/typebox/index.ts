import type {TSchema} from 'typebox'
import {rendererArtifactVersion} from '../constants.js'
import * as bookmarks from './bookmarks.js'
import {cliSchemaDocuments} from './cli.js'
import * as comparison from './comparison.js'
import * as comparatorFile from './comparator.js'
import * as comparatorTests from './comparator-tests.js'
import * as conventions from './conventions.js'
import * as definition from './definition.js'
import * as definitionCatalog from './definition-catalog.js'
import {domainSchemaDocuments} from './domains.js'
import * as documents from './documents.js'
import * as extractorRequest from './extractor-request.js'
import * as environment from './environment.js'
import * as extraction from './extraction.js'
import * as renderer from './renderer.js'
import * as rules from './rules.js'
import * as verification from './verification.js'
import * as scenarios from './scenarios.js'

export * from './bookmarks.js'
export * from './cli.js'
export * from './comparison.js'
export * from './comparator.js'
export * from './comparator-tests.js'
export * from './conventions.js'
export * from './definition.js'
export * from './definition-catalog.js'
export * from './documents.js'
export * from './extractor-request.js'
export * from './environment.js'
export * from './domains.js'
export * from './extraction.js'
export * from './renderer.js'
export * from './rules.js'
export * from './verification.js'
export * from './scenarios.js'
export {emit, type EmittedSchema} from './emit.js'
export {homeOf, type Home} from './support.js'

/** A published JSON Schema document: its root schema, and every schema exported as one of its `$defs`. */
export interface SchemaDocument {
  name: string
  title: string
  schema: TSchema
  /** Its major version, `<name>/v<version>.json`; absent for version 0. */
  version?: number
}

/** Every published document. Shared definitions are found from the `define` markers. */
export const schemaDocuments: SchemaDocument[] = [
  {name: 'extraction', title: 'Projections extraction', schema: extraction.ExtractionSchema},
  {name: 'comparison', title: 'Projections comparison', schema: comparison.ComparisonSchema},
  {name: 'definition', title: 'Projections projection definition', schema: definition.DefinitionSchema},
  {name: 'definition-catalog', title: 'Projections definition catalog', schema: definitionCatalog.DefinitionCatalogSchema},
  {name: 'conventions', title: "Projections built-in extractors' conventions", schema: conventions.ConventionsSchema},
  {name: 'extraction-document', title: 'Projections saved extraction', schema: documents.ExtractionDocumentSchema},
  {name: 'comparison-document', title: 'Projections saved comparison', schema: documents.ComparisonDocumentSchema},
  {name: 'extractor-request', title: 'Projections extractor stdin', schema: extractorRequest.ExtractorRequestSchema},
  {name: 'artifact', title: 'Projections CI artifact manifest', schema: documents.ArtifactManifestV0Schema},
  {name: 'artifact', title: 'Projections CI artifact manifest', schema: documents.ArtifactManifestV1Schema, version: 1},
  {name: 'artifact', title: 'Projections CI artifact manifest', schema: documents.ArtifactManifestV2Schema, version: 2},
  {name: 'artifact', title: 'Projections CI artifact manifest', schema: documents.ArtifactManifestSchema, version: rendererArtifactVersion},
  {name: 'scenarios', title: 'Projections scenarios', schema: scenarios.ScenariosDocumentSchema},
  {name: 'environment', title: 'Projections environment', schema: environment.EnvironmentSchema},
  {name: 'comparator', title: 'Projections comparator file', schema: comparatorFile.ComparatorFileSchema},
  {name: 'comparator-tests', title: 'Projections comparator tests', schema: comparatorTests.ComparatorTestsSchema},
  {name: 'rules', title: 'Projections structural rules', schema: rules.RulesFileSchema},
  {name: 'rule-tests', title: 'Projections structural rule tests', schema: verification.RuleTestsSchema},
  {name: 'verification', title: 'Projections verification', schema: verification.VerificationSchema},
  {name: 'bookmarks', title: 'Projections bookmarks', schema: bookmarks.BookmarksSchema},
  {name: 'renderer', title: 'Projections renderer manifest', schema: renderer.RendererManifestSchema},
  {name: 'renderer-source', title: 'Projections renderer source', schema: renderer.RendererSourceSchema},
  ...domainSchemaDocuments,
  ...cliSchemaDocuments,
]
