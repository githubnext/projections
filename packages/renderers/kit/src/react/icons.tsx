import {useLayoutEffect, useState} from 'react'
import {iconGlyphScale, resolveIconVariant, type IconName, type IconVariant} from '@githubnext/projections-renderer-sdk/protocol'
import {resolvedLayersLimit} from '../constants/react.js'

/**
 * An icon from the host's icon vocabulary (the SDK's `iconNames`): a
 * `data-icon` element the SDK's `icons.css` draws as a mask of the theme token
 * `--projections-icon-<name>` in `currentColor`, 1em square. A drawn icon (the
 * SDK's `variantIconNames`) is drawn in `variant` (`filled`, `outline` or
 * `bare`; by default its own, `filled`); any other icon has one form. It is
 * hidden from assistive technology: always put the word it stands for beside it.
 */
export function Icon({name, variant, className}: {name: IconName; variant?: IconVariant; className?: string}) {
  return <span className={`pk-icon${className ? ` ${className}` : ''}`} data-icon={name} data-icon-variant={variant} aria-hidden="true" />
}

/** A computed `mask-image`'s layers, split at the commas between them (not those inside a `url()` or a string). */
function maskLayers(value: string): string[] {
  const layers: string[] = []
  let depth = 0
  let quote = ''
  let start = 0
  for (let index = 0; index < value.length; index++) {
    const character = value.charAt(index)
    if (quote) {
      if (character === '\\') index++
      else if (character === quote) quote = ''
    } else if (character === '"' || character === "'") quote = character
    else if (character === '(') depth++
    else if (character === ')') depth--
    else if (character === ',' && depth === 0) {
      layers.push(value.slice(start, index))
      start = index + 1
    }
  }
  layers.push(value.slice(start))
  return layers
}

/** A mask layer's image URL, or '' for a layer that draws nothing (`none`, an empty gradient). */
function layerImage(layer: string): string {
  const trimmed = layer.trim()
  if (!trimmed.startsWith('url(') || !trimmed.endsWith(')')) return ''
  const inner = trimmed.slice('url('.length, -1).trim()
  const quote = inner.charAt(0)
  const quoted = (quote === '"' || quote === "'") && inner.endsWith(quote)
  return (quoted ? inner.slice(1, -1) : inner).replaceAll(/\\(.)/gu, '$1').trim()
}

/**
 * The image layers `icons.css` masks an icon with, resolved in the document, each in its place: its glyph, then its
 * variant's frame if it has one (a filled icon's disc or an outline icon's ring). A layer that draws nothing, such
 * as a token a host sets to `none`, is '', so the frame is never taken for the glyph.
 */
const resolvedLayers = new Map<string, string[]>()
function iconLayers(name: IconName, variant: IconVariant | undefined): string[] {
  if (typeof document === 'undefined' || !(document.body as HTMLElement | null)) return []
  // Tokens change only when the host's environment does, which rewrites the root's style.
  const key = `${name}\n${variant ?? ''}\n${document.documentElement.getAttribute('style') ?? ''}`
  const cached = resolvedLayers.get(key)
  if (cached) return cached
  const probe = document.createElement('span')
  probe.setAttribute('data-icon', name)
  if (variant) probe.setAttribute('data-icon-variant', variant)
  probe.setAttribute('aria-hidden', 'true')
  probe.style.cssText = 'position: absolute; width: 0; height: 0; overflow: hidden; visibility: hidden; pointer-events: none'
  document.body.append(probe)
  const style = getComputedStyle(probe)
  const value = style.getPropertyValue('mask-image') || style.getPropertyValue('-webkit-mask-image')
  probe.remove()
  const layers = maskLayers(value).map(layerImage)
  if (resolvedLayers.size > resolvedLayersLimit) resolvedLayers.clear()
  resolvedLayers.set(key, layers)
  return layers
}

/**
 * An icon inside SVG: a `size` square whose top-left corner is at `x`, `y`,
 * drawn in the SVG's `color`. It is SVG throughout (a rect in `currentColor`
 * under an SVG mask of the icon's images, which the SDK's `icons.css`
 * resolves from the theme tokens), so it follows every transform the
 * drawing is under: CSS masks inside a `foreignObject` don't in WebKit. A
 * drawn icon is drawn in `variant` as `Icon` draws it: filled, its disc with the
 * glyph cut out; outline, the glyph in its ring; bare, the glyph alone.
 */
export function SvgIcon({
  name,
  variant,
  x,
  y,
  size,
  className,
}: {
  name: IconName
  variant?: IconVariant
  x: number
  y: number
  size: number
  className?: string
}) {
  const [layers, setLayers] = useState<string[]>([])
  // The tokens change only with the host's environment, which rewrites the root's style.
  const environment = typeof document === 'undefined' ? '' : (document.documentElement.getAttribute('style') ?? '')
  useLayoutEffect(() => {
    const resolved = iconLayers(name, variant)
    setLayers(current => (current.join('\n') === resolved.join('\n') ? current : resolved))
  }, [name, variant, environment])
  const [glyph = '', frame = ''] = layers
  const drawn = resolveIconVariant(name, variant)
  const cut = drawn === 'filled' && frame !== ''
  // A variant at another stroke than the badge's draws its glyph scaled about the centre.
  const scale = iconGlyphScale(name, variant)
  const inset = (1 - scale) / 2
  // Definitions in the icon's own box units, so every icon of a name and variant shares one id and frames stay deterministic.
  const id = `pk-icon-${name}-${drawn}`
  const image = (href: string, white: boolean, scaled = false) => (
    <image
      href={href}
      x={scaled ? inset : 0}
      y={scaled ? inset : 0}
      width={scaled ? scale : 1}
      height={scaled ? scale : 1}
      preserveAspectRatio="xMidYMid meet"
      {...(white ? {filter: 'url(#pk-icon-white)'} : {})}
    />
  )
  return (
    <g className={`pk-svg-icon${className ? ` ${className}` : ''}`} data-icon={name} data-icon-variant={variant} aria-hidden="true">
      {(glyph || frame) && (
        <>
          <defs>
            {/* Images are black shapes on transparent: white where the icon paints, black where a filled glyph cuts out. */}
            <filter id="pk-icon-white" x="0" y="0" width="1" height="1" colorInterpolationFilters="sRGB">
              <feColorMatrix type="matrix" values="0 0 0 0 1  0 0 0 0 1  0 0 0 0 1  0 0 0 1 0" />
            </filter>
            <mask id={id} maskUnits="objectBoundingBox" maskContentUnits="objectBoundingBox" x="0" y="0" width="1" height="1">
              {/* The frame at full size; the glyph cut out of a filled icon's disc, else painted, scaled for its variant. */}
              {frame && image(frame, true)}
              {glyph && image(glyph, !cut, true)}
            </mask>
          </defs>
          <rect x={x} y={y} width={size} height={size} fill="currentColor" stroke="none" mask={`url(#${id})`} />
        </>
      )}
    </g>
  )
}
