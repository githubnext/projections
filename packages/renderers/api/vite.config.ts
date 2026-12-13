import {defineConfig} from 'vite'
import {rendererConfig} from '@githubnext/projections-renderer-sdk/vite'
import {accepts} from './src/accepts.js'
import {declaredNouns} from './src/declared-nouns.js'

export default defineConfig({
  ...rendererConfig({
    entry: 'src/main.tsx',
    name: 'api',
    accepts,
    title: 'API',
    nouns: declaredNouns,
    handles: ['api'],
    comparisonModes: ['side-by-side', 'diff'],
  }),
  esbuild: {jsx: 'automatic'},
})
