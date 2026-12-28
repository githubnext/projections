// The renderer build's entry: the one `rendererConfig` generates for a `view`, and an `entry` of the renderer's own.
import type {Plugin} from 'vite'
import {resolveFile} from '../build/dev-server.mjs'
import type {RendererCapabilities} from './protocol.js'
import {styleImports} from './source-build.js'
import type {RendererBuildOptions} from './vite.js'

/** The entry `rendererConfig` generates for a `view`, as modules import it. */
export const rendererEntryId = 'virtual:projections-renderer-entry'
const resolvedEntryId = `\0${rendererEntryId}`
/** The generated entry's URL on a development server. */
export const devEntryUrl = `/@id/__x00__${rendererEntryId}`
export const defaultKit = '@githubnext/projections-sdk/kit'

/**
 * The entry module `rendererConfig` generates for the view module at `path` (absolute, `/`-separated): the kit's
 * React styles, the view's `View` (or default) export mounted with `mountRenderer`, the capabilities from the build
 * options, the catalogs in the renderer's `messages/<locale>.json` files (`MountOptions.catalogs`) and the view's own
 * `options` export (`ViewOptions`), and a hot update that remounts it in place.
 */
export function rendererEntrySource(path: string, options: Omit<RendererBuildOptions, 'entry' | 'outDir'>): string {
  const kit = options.kit ?? defaultKit
  const capabilities: RendererCapabilities = {
    ...options.capabilities,
    changeHighlighting: options.changeHighlighting ?? 'supported',
    ...(options.comparisonModes ? {comparisonModes: [...options.comparisonModes]} : {}),
  }
  const json = (value: unknown) => JSON.stringify(value)
  return `import ${json(`${kit}/react.css`)}
${styleImports(options.styles)}import {mountRenderer} from ${json(`${kit}/react`)}
import * as view from ${json(path)}

// Each of these exports is optional, so the view's exports are looked up as an object.
const {View, default: fallback, options: viewOptions} = {...view}
const component = View ?? fallback
if (typeof component !== 'function')
  throw new Error(${json(`${options.view ?? path} exports no renderer component: export it as \`View\` or as the default export`)})
// The view's catalogs, \`messages/<locale>.json\` beside it, by locale.
const catalogFiles = import.meta.glob('/messages/*.json', {eager: true, import: 'default'})
const catalogs = Object.fromEntries(
  Object.entries(catalogFiles).map(([file, catalog]) => [file.slice(file.lastIndexOf('/') + 1, -'.json'.length), catalog]),
)
const renderer = mountRenderer(component, {
  ${options.nouns ? `nouns: JSON.parse(${json(json(options.nouns))}),\n  ` : ''}...(Object.keys(catalogs).length ? {catalogs} : {}),
  ...viewOptions,
  name: ${json(options.name)},
  ${options.accepts ? `accepts: ${json(options.accepts)},\n  ` : ''}capabilities: ${json(capabilities)},
})
if (import.meta.hot) {
  import.meta.hot.dispose(() => renderer.unmount())
  import.meta.hot.accept()
}
`
}

/** Remounts an entry's renderer in place on a hot update: `mountRenderer` replaces an earlier mount in the document. */
const hotAccept = '\nif (import.meta.hot) import.meta.hot.accept()\n'

/**
 * The renderer's entry. With `view`, generates it (`rendererEntrySource`) as `rendererEntryId`, for the build and the
 * development server. With `entry`, the development server makes an entry module that calls `mountRenderer` accept
 * its own hot updates, unless it handles `import.meta.hot` itself, so an edit remounts the renderer in place instead
 * of reloading the frame.
 */
export function rendererEntryPlugin(options: Omit<RendererBuildOptions, 'outDir'>): Plugin {
  let root = ''
  let serve = false
  const file = (path: string) => resolveFile(root, path)
  return {
    name: 'projections-renderer-entry',
    configResolved(config) {
      root = config.root
      serve = config.command === 'serve'
    },
    buildStart() {
      const path = options.view ?? options.entry
      if (path && !file(path).exists) {
        this.error(`The renderer's ${options.view ? 'view' : 'entry'} ${path} doesn't exist (rendererConfig in vite.config.ts)`)
      }
      const missing = (options.styles ?? []).find(style => !file(style).exists)
      if (missing) this.error(`The renderer's stylesheet ${missing} doesn't exist (its styles)`)
    },
    resolveId(id) {
      return id === rendererEntryId || id === resolvedEntryId ? resolvedEntryId : null
    },
    load(id) {
      if (id !== resolvedEntryId) return null
      if (!options.view) return this.error(`${rendererEntryId} is generated for rendererConfig({view}) only`)
      return rendererEntrySource(file(options.view).path, {
        ...options,
        ...(options.styles ? {styles: options.styles.map(style => file(style).path)} : {}),
      })
    },
    transform(code, id) {
      if (!options.entry || id.split('?')[0] !== file(options.entry).path) return null
      const styles = styleImports(options.styles?.map(style => file(style).path))
      const accepts = serve && /\bmountRenderer\s*\(/u.test(code) && !code.includes('import.meta.hot')
      if (!styles && !accepts) return null
      return {code: styles + code + (accepts ? hotAccept : ''), map: null}
    },
  }
}
