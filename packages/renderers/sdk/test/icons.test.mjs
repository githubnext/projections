import {test} from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {
  badgeDiscValue,
  badgeIconNames,
  bareIconValues,
  defaultIconVariant,
  defaultThemeTokens,
  iconMaskStyle,
  iconNames,
  iconRingValue,
  iconToken,
  iconVariants,
  iconVariantsOf,
  isIconValue,
  outlineIconValues,
  resolveIconVariant,
  variantIconNames,
  parseHostMessage,
  resolveThemeTokens,
  svgIconValue,
  themeTokenNames,
} from '../dist/protocol.js'

const css = readFileSync(new URL('../icons.css', import.meta.url), 'utf8')
const svgOf = value => decodeURIComponent(value.slice('url("data:image/svg+xml,'.length, -'")'.length))

test('every icon in the vocabulary is a theme token with a valid default in both color modes', () => {
  for (const mode of ['light', 'dark']) {
    const tokens = defaultThemeTokens(mode)
    for (const name of iconNames) {
      assert.ok(themeTokenNames.includes(iconToken(name)), name)
      assert.ok(isIconValue(tokens[iconToken(name)]), `${name} in ${mode}`)
      assert.ok(tokens[iconToken(name)].length > 'url("data:image/svg+xml,")'.length, `${name} draws something`)
    }
  }
})

