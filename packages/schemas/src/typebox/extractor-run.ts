import Type from 'typebox'
import {ExtractionSchema} from './extraction.js'
import {Closed, Dictionary} from './support.js'

/**
 * What the runner gives an extractor request for this run beside the revision: the upstream extractions, the
 * generation store's snapshot and the custom extractor's cache directory.
 */
export const ExtractorRunInputs = {
  upstream: Type.Optional(
    Dictionary(ExtractionSchema, {
      description:
        "The normalized extractions of the definition's `extractor.upstream` built-ins, keyed by the names the definition gives them. Present only when it declares some.",
    }),
  ),
  generations: Type.Optional(
    Closed(
      {
        file: Type.String({
          minLength: 1,
          description:
            'A read-only JSON Lines snapshot of the generation store: one `{"path", "basis", "value"}` per line, keyed by a generated declaration\'s `path` and its basis digest.',
        }),
      },
      {description: 'Earlier generated values to reuse for an equal basis. Absent when the store is empty or the run regenerates.'},
    ),
  ),
  cache: Type.Optional(
    Closed(
      {
        directory: Type.String({
          minLength: 1,
          description:
            "A directory the extractor may write, also named in `PROJECTIONS_EXTRACTOR_CACHE`: the projection's own, kept across runs and revisions and trimmed to a budget, or a private one removed when the run ends when there is none.",
        }),
      },
      {
        description:
          "A custom extractor's cache for what it builds and downloads, such as a harness it compiles against the examined revision; never its extractions, which must not depend on what it holds. Absent for built-in extractors and under container isolation.",
      },
    ),
  ),
}
