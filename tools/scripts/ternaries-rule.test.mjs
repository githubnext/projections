import {test} from 'node:test'
import {RuleTester} from 'eslint'
import tseslint from 'typescript-eslint'
import {ternariesPlugin} from './ternaries-rule.mjs'

RuleTester.describe = (_name, run) => run()
RuleTester.it = (name, run) => test(name, run)
RuleTester.itOnly = RuleTester.it
const tester = new RuleTester({languageOptions: {parser: tseslint.parser}})

tester.run('ternaries/no-returned-after-if', ternariesPlugin.rules['no-returned-after-if'], {
  valid: [
    // The decision as one chain.
    'function f(a, b) { if (a) { return 1 } else if (b) { return 2 } else { return 3 } }',
    // A ternary with no if before it.
    'function f(b) { return b ? 2 : 3 }',
    // A ternary assigned before it is returned.
    'function f(a, b) { if (a) return 1; const value = b ? 2 : 3; return value }',
    // A ternary in the else branch, or in a function nested after the if.
    'function f(a, b) { if (a) return 1; else return b ? 2 : 3 }',
    'function f(a, b) { if (a) return 1; return () => { return b ? 2 : 3 } }',
  ],
  invalid: [
    // A guard clause, then a returned ternary.
    {code: 'function f(a, b) { if (a) return 1; return b ? 2 : 3 }', errors: [{messageId: 'returned'}]},
    // Any if before it, and a parenthesized ternary.
    {code: 'function f(a, b) { if (a) { g() } else { h() } return b ? 2 : 3 }', errors: [{messageId: 'returned'}]},
    {code: 'function f(a, b) { if (a) g(); return (b ? 2 : 3) }', errors: [{messageId: 'returned'}]},
  ],
})
