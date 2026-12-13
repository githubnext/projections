import {defineConfig} from 'vite'
import {rendererConfig} from '@githubnext/projections-renderer-sdk/vite'
import {accepts} from './src/accepts.js'
import {declaredNouns} from './src/declared-nouns.js'

export default defineConfig({
  ...rendererConfig({
    entry: 'src/main.tsx',
    name: 'github-actions',
    accepts,
    title: 'GitHub Actions',
    nouns: declaredNouns,
    handles: ['github-actions'],
    comparisonModes: ['side-by-side', 'diff'],
  }),
  esbuild: {jsx: 'automatic'},
})