test('icons.css draws every name in the vocabulary from its token, and nothing else', () => {
  const drawn = [...css.matchAll(/\[data-icon=['"]([a-z-]+)['"]\] \{\s*--projections-icon: var\(--projections-icon-([a-z-]+)\);/gu)]
  assert.deepEqual(
    drawn.map(([, name, token]) => [name, token]),
    iconNames.map(name => [name, name]),
  )
  assert.match(css, /mask: var\(--projections-icon\) center \/ contain no-repeat/u)
  assert.match(css, /background-color: currentColor/u)
})

test('icons.css draws exactly the badge icons as badges, breaking beside the change kinds, each glyph drawn for its disc at one stroke', () => {
  const badges = /:is\(([^)]*)\)\s*\{\s*--projections-icon-badge-default/u.exec(css)?.[1] ?? ''
  assert.deepEqual(
    [...badges.matchAll(/\[data-icon='([a-z-]+)'\]/gu)].map(([, name]) => name),
    [...badgeIconNames],
  )
  assert.ok(badgeIconNames.includes('breaking'))
  const tokens = defaultThemeTokens('light')
  // Drawn in the badge's own box, never scaled from another icon's, so a glyph's stroke is the stroke it is drawn with:
  // the same, once, for every badge. The browser suite measures the cut-outs' strokes and centres in pixels.
  const strokes = badgeIconNames.map(name => {
    const svg = svgOf(tokens[iconToken(name)])
    assert.match(svg, /^<svg [^>]*viewBox="0 0 24 24"/u, name)
    assert.doesNotMatch(svg, /transform|scale|fill="#000"/u, name)
    assert.equal(svg.match(/stroke-width=/gu)?.length, 1, name)
    return /stroke-width="([\d.]+)"/u.exec(svg)?.[1]
  })
  assert.deepEqual(new Set(strokes), new Set(['2.75']))
})

test('the arrow badges are one arrow turned in quarter turns, and redeploy is a ring concentric with the disc', () => {
  const tokens = defaultThemeTokens('light')
  const paths = name => [...svgOf(tokens[iconToken(name)]).matchAll(/ d="([^"]+)"/gu)].map(([, d]) => d)
  const points = d => [...d.matchAll(/(-?[\d.]+) (-?[\d.]+)/gu)].map(([, x, y]) => [Number(x), Number(y)])
  const turned = (name, quarterTurns) =>
    paths(name).map(d =>
      points(d).map(([x, y]) => {
        let point = [x, y]
        for (let turn = 0; turn < quarterTurns; turn++) point = [point[1], 24 - point[0]]
        return point
      }),
    )
  const moved = paths('moved').map(points)
  assert.deepEqual(turned('downgraded', 1), moved)
  assert.deepEqual(turned('upgraded', 3), moved)
  // Its arc's endpoints at its radius from (12, 12).
  const [ring] = paths('redeploy')
  const [, x0, y0, radius, x1, y1] = /^M([\d.]+) ([\d.]+)A([\d.]+) [\d.]+ 0 1 1 ([\d.]+) ([\d.]+)$/u.exec(ring).map(Number)
  for (const [x, y] of [
    [x0, y0],
    [x1, y1],
  ]) {
    assert.ok(Math.abs(Math.hypot(x - 12, y - 12) - radius) < 0.002, ring)
  }
})

test('outside a frame, an icon masks as icons.css draws it: a badge is its disc with the glyph cut out', () => {
  // The disc is the one icons.css defaults to.
  const disc = /--projections-icon-badge-default: url\('([^']*)'\)/u.exec(css)?.[1]
  // A name the theme lacks masks with an empty layer, so it draws nothing.
  const empty = 'linear-gradient(transparent, transparent)'
  assert.equal(`url("${disc}")`, badgeDiscValue)
  assert.ok(isIconValue(badgeDiscValue))
  for (const name of badgeIconNames) {
    const style = iconMaskStyle(name)
    const layers = `var(--projections-icon-${name}, ${empty}), var(--projections-icon-badge, ${badgeDiscValue})`
    assert.equal(style.maskImage, layers, name)
    assert.equal(style.WebkitMaskImage, layers, name)
    assert.equal(style.maskComposite, 'exclude', name)
    assert.equal(style.WebkitMaskComposite, 'xor', name)
  }
  for (const name of [...iconNames.filter(candidate => !badgeIconNames.includes(candidate)), 'lock']) {
    const style = iconMaskStyle(name)
    assert.equal(style.maskImage, `var(--projections-icon-${name}, ${empty})`, name)
    assert.equal(style.maskComposite, undefined, name)
    assert.equal(style.WebkitMaskComposite, undefined, name)
  }
  assert.deepEqual(
    Object.keys(iconMaskStyle('breaking')).filter(key => key.startsWith('mask')),
    ['maskImage', 'maskSize', 'maskRepeat', 'maskPosition', 'maskComposite'],
  )
})

test('every drawn icon has all three variants, filled by default, and every other icon only its glyph', () => {
  assert.deepEqual([...iconVariants], ['filled', 'outline', 'bare'])
  assert.deepEqual([...badgeIconNames], [...variantIconNames])
  const tokens = defaultThemeTokens('light')
  for (const name of iconNames) {
    if (variantIconNames.includes(name)) {
      assert.deepEqual([...iconVariantsOf(name)], [...iconVariants], name)
      assert.equal(defaultIconVariant(name), 'filled', name)
      // Each variant is drawn from the one glyph, the icon's own token, drawn for its disc at the badge's stroke.
      assert.match(svgOf(tokens[iconToken(name)]), /stroke-width="2\.75"/u, name)
      for (const variant of iconVariants) assert.equal(resolveIconVariant(name, variant), variant, `${name} ${variant}`)
    } else {
      assert.deepEqual([...iconVariantsOf(name)], ['bare'], name)
      for (const variant of [undefined, ...iconVariants]) {
        assert.equal(resolveIconVariant(name, variant), 'bare', `${name} ${variant}`)
      }
    }
  }
})

test("an outline ring is drawn at the outline icons' stroke, its outer edge on the disc's, and its glyph drawn smaller to that stroke", () => {
  const ring = svgOf(iconRingValue)
  const stroke = Number(/stroke-width="([\d.]+)"/u.exec(ring)?.[1])
  const radius = Number(/<circle cx="12" cy="12" r="([\d.]+)"\/>/u.exec(ring)?.[1])
  const disc = Number(/r="([\d.]+)"/u.exec(svgOf(badgeDiscValue))?.[1])
  // The outline icons' stroke, as every Lucide icon is drawn.
  assert.match(svgOf(defaultThemeTokens('light')[iconToken('info')]), new RegExp(`stroke-width="${stroke}"`, 'u'))
  assert.equal(radius + stroke / 2, disc)
  assert.ok(isIconValue(iconRingValue))
  // Each outline glyph is its badge's own drawing, at the badge's stroke, in a view box grown about the centre so that
  // the icon's box draws it at the ring's stroke: in an image the icon's size, which no browser snaps off centre.
  const tokens = defaultThemeTokens('light')
  const body = svg => svg.slice(svg.indexOf('>') + 1)
  for (const name of variantIconNames) {
    const outline = svgOf(outlineIconValues[name])
    assert.ok(isIconValue(outlineIconValues[name]), name)
    assert.equal(body(outline), body(svgOf(tokens[iconToken(name)])), name)
    assert.match(outline, /stroke-width="2\.75"/u, name)
    const [x, y, width, height] = /viewBox="([^"]+)"/u.exec(outline)[1].split(' ').map(Number)
    assert.equal(width, height, name)
    assert.ok(Math.abs(x + width / 2 - 12) < 0.001 && Math.abs(y + height / 2 - 12) < 0.001, `${name} centred`)
    assert.ok(Math.abs((2.75 * 24) / width - stroke) < 0.001, `${name} drawn at the ring's stroke`)
  }
})

test('outside a frame, each variant of a drawn icon masks as icons.css draws it', () => {
  const empty = 'linear-gradient(transparent, transparent)'
  const ruleOf = selector => {
    const start = css.indexOf(`${selector} {`)
    assert.notEqual(start, -1, selector)
    return css.slice(start, css.indexOf('}', start))
  }
  const variable = (rule, name) => new RegExp(`--projections-icon-variant-${name}: ([^;]+);`, 'u').exec(rule)?.[1]
  const tokenDefaults = kind =>
    Object.fromEntries(
      [
        ...css.matchAll(
          new RegExp(
            `--projections-icon-${kind}: var\\(\\s*--projections-icon-([a-z-]+)-${kind},\\s*url\\(['"]([^'"]*)['"]\\)\\s*\\);`,
            'gu',
          ),
        ),
      ].map(([, name, value]) => [name, `url("${value}")`]),
    )
  const defaults = /:is\([^)]*\)\s*\{[^}]*\}/u.exec(css)?.[0] ?? ''
  const rules = {filled: defaults, outline: ruleOf("[data-icon-variant='outline']"), bare: ruleOf("[data-icon-variant='bare']")}
  // The ring icons.css defaults to is the SDK's.
  assert.equal(`url("${/--projections-icon-ring-default: url\('([^']*)'\)/u.exec(css)?.[1]}")`, iconRingValue)
  const frames = {
    filled: `var(--projections-icon-badge, ${badgeDiscValue})`,
    outline: `var(--projections-icon-ring, ${iconRingValue})`,
  }
  // icons.css's bare and outline glyphs are the SDK's, one of each for each drawn icon.
  assert.deepEqual(tokenDefaults('bare'), {...bareIconValues})
  assert.deepEqual(tokenDefaults('outline'), {...outlineIconValues})
  assert.equal(variable(rules.bare, 'glyph'), 'var(--projections-icon-bare)')
  assert.equal(variable(rules.outline, 'glyph'), 'var(--projections-icon-outline)')
  // Every layer of a framed icon is the icon's size: a smaller mask is snapped to whole pixels, off its frame's center.
  assert.doesNotMatch(css, /variant-size|calc\(100%/u)
  // A bare glyph's image is the largest odd number of pixels its box holds, on whole pixels, after the shorthand.
  const bareRule = /\)\[data-icon-variant='bare'\] \{[^}]*\}/u.exec(css)?.[0] ?? ''
  const layer = property => new RegExp(`\\n  ${property}:\\s*([^;]+?),\\s*(?:contain|center);`, 'u').exec(bareRule)?.[1]
  const bareMask = {size: layer('mask-size'), position: layer('mask-position')}
  assert.equal(bareMask.size, 'calc(round(down, 100% - 1px, 2px) + 1px) auto')
  assert.equal(bareMask.position, 'round(down, 50%, 1px) round(down, 50%, 1px)')
  assert.equal(layer('-webkit-mask-size'), bareMask.size)
  assert.equal(layer('-webkit-mask-position'), bareMask.position)
  for (const name of variantIconNames) {
    for (const variant of iconVariants) {
      const style = iconMaskStyle(name, variant)
      const glyphs = {
        filled: `var(--projections-icon-${name}, ${empty})`,
        outline: `var(--projections-icon-${name}-outline, ${outlineIconValues[name]})`,
        bare: `var(--projections-icon-${name}-bare, ${bareIconValues[name]})`,
      }
      const glyph = glyphs[variant]
      const frame = frames[variant]
      assert.equal(style.maskImage, frame ? `${glyph}, ${frame}` : glyph, `${name} ${variant}`)
      assert.equal(style.WebkitMaskImage, style.maskImage, `${name} ${variant}`)
      // Every layer of a framed icon the icon's size; a bare glyph, unframed, icons.css's odd image on whole pixels.
      assert.equal(style.maskSize, variant === 'bare' ? bareMask.size : 'contain', `${name} ${variant}`)
      assert.equal(style.WebkitMaskSize, style.maskSize, `${name} ${variant}`)
      assert.equal(style.maskPosition, variant === 'bare' ? bareMask.position : 'center', `${name} ${variant}`)
      assert.equal(style.WebkitMaskPosition, style.maskPosition, `${name} ${variant}`)
      if (frame) {
        assert.equal(style.maskComposite, variable(rules[variant], 'composite'), `${name} ${variant}`)
        assert.equal(style.WebkitMaskComposite, variable(rules[variant], 'webkit-composite'), `${name} ${variant}`)
      } else {
        assert.equal(variable(rules[variant], 'frame'), empty)
      }
    }
    // No variant is the default, filled; a variant the icon has is always that variant.
    assert.deepEqual(iconMaskStyle(name), iconMaskStyle(name, 'filled'), name)
  }
  // Every other icon is its glyph whatever variant is asked for.
  for (const name of iconNames.filter(candidate => !variantIconNames.includes(candidate))) {
    for (const variant of iconVariants) assert.deepEqual(iconMaskStyle(name, variant), iconMaskStyle(name), `${name} ${variant}`)
  }
})

