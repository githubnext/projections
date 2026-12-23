import {test} from '@playwright/test'
import {atDensity} from '@githubnext/projections-renderer-testing/density'
import {junctionTests} from './run-junctions.js'

// At 2x, in a Chromium launched at that density (one file per density: see run-junctions.ts).
test.use(atDensity(2))
junctionTests(2)
