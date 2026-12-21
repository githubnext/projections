// A lint rule for how a decision ends (docs/maintainers/linting.md#rules-of-our-own). A function that decides with an
// `if`, guard clauses included, finishes with `else if` / `else` rather than a returned ternary after it. Only a ternary
// that is the returned value is reported: one assigned to a variable and then returned, or returned from a function with
// no `if`, is fine. Its own rule, not a `no-restricted-syntax` entry, so the violations recorded in
// eslint-suppressions.json don't also stand in for the contracts that rule enforces.

/** @type {import('eslint').Rule.RuleModule} */
const noReturnedAfterIf = {
  meta: {
    type: 'suggestion',
    docs: {description: 'After an if, finish with else if / else rather than a returned ternary'},
    messages: {returned: 'After an if, finish with else if / else rather than a returned ternary.'},
    schema: [],
  },
  create(context) {
    return {
      'IfStatement ~ ReturnStatement > ConditionalExpression'(node) {
        context.report({node, messageId: 'returned'})
      },
    }
  },
}

export const ternariesPlugin = {rules: {'no-returned-after-if': noReturnedAfterIf}}
