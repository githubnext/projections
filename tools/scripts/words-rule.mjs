// A lint rule against English word rules: Projections never derives a word from another, so no plural, singular or
// suffix is made at run time. A count's words are declared, for one item and for any other count (a renderer's
// `declaredNouns`, a `{one, other}` pair, two literals in a ternary), and a kind nothing names is written as written
// (`kindCountText`: `service (3)`). Reported:
// - a template that appends an ending to a value (`${word}s`, `${noun}es`, `${stem}ies`);
// - a conditional that picks an ending (`count === 1 ? '' : 's'`, `many ? 's' : ''`);
// - the names of the word rules this rule replaced (`humanizeKind`, `pluralWord`, `pluralKind`, `pluralOf`,
//   `kindWords`, `adjectivalKind`, `sentenceCase`), so none comes back under its old name.
import {noDerivedCasing} from './casing-rule.mjs'

/** Endings a template could add to the value before it. */
const endings = /^(?:s|es|ies)(?![\p{L}\p{N}])/u

/** Endings a conditional could choose between, with the empty string. */
const endingLiterals = new Set(['s', 'es', 'ies'])

/** The word rules this rule replaced. */
export const removedWordRules = new Set([
  'humanizeKind',
  'pluralWord',
  'pluralKind',
  'pluralOf',
  'kindWords',
  'adjectivalKind',
  'sentenceCase',
])

const isLiteral = (node, value) => node.type === 'Literal' && node.value === value

/** Methods that format a number, which a unit such as seconds may follow: `${elapsed.toFixed(1)}s`. */
const numberFormats = new Set(['toFixed', 'toPrecision'])

/** `Math`'s rounding, whose result a unit such as seconds may follow: `${Math.round(ms / 1000)}s`. */
const roundings = new Set(['round', 'floor', 'ceil', 'trunc'])

/** Whether a call formats or rounds a number, so an `s` after it is a unit (seconds), not an ending. */
const isFormattedNumber = node => {
  if (node?.type !== 'CallExpression' || node.callee.type !== 'MemberExpression') return false
  const {object, property} = node.callee
  return numberFormats.has(property.name) || (object.type === 'Identifier' && object.name === 'Math' && roundings.has(property.name))
}

/** @type {import('eslint').Rule.RuleModule} */
const noDerivedPlurals = {
  meta: {
    type: 'problem',
    docs: {description: 'Declare a count\u2019s words for one and for any other count instead of deriving an ending'},
    messages: {
      appended:
        'This appends `{{ending}}` to a value. Declare the words for one and for any other count (a `{one, other}` pair, the noun a renderer declares), or write a kind nothing names as written (`kindCountText`).',
      chosen:
        'This picks an ending (`\u2019\u2019` or `{{ending}}`). Write both words out: `count === 1 ? \u2019file\u2019 : \u2019files\u2019`.',
      removed: '`{{name}}` derived words from words; declare them instead (`declaredNouns`, `kindCountText`).',
    },
    schema: [],
  },
  create(context) {
    return {
      TemplateLiteral(template) {
        template.quasis.forEach((quasi, index) => {
          // The source text: in a `String.raw` regular expression, `\s` is no ending.
          const ending = index > 0 ? endings.exec(quasi.value.raw)?.[0] : undefined
          if (!ending || isFormattedNumber(template.expressions[index - 1])) return
          context.report({node: quasi, messageId: 'appended', data: {ending}})
        })
      },
      ConditionalExpression(conditional) {
        const {consequent, alternate} = conditional
        for (const [empty, ending] of [
          [consequent, alternate],
          [alternate, consequent],
        ]) {
          if (isLiteral(empty, '') && ending.type === 'Literal' && endingLiterals.has(ending.value)) {
            context.report({node: conditional, messageId: 'chosen', data: {ending: ending.value}})
            return
          }
        }
      },
      Identifier(identifier) {
        if (!removedWordRules.has(identifier.name)) return
        // An import names it twice, as imported and as local: once is enough. A renamed import (`as plural`) is
        // reported by its imported name, since its local name is no longer the removed one.
        const {parent} = identifier
        const renamed = parent.type === 'ImportSpecifier' && parent.local.name !== identifier.name
        if (parent.type === 'ImportSpecifier' && parent.imported === identifier && parent.local !== identifier && !renamed) return
        context.report({node: identifier, messageId: 'removed', data: {name: identifier.name}})
      },
    }
  },
}

export const wordsPlugin = {rules: {'no-derived-plurals': noDerivedPlurals, 'no-derived-casing': noDerivedCasing}}
