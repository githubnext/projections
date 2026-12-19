import {defineConfig} from 'vite'
import {rendererConfig} from '@githubnext/projections-sdk/vite'

// The renderer's manifest is renderer.json, beside this file: its name, title,
// comparison modes (diff first: a comparison opens in it), and `build`, the
// command Projections runs to build it (`npm run build`, writing dist/). Nobody
// commits dist/: with --trust (in VS Code, a trusted workspace) the viewer, images
// and `projections check` run the build when the sources change. The build
// generates the page's entry: the kit's shell mounts `View` from `view`, and
// under `npm run dev` an edit remounts it in place with the host's current
// state, without reloading the frame.
export default defineConfig({
  ...rendererConfig({view: 'src/view.tsx'}),
  esbuild: {jsx: 'automatic'},
})
