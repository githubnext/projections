#!/usr/bin/env node
// Draws the repository's social preview, brand/social-preview.png (dark) and brand/social-preview-light.png, 1280×640:
// the two-tone mark with its glass glowing and a beam projected up and to the right through drifting dust, the
// wordmark beside it and the slogan below, in Projector Sans. Change the words or the scene here and run it again:
//
//   node tools/scripts/social-preview.mjs           write them (npm run social-preview)
//   node tools/scripts/social-preview.mjs --check   fail if either is out of date (npm run check:social-preview)
//
// No browser: the whole scene is one SVG, rasterized by resvg's WebAssembly build. The text is drawn as glyph paths
// that fontkit reads from the renderer SDK's vendored font (a variable WOFF2), instanced at weights 400 and 700 and
// shaped with its kerning, so the font has one source and nothing depends on the machine's fonts. Every step is
// plain JavaScript or WebAssembly, so the images are the same bytes on every machine and CI can check them. After a
// change, upload the dark image in the repository's Settings → Social preview.
import {readFile, writeFile} from 'node:fs/promises'
import {createRequire} from 'node:module'
import {fileURLToPath, pathToFileURL} from 'node:url'
import {initWasm, Resvg} from '@resvg/resvg-wasm'
import * as fontkit from 'fontkit'

const root = new URL('../../', import.meta.url)
const fontFile = new URL('packages/renderers/sdk/vendor/fonts/projector-sans.woff2', root)

/** The slogan, one line per entry. */
export const slogan = ['Review code changes', 'without reviewing code']

export const size = {width: 1280, height: 640}

/** Each theme's colors: the mark's body and glass (brand/README.md), the slogan, the backdrop, the beam and the dust. */
const themes = {
  dark: {
    file: 'brand/social-preview.png',
    body: '#f6f5f2',
    glass: '#3dbfe2',
    slogan: '#d0d2d6',
    backdrop: ['#0b0c0d', '#030404'],
    beam: '#d8f6ff',
    beamOpacity: 0.42,
    dust: '#c4ccd0',
    dustOpacity: 0.55,
  },
  light: {
    file: 'brand/social-preview-light.png',
    body: '#1a1b1c',
    glass: '#007798',
    slogan: '#3a3b3e',
    backdrop: ['#c6c4bf', '#a9a7a1'],
    beam: '#f4fdff',
    beamOpacity: 0.8,
    dust: '#7d8284',
    dustOpacity: 0.55,
  },
}

/**
 * The lockup and the slogan, in pixels. The mark is drawn on its 16px grid at a whole multiple, as brand/README.md
 * asks, with its housing on the wordmark's baseline. The block from the wordmark's cap height to the slogan's last
 * baseline is centered, `lift` above the middle, and the lockup and each slogan line are centered on their ink.
 */
const type = {
  markScale: 10,
  gap: 48,
  wordmark: {weight: 700, size: 154, tracking: -0.001},
  slogan: {weight: 500, size: 60, firstBaseline: 132, leading: 84},
  lift: -6,
}

/** The mark's geometry, from brand/projections-mark-two-tone.svg: its body, the glass and their ink on the grid. */
const mark = {
  body: [
    'M3 6h2.5a.5.5 0 0 1 0 1H3a1 1 0 0 0-1 1v4a1 1 0 0 0 1 1h10a1 1 0 0 0 1-1V9.5a.5.5 0 0 1 1 0V12a2 2 0 0 1-2 2H3a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2Z',
    'M10.5 2a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7Zm0 1.5a2 2 0 1 1 0 4 2 2 0 0 1 0-4Z',
    'M4.5 9h2a.5.5 0 0 1 0 1h-2a.5.5 0 0 1 0-1ZM3 13h2v1a1 1 0 0 1-2 0v-1Zm8 0h2v1a1 1 0 0 1-2 0v-1Z',
  ],
  lens: {x: 10.5, y: 5.5, r: 1.25},
  ink: {left: 1, right: 15},
  baseline: 14,
}

/** The beam leaves the lens at `angle` degrees above the horizontal and opens to `spread` degrees either side. */
const beam = {angle: 12, spread: 22, length: 1100}

