// A lint rule against English word rules: Projections never derives a word from another, so no plural, singular or
// suffix is made at run time. A count's words are declared, for one item and for any other count (a renderer's
// `declaredNouns`, a `{one, other}` pair, two literals in a ternary), and a kind nothing names is written as written
// (`kindCountText`: `service (3)`). Reported:
// - a template that appends an ending to a value (`${word}s`, `${noun}es`, `${stem}ies`);
// - a conditional that picks an ending (`count === 1 ? '' : 's'`, `many ? 's' : ''`);
// - the names of the word rules this rule replaced (`humanizeKind`, `pluralWord`, `pluralKind`, `pluralOf`,
//   `kindWords`, `adjectivalKind`, `sentenceCase`), so none comes back under its old name.
import ts from 'typescript'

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

/** Methods that raise a string's case. */
const raisers = new Set(['toUpperCase', 'toLocaleUpperCase'])

/** `node` without the optional chains and non-null assertions around it (`text[0]!`, `text?.[0]`). */
const unchained = node => (node?.type === 'ChainExpression' || node?.type === 'TSNonNullExpression' ? unchained(node.expression) : node)

/** Whether a call names a method (`text.charAt(0)`), with these literal arguments. */
const isMethodCall = (node, names, args) =>
  node?.type === 'CallExpression' &&
  node.callee.type === 'MemberExpression' &&
  names.has(node.callee.property.name) &&
  node.arguments.length === args.length &&
  args.every((value, index) => isLiteral(node.arguments[index], value))

/** Methods that only return a string, whatever they are called on. */
const stringMethods = new Set([
  'trim',
  'trimStart',
  'trimEnd',
  'toLowerCase',
  'toLocaleLowerCase',
  'replace',
  'replaceAll',
  'padStart',
  'padEnd',
  'normalize',
  'repeat',
  'join',
  'toString',
])

/**
 * Whether an untyped expression evidently holds a string: a string or template literal, `String(…)`, a string method's
 * result, or a variable whose one definition is one of those. Anything else (an array, a value of unknown kind) isn't
 * taken for one.
 */
const isEvidentString = (node, context, seen = new Set()) => {
  if (!node || seen.has(node)) return false
  seen.add(node)
  if (node.type === 'Literal') return typeof node.value === 'string'
  if (node.type === 'TemplateLiteral') return true
  if (node.type === 'CallExpression') {
    const callee = unchained(node.callee)
    if (callee?.type === 'Identifier') return callee.name === 'String'
    return callee?.type === 'MemberExpression' && !callee.computed && stringMethods.has(callee.property.name)
  }
  if (node.type !== 'Identifier') return false
  const variable = context.sourceCode.getScope(node).references.find(reference => reference.identifier === node)?.resolved
  const [definition, ...others] = variable?.defs ?? []
  if (others.length || definition?.node.type !== 'VariableDeclarator' || definition.node.id !== definition.name) return false
  return isEvidentString(definition.node.init, context, seen)
}

/**
 * Whether `node` holds a string: by its type where the linter has a TypeScript program for the file, else only on
 * evidence (`isEvidentString`), so a file without types never takes an array's element for a character.
 */
const isString = (node, context) => {
  const services = context.sourceCode.parserServices
  if (services?.program && services.esTreeNodeToTSNodeMap) {
    const checker = services.program.getTypeChecker()
    const type = checker.getTypeAtLocation(services.esTreeNodeToTSNodeMap.get(node))
    const parts = type.isUnion() ? type.types : [type]
    return parts.every(part => (part.flags & ts.TypeFlags.StringLike) !== 0 || (part.flags & ts.TypeFlags.Nullable) !== 0)
  }
  return isEvidentString(node, context)
}

/**
 * Whether an expression is a string's first character: `text[0]` and `text.at(0)` of a string, `text.charAt(0)`,
 * `text.slice(0, 1)`. An array's first element (`labels[0]`) is a whole value.
 */
const isFirstCharacter = (node, context) => {
  const value = unchained(node)
  if (value?.type === 'MemberExpression' && value.computed && isLiteral(value.property, 0)) {
    return isString(unchained(value.object), context)
  }
  if (isMethodCall(value, new Set(['at']), [0])) return isString(unchained(value.callee.object), context)
  return isMethodCall(value, new Set(['charAt']), [0]) || isMethodCall(value, new Set(['slice', 'substring', 'substr']), [0, 1])
}

/** Whether a node, or any node inside it, passes `test`. */
const contains = (node, test) => {
  if (!node || typeof node.type !== 'string') return false
  if (test(node)) return true
  return Object.entries(node).some(([key, child]) => {
    if (key === 'parent') return false
    if (Array.isArray(child)) return child.some(item => contains(item, test))
    return typeof child === 'object' && child !== null && contains(child, test)
  })
}

/** Whether a replacer function raises the case of what it is handed: `letter => letter.toUpperCase()`. */
const raisesItsMatch = replacer => {
  if (replacer?.type !== 'ArrowFunctionExpression' && replacer?.type !== 'FunctionExpression') return false
  const [match] = replacer.params
  if (match?.type !== 'Identifier') return false
  return contains(replacer.body, node => {
    if (node.type !== 'CallExpression') return false
    const callee = unchained(node.callee)
    if (callee?.type !== 'MemberExpression' || !raisers.has(callee.property.name)) return false
    const receiver = unchained(callee.object)
    return receiver?.type === 'Identifier' && receiver.name === match.name
  })
}

/**
 * Whether a regular expression literal selects one character at a word's start: `/^./`, `/^\w/`, `/\b[a-z]/g`. A pattern
 * that goes on past it (`/^.*$/`, the whole value) raises more than a first letter.
 */
const matchesWordStart = node =>
  node?.type === 'Literal' && node.regex !== undefined && /^(?:\^|\\b)(?:\.|\\w|\\p\{[^}]*\}|\[[^\]]*\])$/u.test(node.regex.pattern)

/** @type {import('eslint').Rule.RuleModule} */
const noDerivedCasing = {
  meta: {
    type: 'problem',
    docs: {description: 'Declare a word as it starts a label instead of raising the case of its first letter'},
    messages: {
      raised:
        'This raises the case of a word\u2019s first letter. Write the word as it starts a label (a literal, a declared label) or show the text as written.',
    },
    schema: [],
  },
  create(context) {
    const report = node => context.report({node, messageId: 'raised'})
    return {
      CallExpression(call) {
        const callee = unchained(call.callee)
        if (callee?.type !== 'MemberExpression') return
        // `text[0].toUpperCase()`, `text.charAt(0).toLocaleUpperCase()` and the like.
        if (raisers.has(callee.property.name) && isFirstCharacter(callee.object, context)) report(call)
        // `text.replace(/^./, letter => letter.toUpperCase())`, `/\b\w/g` likewise.
        if (['replace', 'replaceAll'].includes(callee.property.name) && matchesWordStart(call.arguments[0])) {
          if (raisesItsMatch(call.arguments[1])) report(call)
        }
      },
    }
  },
}

export const wordsPlugin = {rules: {'no-derived-plurals': noDerivedPlurals, 'no-derived-casing': noDerivedCasing}}
