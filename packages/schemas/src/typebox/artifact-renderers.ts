import {
  maxArtifactNoticesBytes,
  maxArtifactRendererBuildBytes,
  maxArtifactRendererDocumentBytes,
  maxArtifactRuntimes,
  maxDiagnostics,
  maxPathLength,
  rendererArtifactVersion,
} from '../constants.js'
import Type, {type TSchema} from 'typebox'
import {RendererManifestSchema} from './renderer.js'
import {Closed, define} from './support.js'

/**
 * A version 3 artifact's renderer entries: a renderer the run built, as one document or against shared runtimes, or
 * why it has none. Takes the artifact's group name and its shared `sha256` and diagnostic schemas.
 */
export function artifactRenderers<Sha extends TSchema, Diagnostic extends TSchema>(
  artifact: string,
  ArtifactSha256: Sha,
  DiagnosticSchema: Diagnostic,
) {
  const rendererPath = Type.String({
    maxLength: maxPathLength,
    pattern: '^(?:\\.|(?![A-Za-z]:)(?:(?!\\.{1,2}(?:/|$))[^/\\\\\\u0000]+)(?:/(?!\\.{1,2}(?:/|$))[^/\\\\\\u0000]+)*)$',
    description:
      "The renderer's resolved repository-relative path, `.` at the root: a package (`{source}`) or a bundle. The key in renderers, never an archive path.",
  })
  /** A renderer file in a version 3 artifact: the SHA-256 of its bytes, which name it, and how many there are. */
  const rendererFile = (maximum: number) => Closed({sha256: ArtifactSha256, bytes: Type.Integer({minimum: 0, maximum})})
  /** The manifest a host reads (`renderer/v0.json`), so a reader checks what it accepts and nests without loading code. */
  const rendererManifest = RendererManifestSchema
  const rendererInputs = Type.String({
    pattern: '^[0-9a-f]{64}$',
    description:
      "The SHA-256 of the renderer's sources at the projected commit, as Git object IDs: it changes only when they do, so a consumer tells that a pull request changed the renderer.",
  })
  const ArtifactRendererSchema = define(
    artifact,
    'renderer',
    Type.Union([
      Closed(
        {
          path: rendererPath,
          status: Type.Literal('built'),
          inputs: rendererInputs,
          document: rendererFile(maxArtifactRendererDocumentBytes),
          notices: Type.Optional(rendererFile(maxArtifactNoticesBytes)),
          manifest: rendererManifest,
        },
        {description: 'A renderer built as one self-contained document, at `renderers/<sha256>.html`.'},
      ),
      Closed(
        {
          path: rendererPath,
          status: Type.Literal('built'),
          inputs: rendererInputs,
          module: rendererFile(maxArtifactRendererBuildBytes),
          stylesheet: Type.Optional(rendererFile(maxArtifactRendererBuildBytes)),
          notices: Type.Optional(rendererFile(maxArtifactNoticesBytes)),
          runtime: Type.Array(ArtifactSha256, {
            maxItems: maxArtifactRuntimes,
            description: 'The runtimes it was built against, by SHA-256, in the order a frame loads them.',
          }),
          manifest: rendererManifest,
        },
        {description: 'A renderer built against shared runtimes: its module and stylesheet at `renderers/<sha256>.js` and `.css`.'},
      ),
      Closed(
        {
          path: rendererPath,
          status: Type.Enum(['not-produced', 'error'], {
            description:
              "`not-produced` when its output wasn't there and no build may run (no `build`, or, before Projections 0.17, no trust); `error` when its build ran and failed, or its output is invalid.",
          }),
          inputs: Type.Optional(rendererInputs),
          diagnostics: Type.Array(DiagnosticSchema, {minItems: 1, maxItems: maxDiagnostics}),
        },
        {description: 'A renderer the run has no output of, and why: consumers draw with the built-in renderer for the schema.'},
      ),
    ]),
    rendererArtifactVersion,
  )
  return {rendererPath, ArtifactRendererSchema}
}
