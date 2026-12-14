// nestjs-di's public library: the facts it reads from the container NestJS composes, the helpers that draw them, its
// named passes and its default composition. The built-in is `defaults()` run over `analyze()`
// (packages/extractors/nestjs-di/src/nestjs.ts); an extension composes its own passes on top
// (packages/extractors/nestjs-di/README.md#extending). The Node helper bundles this module too, so it imports nothing a
// self-contained helper can't hold.
export {Flow, Graph, Passes} from '../../decomposition.ts'
export type {Edge, Node, Pass} from '../../decomposition.ts'
export {
  declaredDependencies,
  declaredImportsOf,
  ExtractorFailure,
  failureOf,
  getMetadata,
  lookup,
  MINIMUM_NEST,
  requireTrust,
} from '@githubnext/projections-typescript-support/nestjs'
export type {
  ClassOrigins,
  Dependency,
  Entity,
  Evidence,
  Extraction,
  ExtractorContext,
  Link,
  NestModule,
  Registration,
  Registrations,
  Relationship,
  Token,
  TokenIdentities,
  Toolchain,
  Wrapper,
} from '@githubnext/projections-typescript-support/nestjs'
export {analyze, nestOptions, withAnalysis} from './analysis.ts'
export type {Analysis, Include, Kept, Options} from './analysis.ts'
export {
  applicationModule,
  depend,
  dependencyOf,
  drawModule,
  ENTITY,
  evidenceOf,
  implementationOf,
  lifetimeOf,
  moduleId,
  register,
  registrationKind,
  RELATIONSHIP,
  RESERVED,
} from './registry.ts'
export type {Implementation, Lifetime, LifetimeName, NestFlow, RegistrationKind} from './registry.ts'
export {defaults, extract, PASS_DEPENDENCIES, PASS_MODULES, PASS_REGISTRATIONS, run, SCHEMA, VOCABULARY} from './passes.ts'
export type {NestPass} from './passes.ts'
