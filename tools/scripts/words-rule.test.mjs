/* eslint-disable no-template-curly-in-string -- the cases are source code that holds templates */
import {test} from 'node:test'
import {RuleTester} from 'eslint'
import tseslint from 'typescript-eslint'
import {wordsPlugin} from './words-rule.mjs'

RuleTester.describe = (_name, run) => run()
RuleTester.it = (name, run) => test(name, run)
RuleTester.itOnly = RuleTester.it
const tester = new RuleTester({languageOptions: {parser: tseslint.parser}})

tester.run('words/no-derived-plurals', wordsPlugin.rules['no-derived-plurals'], {
  valid: [
    // Both words written out.
    "const label = `${count} ${count === 1 ? 'file' : 'files'}`",
    'const label = `${count} ${count === 1 ? words.one : words.other}`',
    // A kind nothing names, as written.
    'const label = `${kind} (${count})`',
    // An ending that is the start of the template, or a word that only starts with an s.
    'const url = `s3://${bucket}/${key}`',
    'const text = `${count} seconds`',
    'const text = `${name}seconds`',
    "const mark = ok ? '' : '!'",
    // A unit after a formatted number, and an escape in a raw regular expression.
    'const took = `${seconds.toFixed(1)}s`',
    'const took = `(${Math.round(ms / 1000)}s)`',
    'const pattern = String.raw`--${hue}\\s*`',
  ],
  invalid: [
    {code: 'const label = `${count} ${noun}s`', errors: [{messageId: 'appended', data: {ending: 's'}}]},
    {code: 'const label = `${stem}ies`', errors: [{messageId: 'appended', data: {ending: 'ies'}}]},
    {code: 'const label = `${count} file${count === 1 ? "" : "s"}`', errors: [{messageId: 'chosen', data: {ending: 's'}}]},
    {code: "const label = word + (many ? 's' : '')", errors: [{messageId: 'chosen', data: {ending: 's'}}]},
    {code: "import {humanizeKind} from 'x'", errors: [{messageId: 'removed', data: {name: 'humanizeKind'}}]},
    {code: 'const label = sentenceCase(kind)', errors: [{messageId: 'removed', data: {name: 'sentenceCase'}}]},
    {code: "import {pluralWord as plural} from 'x'", errors: [{messageId: 'removed', data: {name: 'pluralWord'}}]},
    {code: 'const plural = pluralWord(word)', errors: [{messageId: 'removed', data: {name: 'pluralWord'}}]},
  ],
})
