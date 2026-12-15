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

tester.run('words/no-derived-casing', wordsPlugin.rules['no-derived-casing'], {
  valid: [
    // Words written out, and text shown as written.
    "const title = label ? `${label} removed` : 'Removed'",
    'const title = `${status}${on}`',
    // Raising a whole value is no derived first letter: a constant's name, a hexadecimal digit.
    'const name = key.toUpperCase()',
    'const hex = digit.toString(16).toUpperCase()',
    // A first character read for anything else.
    'const initial = name[0]',
    "const words = text.replace(/^-+/u, '')",
    // A whole value raised, through a pattern that matches all of it.
    'const shout = text.replace(/^.*$/u, value => value.toUpperCase())',
    // An array's first element, and a replacer that raises something other than its match, are whole values.
    "const first = ['hello', 'world'][0].toUpperCase()",
    // Without types, an element of an array or of a value of unknown kind isn't taken for a character.
    "const words = ['hello']; const first = words[0].toUpperCase()",
    "const words = ['hello']; const first = words.at(0)?.toUpperCase()",
    'const first = labels[0].toUpperCase()',
    "const quoted = text.replace(/^./u, '.toUpperCase(')",
    'const keyed = text.replace(/^./u, () => key.toUpperCase())',
  ],
  invalid: [
    {code: 'const label = `${words.charAt(0).toUpperCase()}${words.slice(1)}`', errors: [{messageId: 'raised'}]},
    // Without types, a string evident from its definition: a string method's result, `String(…)`, a literal.
    {
      code: "const status = name.trim(); const label = `${status[0]?.toUpperCase() ?? ''}${status.slice(1)}`",
      errors: [{messageId: 'raised'}],
    },
    {code: 'const text = String(value); const label = text.at(0).toLocaleUpperCase() + text.slice(1)', errors: [{messageId: 'raised'}]},
    {code: "const label = 'word'[0].toUpperCase()", errors: [{messageId: 'raised'}]},
    {code: 'const label = text.slice(0, 1).toUpperCase() + text.slice(1)', errors: [{messageId: 'raised'}]},
    // Through a non-null assertion, in TypeScript.
    {code: 'const words = `${name}`; const label = `${words[0]!.toUpperCase()}${words.slice(1)}`', errors: [{messageId: 'raised'}]},
    {code: 'const label = text.replace(/^./u, letter => letter.toUpperCase())', errors: [{messageId: 'raised'}]},
    {code: 'const label = text.replaceAll(/\\b\\w/gu, letter => letter.toUpperCase())', errors: [{messageId: 'raised'}]},
  ],
})
