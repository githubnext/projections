// drizzle-schema as the program Projections ships runs it: the snapshot reader of its public library, run as an
// extractor over the revision the runner gives. Interim, until @githubnext/projections-drizzle publishes to npm
// (.decisions/0102-built-ins-bundled-until-their-package-publishes.md).
import {run} from '@githubnext/projections-drizzle'

await run()
