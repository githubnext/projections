#!/usr/bin/env node
// Kit routing: every routed relationship of the built-in renderers' scenarios, as the revision's own renderers draw it
// in the revision's own Inspector, with the facts a routing change moves (rows.mjs). Run on its own (with a scenario
// filter as its argument, `--standalone` and the checkout as the working directory) it prints the extraction:
// `--estimate-text` measures edge label text as the kit does outside a browser, to compare the two, and `--cli=PATH`
// serves the Inspector with another checkout's CLI, as `tools visual-diff` draws a base revision's renderer bundles;
// `--raw=FILE` also writes what each scenario draws, before rows.mjs reads it; `--built-only` draws only the scenarios of
// the renderers built in the checkout.
// rules.yaml holds the rules each revision's extraction is judged by.
//
// It runs the revision's code (its CLI, renderer bundles and kit), built (`npm run tools -- build packages/cli`, then
// `npm run tools -- build packages/renderers/testing`), and Playwright's Chromium
// (`tools/scripts/install-browsers.sh chromium`).
import {writeFileSync} from 'node:fs'
import {request, result} from '@githubnext/projections-sdk/extractor'
import {drawScenarios, knownFades, scenarioSources} from './drawings.mjs'
import {extraction} from './rows.mjs'

const standalone = process.argv.includes('--standalone')
const root = standalone ? process.cwd() : request.root
const filter = process.argv.slice(2).find(argument => !argument.startsWith('--'))
const cli = process.argv.find(argument => argument.startsWith('--cli='))?.slice('--cli='.length)
const scenarios = await drawScenarios(root, {
  filter,
  ...(standalone && cli ? {cli} : {}),
  builtOnly: standalone && process.argv.includes('--built-only'),
  estimate: process.argv.includes('--estimate-text'),
  log: line => process.stderr.write(`${line}\n`),
})
const raw = process.argv.find(argument => argument.startsWith('--raw='))?.slice('--raw='.length)
if (standalone && raw) writeFileSync(raw, JSON.stringify(scenarios))
const document = {schema: 'api/v0', ...extraction(scenarios, scenarioSources(root), knownFades(root))}
if (standalone) process.stdout.write(`${JSON.stringify({protocolVersion: 0, ...document})}\n`)
else result(document)
