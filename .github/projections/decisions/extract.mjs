#!/usr/bin/env node
// Decisions: the repository's decision records (.decisions/, see its README.md), the records they supersede and link
// to, and the paths they govern, as one graph/v0 extraction that a pipeline of named stages draws (rows.mjs).
// Everything is read from the revision's files, never by running anything. rules.yaml holds the rules this extraction
// is judged by, and comparator.yaml says what a change to it means.
import {readFileSync} from 'node:fs'
import {createRequire} from 'node:module'
import path from 'node:path'
import {request, result} from '@githubnext/projections-sdk/extractor'
import {NOT_RECORDS, RECORDS_DIRECTORY, SCHEMA} from './constants.mjs'
import {readRecord} from './record.mjs'
import {extraction} from './rows.mjs'

const repo = request.root
// A YAML parser, from the dependencies installed in the checkout: the extractor's folder holds no packages of its own.
const {parse: parseYaml} = createRequire(path.join(request.checkout ?? repo, 'package.json'))('yaml')
// The revision's own files, as the runner lists them: never ignored scratch output or installed dependencies.
const files = request.files()
const isRecord = file =>
  path.posix.dirname(file) === RECORDS_DIRECTORY && file.endsWith('.md') && !NOT_RECORDS.includes(path.posix.basename(file))
const contentOf = file => readFileSync(path.join(repo, file))
const records = files.filter(isRecord).map(file => readRecord(file, contentOf(file).toString('utf8'), parseYaml))

result({schema: SCHEMA, ...(await extraction({records, files, contentOf}))})
