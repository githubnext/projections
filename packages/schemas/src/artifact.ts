// The CI artifact contract: where each document of a `projections` artifact lives, by manifest version, and how much
// an artifact may hold, by named profile. Every surface that writes or reads an artifact takes these from here rather
// than restating them: the manifest's JSON Schemas (src/typebox/documents.ts), and, through
// `fixtures/artifact-contract.json` (`artifactContract`, written by scripts/generate.mjs), the GitHub Action's
// dependency-free scripts and the CLI. No TypeBox import, so readers load it without the schema builder.
import {
  artifactDocumentsPerProjection,
  maxArtifactComparatorBytes,
  maxArtifactExtractionBytes,
  maxArtifactManifestBytes,
  maxArtifactNoticesBytes,
  maxArtifactProjections,
  maxArtifactRendererBuildBytes,
  maxArtifactRendererDocumentBytes,
  maxArtifactRuntimeBytes,
  maxArtifactRuntimes,
  maxArtifactVerificationBytes,
  maxPathLength,
  maxPullRequestArtifactBytes,
  rendererArtifactVersion,
} from './constants.js'

/** The manifest's path at an artifact's root. */
export const artifactManifestPath = 'projections.artifact.json'

/**
 * What a projection ID in an artifact may be, as a regular expression: a definition's `id`, at most 100 characters
 * of letters, digits, `.`, `_` and `-`, starting with a letter or digit. It never contains `/`.
 */
export const artifactProjectionIdPattern = '^[a-zA-Z0-9][a-zA-Z0-9._-]{0,99}$'

/** The documents an artifact holds for a projection: its saved extraction, and its structural verification. */
export const artifactRoles = ['extraction', 'verification'] as const
/** A document's role in an artifact: `extraction` or `verification`. */
export type ArtifactRole = (typeof artifactRoles)[number]

/** Where a role's document lives: `<prefix><id><suffix>`, relative to the artifact's root. */
export interface ArtifactLocation {
  prefix: string
  suffix: string
}

/**
 * Where each role's document lives, by manifest `version`. Version 1 keeps each role in its own directory, so no two
 * projections' documents of any role share a path, whatever their IDs, and every path's file name is the ID and
 * `.json`. Version 0 put a verification beside its extraction as `<id>.verification.json`, which collides with the
 * extraction of a projection whose ID ends in `.verification` and exceeds the 100-character file name an ID of more
 * than 87 characters leaves room for; it is still read, never written.
 */
export const artifactLayouts = {
  0: {
    extraction: {prefix: 'projections/', suffix: '.json'},
    verification: {prefix: 'projections/', suffix: '.verification.json'},
  },
  1: {
    extraction: {prefix: 'projections/', suffix: '.json'},
    verification: {prefix: 'verifications/', suffix: '.json'},
  },
  2: {
    extraction: {prefix: 'projections/', suffix: '.json'},
    verification: {prefix: 'verifications/', suffix: '.json'},
  },
  [rendererArtifactVersion]: {
    extraction: {prefix: 'projections/', suffix: '.json'},
    verification: {prefix: 'verifications/', suffix: '.json'},
  },
} as const satisfies Record<number, Record<ArtifactRole, ArtifactLocation>>

/** A manifest `version` a reader accepts: one of `artifactVersions`. */
export type ArtifactVersion = keyof typeof artifactLayouts
/** The manifest versions readers accept, oldest first. */
export const artifactVersions = [0, 1, 2, rendererArtifactVersion] as const satisfies readonly ArtifactVersion[]
/** The manifest version, and so the layout, that writers write. */
export const artifactVersion = rendererArtifactVersion satisfies ArtifactVersion

/** The path of projection `id`'s `role` document in an artifact of manifest `version` (default: the one writers write). */
export function artifactPath(id: string, role: ArtifactRole, version: ArtifactVersion = artifactVersion): string {
  const {prefix, suffix} = artifactLayouts[version][role]
  return `${prefix}${id}${suffix}`
}

/** A literal string as a regular expression that matches only it. */
const literal = (text: string) => text.replaceAll(/[.*+?^${}()|[\]\\]/gu, '\\$&')

/**
 * The regular expression, anchored, that every `role` document path of a manifest of `version` matches: the role's
 * prefix and suffix around a projection ID. A reader also checks a path is exactly `artifactPath` of its entry's ID.
 */
export function artifactPathPattern(role: ArtifactRole, version: ArtifactVersion = artifactVersion): string {
  const {prefix, suffix} = artifactLayouts[version][role]
  return `^${literal(prefix)}${artifactProjectionIdPattern.slice(1, -1)}${literal(suffix)}$`
}

