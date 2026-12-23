import {test} from '@playwright/test'
import {atDensity} from '@githubnext/projections-renderer-testing/density'
import {densityGuard} from './density-guard.js'

// At 2x, a density no desktop project emulates, in a Chromium launched at it (`atDensity`).
test.use(atDensity(2))
densityGuard('at 2x')
