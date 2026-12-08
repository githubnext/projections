// A lint rule for where numbers live: source code names its sizes, thresholds, limits and timings in a constants file
// (`constants.ts`, or modules under a `constants/` directory) and reads them from there, so each has one documented
// definition. A number anywhere else is reported, including one given a name in place (`const gap = 12` in a
// component): ESLint's `no-magic-numbers` lets that through, and this rule's point is where the name is defined.
//
// Allowed everywhere, because naming them would hide nothing:
// - 0, 1, -1 and 2: empty, one, "not found" and halving or doubling;
// - an integer index into an array or tuple (`pair[1]`);
// - a number in a type (`version: 1`, `Tuple[0]`, a `{200: Body}` key), which is a type's literal, not a value.
import {relative} from 'node:path'

/** Values that read the same as any name for them. */
export const allowedNumbers = new Set([0, 1, -1, 2])

/**
 * Whether a file is a constants file: `constants.ts` or a module under a `constants/` directory. Only the path inside
 * the checkout counts, so a checkout under a directory named `constants` doesn't make every file one.
 */
export const isConstantsFile = (filename, cwd) => /(?:^|[/\\])constants(?:\.tsx?|[/\\].+\.tsx?)$/u.test(relative(cwd, filename))

/** The number a literal is written as, with its sign when it has one (`-3` parses as a unary minus on `3`). */
function signed(literal) {
  const {parent} = literal
  const signedBy = parent.type === 'UnaryExpression' && (parent.operator === '-' || parent.operator === '+') ? parent : undefined
  const value = Number(literal.value)
  return {node: signedBy ?? literal, value: signedBy?.operator === '-' ? -value : value, raw: `${signedBy?.operator ?? ''}${literal.raw}`}
}

/** Whether the number is `array[index]`'s index: a whole number, read from an array or a tuple. */
const isIndex = (node, value) =>
  Number.isInteger(value) && node.parent.type === 'MemberExpression' && node.parent.computed && node.parent.property === node

/** Signatures in a type or interface, whose literal keys (`{200: Body}`, `{404(): void}`) are names, not values. */
const typeMembers = new Set(['TSPropertySignature', 'TSMethodSignature'])

/** Whether the number is part of a type rather than a value: a literal type, or the key of a type's member. */
const isType = node => node.parent.type === 'TSLiteralType' || (typeMembers.has(node.parent.type) && node.parent.key === node)

/** @type {import('eslint').Rule.RuleModule} */
const noBareNumbers = {
  meta: {
    type: 'suggestion',
    docs: {description: "Name sizes, thresholds, limits and timings in the package's constants file instead of writing them inline"},
    messages: {
      bare: "Name {{number}} in the package's constants file (constants.ts) with a comment saying what it is, and use the name here.",
    },
    schema: [],
  },
  create(context) {
    if (isConstantsFile(context.filename, context.cwd)) return {}
    return {
      Literal(literal) {
        if (typeof literal.value !== 'number' && typeof literal.value !== 'bigint') return
        const {node, value, raw} = signed(literal)
        if (allowedNumbers.has(value) || isIndex(node, value) || isType(node)) return
        context.report({node, messageId: 'bare', data: {number: raw}})
      },
    }
  },
}

export const constantsPlugin = {rules: {'no-bare-numbers': noBareNumbers}}
