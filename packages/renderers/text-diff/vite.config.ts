import {defineConfig} from 'vite'
import {rendererConfig} from '@githubnext/projections-renderer-sdk/vite'
import {accepts} from './src/accepts.js'
import {declaredNouns} from './src/declared-nouns.js'

export default defineConfig({
  ...rendererConfig({
    entry: 'src/main.tsx',
    name: 'text-diff',
    accepts,
    title: 'Text diff',
    nouns: declaredNouns,
    handles: ['text-diff'],
    comparisonModes: ['diff'],
  }),
  esbuild: {jsx: 'automatic'},
})
