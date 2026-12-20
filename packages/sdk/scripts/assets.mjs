// Copies what tsdown doesn't build into the package: the SDK's icon tokens and font faces (`fonts.css`, its URLs
// rewritten to this package's `vendor/fonts`); the kit's stylesheets, `base.css` (its imports of the icons and fonts
// rewritten to this package's copies) and `react.css` (which imports `base.css`), each with its partials inlined in
// order; and the SDK's vendored linguist data and fonts, each with its licenses and `vendor.json`.
import {cp, mkdir, readFile, rm, writeFile} from 'node:fs/promises'
import {fileURLToPath} from 'node:url'

const root = fileURLToPath(new URL('../', import.meta.url))
const sdk = new URL('../../renderers/sdk/', import.meta.url)
const kit = new URL('../../renderers/kit/', import.meta.url)
await mkdir(`${root}dist/renderer`, {recursive: true})
await mkdir(`${root}dist/kit`, {recursive: true})
await cp(new URL('icons.css', sdk), `${root}dist/renderer/icons.css`)
const faces = await readFile(new URL('fonts.css', sdk), 'utf8')
if (!faces.includes("url('./vendor/fonts/")) throw new Error("The SDK's fonts.css no longer reads its fonts from ./vendor/fonts/")
await writeFile(`${root}dist/renderer/fonts.css`, faces.replaceAll("url('./vendor/fonts/", "url('../../vendor/fonts/"))

/** The kit stylesheet `name` with its partials (`styles/*.css`, a generated one among them) inlined where it imports them. */
async function inlined(name) {
  const entry = await readFile(new URL(name, kit), 'utf8')
  const partials = /^@import '\.\/(styles\/[a-z][a-z.-]*\.css)';\n/gmu
  const styles = (
    await Promise.all(entry.split(partials).map((part, index) => (index % 2 ? readFile(new URL(part, kit), 'utf8') : part)))
  ).join('')
  if (/^@import '\.\/(?!base\.css')/mu.test(styles)) throw new Error(`The kit's ${name} imports a file this script doesn't inline`)
  return styles
}

const icons = "@import '@githubnext/projections-renderer-sdk/icons.css';"
const fonts = "@import '@githubnext/projections-renderer-sdk/fonts.css';"
const base = await inlined('base.css')
if (!base.startsWith(`${icons}\n${fonts}\n`)) throw new Error(`The kit's base.css no longer starts with ${icons} and ${fonts}`)
await writeFile(
  `${root}dist/kit/base.css`,
  base.replace(icons, "@import '../renderer/icons.css';").replace(fonts, "@import '../renderer/fonts.css';"),
)
const react = await inlined('react.css')
if (!react.includes("@import './base.css';")) throw new Error("The kit's react.css no longer imports base.css")
await writeFile(`${root}dist/kit/react.css`, react)
// Each vendored directory replaces its copy, so a file renamed or removed upstream doesn't stay in the package.
for (const name of ['linguist', 'fonts']) {
  await rm(`${root}vendor/${name}/`, {recursive: true, force: true})
  await cp(new URL(`vendor/${name}/`, sdk), `${root}vendor/${name}/`, {recursive: true})
}
