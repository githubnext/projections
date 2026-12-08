// A lint rule for where numbers live: source code names its sizes, thresholds, limits and timings in a constants file
// (`constants.ts`, or modules under a `constants/` directory) and reads them from there, so each has one documented
// definition. A number anywhere else is reported, including one given a name in place (`const gap = 12` in a
// component): ESLint's `no-magic-numbers` lets that through, and this rule's point is where the name is defined.
//
// Allowed everywhere, because naming them would hide nothing:
// - 0, 1, -1 and 2: empty, one, "not found" and halving or doubling;
// - a whole, non-negative index into something with a length: an array, a tuple, a string, a typed array (`pair[1]`).
//   A key of a numeric-keyed object (`timeoutsByStatus[500]`) is a value and is reported.
// - a number in a type (`version: 1`, `Tuple[0]`, a `{200: Body}` key), which is a type's literal, not a value.
import {relative} from 'node:path'
import ts from 'typescript'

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

/**
 * Whether the number is an element index: a whole, non-negative number read from an object whose type has a numeric
 * `length` (arrays, tuples, strings, typed arrays). Without type information (a file outside every tsconfig.json), any
 * whole, non-negative computed member counts.
 */
function isIndex(node, value, services) {
  const member = node.parent
  if (!Number.isInteger(value) || value < 0 || member.type !== 'MemberExpression' || !member.computed || member.property !== node) {
    return false
  }
  if (!services?.program || !services.esTreeNodeToTSNodeMap) return true
  const checker = services.program.getTypeChecker()
  const object = checker.getNonNullableType(checker.getTypeAtLocation(services.esTreeNodeToTSNodeMap.get(member.object)))
  const length = object.getProperty('length')
  return length !== undefined && isNumeric(checker.getTypeOfSymbol(length))
}

/** Whether a type is a number: `number`, a number literal, or a union of them (an optional tuple element's length). */
function isNumeric(type) {
  return type.isUnion() ? type.types.every(isNumeric) : (type.flags & ts.TypeFlags.NumberLike) !== 0
}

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
    const services = context.sourceCode.parserServices
    return {
      Literal(literal) {
        if (typeof literal.value !== 'number' && typeof literal.value !== 'bigint') return
        const {node, value, raw} = signed(literal)
        if (allowedNumbers.has(value) || isIndex(node, value, services) || isType(node)) return
        context.report({node, messageId: 'bare', data: {number: raw}})
      },
    }
  },
}

export const constantsPlugin = {rules: {'no-bare-numbers': noBareNumbers}}