/** A small seeded generator, so the dust lands in the same places every run. */
function random(seed) {
  let state = seed >>> 0
  return () => {
    state = (state + 0x6d2b79f5) >>> 0
    let t = state
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

/** Dust motes inside the beam: polar positions from the lens, sizes and opacities, the same every run. */
function dust(count = 46) {
  const next = random(20261204)
  return Array.from({length: count}, () => {
    const distance = 170 + next() * 900
    const offset = (next() * 2 - 1) * beam.spread * 0.95
    return {distance, offset, radius: 1 + next() ** 2 * 3.5, opacity: 0.35 + next() * 0.65}
  })
}

/** `value` rounded to `digits` decimals, as SVG text. */
const number = (value, digits = 2) => String(Math.round(value * 10 ** digits) / 10 ** digits)

/**
 * One line of text, shaped at `weight` and `size` pixels with `tracking` em between letters: its ink extent from the
 * origin, and `path(x, baseline)`, its glyph outlines as SVG path data with the origin at (x, baseline).
 */
function shape(font, text, {weight, size: pixels, tracking = 0}) {
  const instance = font.getVariation({wght: weight})
  const scale = pixels / instance.unitsPerEm
  // Like CSS, letter-spacing turns optional ligatures off.
  const run = instance.layout(text, tracking ? {liga: false} : {})
  const glyphs = []
  let pen = 0
  for (const [index, glyph] of run.glyphs.entries()) {
    const position = run.positions[index]
    glyphs.push({glyph, x: pen + position.xOffset, y: position.yOffset})
    pen += position.xAdvance + tracking * instance.unitsPerEm
  }
  const left = Math.min(...glyphs.map(({glyph, x}) => x + glyph.bbox.minX)) * scale
  const right = Math.max(...glyphs.map(({glyph, x}) => x + glyph.bbox.maxX)) * scale
  const path = (originX, baseline) =>
    glyphs
      .map(({glyph, x, y}) =>
        glyph.path.commands
          .map(({command, args}) => {
            const points = []
            for (let i = 0; i < args.length; i += 2) {
              points.push(number(originX + (x + args[i]) * scale), number(baseline - (y + args[i + 1]) * scale))
            }
            return {moveTo: 'M', lineTo: 'L', quadraticCurveTo: 'Q', bezierCurveTo: 'C', closePath: 'Z'}[command] + points.join(' ')
          })
          .join(''),
      )
      .join('')
  return {left, right, width: right - left, capHeight: instance.capHeight * scale, path}
}

/** The scene's SVG for `theme`. */
export function draw(font, theme) {
  const {markScale: unit} = type
  const wordmark = shape(font, 'Projections', type.wordmark)
  const lines = slogan.map(text => shape(font, text, type.slogan))

  const top = -wordmark.capHeight
  const bottom = type.slogan.firstBaseline + (lines.length - 1) * type.slogan.leading
  const baseline = Math.round(size.height / 2 - type.lift - (top + bottom) / 2)
  const lockupWidth = (mark.ink.right - mark.ink.left) * unit + type.gap + wordmark.width
  const markX = Math.round((size.width - lockupWidth) / 2) - mark.ink.left * unit
  const markY = baseline - mark.baseline * unit
  const wordmarkX = markX + mark.ink.right * unit + type.gap - wordmark.left

  const x = markX + mark.lens.x * unit
  const y = markY + mark.lens.y * unit
  const radians = degrees => (degrees * Math.PI) / 180
  const ray = (degrees, length) => [x + Math.cos(radians(degrees)) * length, y - Math.sin(radians(degrees)) * length]
  const points = (...rays) =>
    [[x, y], ...rays.map(([degrees, length]) => ray(degrees, length))].map(p => p.map(v => number(v)).join(',')).join(' ')
  const glow = 7 * unit
  const motes = dust()
    .map(({distance, offset, radius, opacity}) => {
      const [dx, dy] = ray(beam.angle + offset, distance)
      const fade = 1 - Math.abs(offset) / beam.spread / 2
      return `<circle cx="${number(dx)}" cy="${number(dy)}" r="${number(radius)}" fill="${theme.dust}" opacity="${number(opacity * fade * theme.dustOpacity, 3)}"/>`
    })
    .join('')
  const stop = (offset, color, opacity) => `<stop offset="${offset}" stop-color="${color}" stop-opacity="${number(opacity, 3)}"/>`

  return `<svg xmlns="http://www.w3.org/2000/svg" width="${size.width}" height="${size.height}" viewBox="0 0 ${size.width} ${size.height}">
<defs>
  <radialGradient id="backdrop" gradientUnits="userSpaceOnUse" cx="0" cy="0" r="1" gradientTransform="translate(${size.width / 2} ${number(size.height * 0.42)}) scale(${size.width * 0.75} ${number(size.height * 0.85)})">
    ${stop(0, theme.backdrop[0], 1)}${stop(1, theme.backdrop[1], 1)}
  </radialGradient>
  <radialGradient id="falloff" gradientUnits="userSpaceOnUse" cx="${x}" cy="${y}" r="${beam.length}">
    ${stop(0, theme.beam, theme.beamOpacity)}${stop(0.35, theme.beam, theme.beamOpacity * 0.62)}${stop(0.75, theme.beam, theme.beamOpacity * 0.18)}${stop(1, theme.beam, 0)}
  </radialGradient>
  <linearGradient id="core" gradientUnits="userSpaceOnUse" x1="${x}" y1="${y}" x2="${number(ray(beam.angle, beam.length)[0])}" y2="${number(ray(beam.angle, beam.length)[1])}">
    ${stop(0, theme.beam, theme.beamOpacity * 0.5)}${stop(0.6, theme.beam, 0)}
  </linearGradient>
  <radialGradient id="glow" gradientUnits="userSpaceOnUse" cx="${x}" cy="${y}" r="${glow}">
    ${stop(0, theme.glass, 0.75)}${stop(0.45, theme.glass, 0.32)}${stop(1, theme.glass, 0)}
  </radialGradient>
  <filter id="soft" x="-20%" y="-20%" width="140%" height="140%"><feGaussianBlur stdDeviation="16"/></filter>
  <filter id="softer" x="-20%" y="-20%" width="140%" height="140%"><feGaussianBlur stdDeviation="8"/></filter>
</defs>
<rect width="${size.width}" height="${size.height}" fill="url(#backdrop)"/>
<polygon points="${points([beam.angle + beam.spread, beam.length], [beam.angle - beam.spread, beam.length])}" fill="url(#falloff)" filter="url(#soft)"/>
<polygon points="${points([beam.angle + beam.spread / 3, beam.length], [beam.angle - beam.spread / 3, beam.length])}" fill="url(#core)" filter="url(#softer)"/>
${motes}
<circle cx="${x}" cy="${y}" r="${glow}" fill="url(#glow)"/>
<g transform="translate(${markX} ${markY}) scale(${unit})"><g fill="${theme.body}">${mark.body.map(d => `<path d="${d}"${d.startsWith('M10.5') ? ' fill-rule="evenodd"' : ''}/>`).join('')}</g><circle cx="${mark.lens.x}" cy="${mark.lens.y}" r="${mark.lens.r}" fill="${theme.glass}"/></g>
<path fill="${theme.body}" d="${wordmark.path(wordmarkX, baseline)}"/>
<g fill="${theme.slogan}">${lines.map((line, index) => `<path d="${line.path(size.width / 2 - line.left - line.width / 2, baseline + type.slogan.firstBaseline + index * type.slogan.leading)}"/>`).join('')}</g>
</svg>
`
}

/** The images, by path from the repository root. */
export async function render() {
  await initWasm(readFile(createRequire(import.meta.url).resolve('@resvg/resvg-wasm/index_bg.wasm')))
  const font = fontkit.create(await readFile(fontFile))
  return Object.fromEntries(
    Object.values(themes).map(theme => [
      theme.file,
      Buffer.from(new Resvg(draw(font, theme), {font: {loadSystemFonts: false}}).render().asPng()),
    ]),
  )
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const check = process.argv.includes('--check')
  const stale = []
  for (const [path, image] of Object.entries(await render())) {
    const file = new URL(path, root)
    // A missing image is out of date; any other read error is reported.
    const current = await readFile(file).catch(error => {
      if (error.code === 'ENOENT') return null
      throw error
    })
    if (current?.equals(image)) continue
    if (check) stale.push(path)
    else {
      await writeFile(file, image)
      console.log(`wrote ${fileURLToPath(file)}`)
    }
  }
  if (stale.length) {
    console.error(`Out of date (run npm run social-preview): ${stale.join(', ')}`)
    process.exit(1)
  }
}
