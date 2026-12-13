import {defineConfig} from 'vite'
import {rendererConfig} from '@githubnext/projections-renderer-sdk/vite'
import {accepts} from './src/accepts.js'
import {declaredNouns} from './src/declared-nouns.js'

export default defineConfig({
  ...rendererConfig({
    entry: 'src/main.tsx',
    name: 'database',
    accepts,
    title: 'Database',
    nouns: declaredNouns,
    handles: ['database', 'schema'],
    comparisonModes: ['side-by-side', 'animated', 'swipe', 'diff'],
  }),
  esbuild: {jsx: 'automatic'},
})