/**
 * How much one artifact may hold: what a writer may produce, or what a reader accepts. A writer checks what it is
 * about to upload against its own profile and, when asked, a destination's, so an artifact a destination would reject
 * is reported before it is published. A reader enforces its own.
 */
export interface ArtifactProfile {
  /** The most projections the manifest lists. */
  projections: number
  /** The most files the artifact holds, its manifest included. */
  files: number
  /** The largest manifest, in bytes. */
  manifestBytes: number
  /** The largest document of each role, in bytes. */
  documentBytes: Record<ArtifactRole, number>
  /** The largest total of every file's bytes, when the profile bounds it. */
  totalBytes?: number
}

/** What the CLI imports, from a directory (`--artifact`) or a download (`--remote`). */
const cliImport: ArtifactProfile = {
  projections: maxArtifactProjections,
  files: 1 + maxArtifactProjections * artifactDocumentsPerProjection + maxArtifactRuntimes,
  manifestBytes: maxArtifactManifestBytes,
  documentBytes: {extraction: maxArtifactExtractionBytes, verification: maxArtifactVerificationBytes},
}

/**
 * The named profiles of the public surfaces. `writer` is what the GitHub Action always enforces before it uploads:
 * everything the CLI imports, so every artifact it writes is one the CLI reads. A destination with tighter limits
 * names its own profile, and the Action checks an artifact against it on request (its `artifact-profile` input).
 */
export const artifactProfiles = {
  writer: cliImport,
  cliImport,
} as const satisfies Record<string, ArtifactProfile>

/** A profile's name in `artifactProfiles`. */
export type ArtifactProfileName = keyof typeof artifactProfiles

/**
 * Where a version 3 artifact keeps the custom renderers its projections draw with, each distinct file once, named by
 * the SHA-256 of its bytes: a self-contained `document` (`renderers/<sha256>.html`), or a build's `module` and
 * `stylesheet` (`.js`, `.css`) against `runtimes/<sha256>.js`, and its `notices` (`notices/<sha256>.txt`). A renderer
 * is code: a reader draws it only when the run that projected it granted trust (the manifest's `trust`), and for a pull
 * request only from the base branch's push run (docs/design/renderers-from-source.md).
 */
export const artifactRenderer = {
  since: rendererArtifactVersion,
  maxPathLength,
  files: {
    document: {prefix: 'renderers/', suffix: '.html', maxBytes: maxArtifactRendererDocumentBytes},
    module: {prefix: 'renderers/', suffix: '.js', maxBytes: maxArtifactRendererBuildBytes},
    stylesheet: {prefix: 'renderers/', suffix: '.css', maxBytes: maxArtifactRendererBuildBytes},
    notices: {prefix: 'notices/', suffix: '.txt', maxBytes: maxArtifactNoticesBytes},
    runtime: {prefix: 'runtimes/', suffix: '.js', maxBytes: maxArtifactRuntimeBytes},
  },
  /** The most a build's module and stylesheet hold together, in bytes. */
  maxBuildBytes: maxArtifactRendererBuildBytes,
  maxRuntimes: maxArtifactRuntimes,
} as const

/** A file of a renderer in a version 3 artifact: `document`, `module`, `stylesheet`, `notices` or `runtime`. */
export type ArtifactRendererFile = keyof typeof artifactRenderer.files

/** The path of a renderer file in a version 3 artifact, named by the SHA-256 of its bytes. */
export function artifactRendererPath(file: ArtifactRendererFile, sha256: string): string {
  const {prefix, suffix} = artifactRenderer.files[file]
  return `${prefix}${sha256}${suffix}`
}

/**
 * The whole contract as plain data, for surfaces that can't import this module: scripts/generate.mjs writes it as
 * `fixtures/artifact-contract.json`, which the GitHub Action's dependency-free scripts and the CLI read.
 */
export const artifactContract = {
  manifest: artifactManifestPath,
  projectionId: artifactProjectionIdPattern,
  version: artifactVersion,
  versions: artifactVersions,
  layouts: artifactLayouts,
  comparator: {prefix: 'comparators/', suffix: '.yaml', maxBytes: maxArtifactComparatorBytes, maxPathLength, since: 2},
  renderer: artifactRenderer,
  profiles: artifactProfiles,
  /**
   * A pull request artifact page (`--pr-artifact`, published as an `embedded_html` artifact): not a file of the
   * artifact, but a limit the CLI that writes the page and the Action that publishes it share.
   */
  pullRequestArtifact: {maxBytes: maxPullRequestArtifactBytes},
}