test("each drawn icon's bare glyph is drawn on the outline icons' grid, at their stroke, inside their padding", () => {
  const lucide = svgOf(defaultThemeTokens('light')[iconToken('warning')])
  const head = svg => svg.slice(0, svg.indexOf('>'))
  for (const name of variantIconNames) {
    const svg = svgOf(bareIconValues[name])
    assert.ok(isIconValue(bareIconValues[name]), name)
    // The same box, stroke, caps and joins as a Lucide icon's, and nothing filled or transformed.
    assert.equal(head(svg), head(lucide), name)
    assert.doesNotMatch(svg, /transform|fill="#000"|shape-rendering/u, name)
    // Its straight strokes, and only those, are one CSS pixel wide at any size, to cover whole pixel rows and columns.
    for (const [, d, straight] of svg.matchAll(/<path d="([^"]+)"( vector-effect="non-scaling-stroke" stroke-width="1")?\/>/gu)) {
      assert.equal(Boolean(straight), /^M[\d.]+ [\d.]+(?:[HhVv]-?[\d.]+)+$/u.test(d), `${name} ${d}`)
    }
    // Its points stay on Lucide's live area, 2 in from the 24-unit box's edges, as Lucide's own do.
    const absolute = [...svg.matchAll(/ d="([^"]+)"/gu)].flatMap(([, d]) =>
      [...d.matchAll(/([MLC])([^MLCSAHVZmlcsahvz]*)/gu)].flatMap(([, , values]) =>
        values
          .trim()
          .split(/[\s,]+/u)
          .filter(Boolean)
          .map(Number),
      ),
    )
    for (const value of absolute) assert.ok(value >= 2 && value <= 22, `${name} ${value}`)
  }
})

