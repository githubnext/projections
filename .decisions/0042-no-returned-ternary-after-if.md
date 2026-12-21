---
id: '0042'
title: After an if, finish with else if / else, not a returned ternary
status: accepted
date: 2026-12-19
kind: decision
supersedes: []
superseded_by: []
keywords:
  - code style
  - style
  - lint
  - eslint
  - ternary
  - ternaries
  - conditional expression
  - conditional operator
  - returned ternary
  - return ternary
  - if statement
  - else if
  - else
  - guard clause
  - early return
  - no-restricted-syntax
  - ternaries/no-returned-after-if
  - readability
paths:
  - "**/*.ts"
  - "**/*.tsx"
  - "**/*.js"
  - "**/*.mjs"
  - "**/*.cjs"
  - tools/scripts/ternaries-rule.mjs
  - eslint.config.js
links:
  - "docs/maintainers/linting.md#rules-of-our-own"
---

# After an if, finish with else if / else, not a returned ternary

## Decision

When a function decides with an `if`, it finishes the decision with `else if`
and `else`, not with a returned ternary after it. That includes a guard clause:
`if (a) return x` followed by `return b ? y : z` is written as `if` / `else if`
/ `else`.

## Why

A decision that starts as statements and ends as an expression reads as two
decisions, and its last two cases hide in one line. Written as one chain, each
case has its own branch, room for a comment and an obvious place for the next
case.

## Implications

- Lint enforces it with `ternaries/no-returned-after-if`
  (`tools/scripts/ternaries-rule.mjs`, selector
  `IfStatement ~ ReturnStatement > ConditionalExpression`), on all TypeScript
  and JavaScript, tests included.
- It targets returned ternaries only. A ternary assigned to a variable and then
  returned, or a returned ternary in a function with no `if`, is fine.
- Existing violations are recorded in `eslint-suppressions.json` and only step
  down ([0011](0011-debt-only-steps-down.md)).

## Rejected alternatives

- A `no-restricted-syntax` entry: suppressions are counted by rule, so this
  rule's recorded violations would also let new engine-contract or host
  violations of that rule through.
- Allowing a returned ternary after a guard clause: the guard clause is the
  first case of the same decision, so splitting it from the rest is the mixed
  form this rule removes.
