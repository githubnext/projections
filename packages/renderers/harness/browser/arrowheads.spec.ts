import {test} from '@playwright/test'
import {atDensity} from '@githubnext/projections-renderer-testing/density'
import {arrowheadTests} from './arrowheads.js'

// At 1x, in a Chromium launched at that density (one file per density: see arrowheads.ts).
test.use(atDensity(1))
arrowheadTests(1)