test('icon token values are percent-encoded SVG data URLs; anything else is rejected', () => {
  const value = svgIconValue('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M1 1h(14)"/></svg>')
  assert.ok(isIconValue(value))
  assert.ok(!value.slice(5, -2).includes('(') && !value.slice(5, -2).includes(')'))
  for (const invalid of [
    'url("https://example.com/a.svg")',
    'url(data:image/svg+xml,%3Csvg%3E)',
    'url("data:image/svg+xml,<svg>")',
    'url("data:image/svg+xml,%3Csvg%3E") , url("https://x")',
    `url("data:image/svg+xml,${'a'.repeat(5000)}")`,
  ]) {
    assert.ok(!isIconValue(invalid), invalid)
  }
  assert.ok(isIconValue('none'))
})

test('hosts may override icon tokens; an invalid icon value rejects the theme', () => {
  const channel = 'abcdefghijklmnop0123'
  const message = tokens => ({
    projections: 0,
    channel,
    type: 'environment',
    theme: {colorMode: 'light', tokens},
    reducedMotion: false,
    locale: 'en-US',
  })
  const override = svgIconValue('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><circle cx="8" cy="8" r="6"/></svg>')
  assert.ok(parseHostMessage(message({'icon-warning': override}), channel))
  assert.equal(parseHostMessage(message({'icon-warning': 'url("https://example.com/a.svg")'}), channel), undefined)
  assert.equal(resolveThemeTokens({colorMode: 'dark', tokens: {'icon-warning': override}})['icon-warning'], override)
  // Every default token, icons included, fits the protocol's limits.
  assert.ok(parseHostMessage(message(defaultThemeTokens('dark')), channel))
})
