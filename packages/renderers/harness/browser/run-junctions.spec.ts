import {test} from '@playwright/test'
import {atDensity} from '@githubnext/projections-renderer-testing/density'
import {junctionTests} from './run-junctions.js'

// At 1x, in a Chromium launched at that density (one file per density: see run-junctions.ts).
test.use(atDensity(1))
junctionTests(1)
