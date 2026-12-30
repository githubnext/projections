import {test} from 'node:test'
import assert from 'node:assert/strict'
import {rendererTheme, iconNames, iconToken, isIconValue} from '../dist/index.js'

test('the default host sends every renderer icon (Lucide) in both color modes, and keeps overrides', () => {
  for (const mode of ['light', 'dark']) {
    const theme = rendererTheme(mode)
    for (const name of iconNames) assert.ok(isIconValue(theme.tokens[iconToken(name)]), `${name} in ${mode}`)
  }
  const custom = 'url("data:image/svg+xml,%3Csvg%3E%3C%2Fsvg%3E")'
  assert.equal(rendererTheme('light', {'icon-warning': custom}).tokens['icon-warning'], custom)
})
