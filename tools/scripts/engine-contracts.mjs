// Decisions the engine owns, which code outside it must ask the engine for rather than re-derive. Each is an ESLint
// `no-restricted-syntax` entry, applied to source files outside the engine here and, by importing this module, in
// repositories that embed this workspace. Tests (engine-contracts.test.mjs) pin what each one catches.

const pair = 'Whether two extractions can be compared is the engine’s decision: call `engine.pair(before, after)`.'

const review =
  'Whether a comparison changed, and how many changes of each kind it has, is the engine’s review: call `engine.review(comparison)`, read a batch item’s `status` and `review`, or read the `review` a host gives a view or renderer, and word it with `reviewSentence`.'

/**
 * Selector attributes for `<path>` being a comparison's `changes`: `comparison.changes` or `x.comparison.changes`, each
 * alternative with `extra` attributes too.
 */
const comparisonChanges = (path, extra = '') =>
  `${extra}[${path}.property.name='changes'][${path}.object.name='comparison'], ${extra}[${path}.property.name='changes'][${path}.object.property.name='comparison']`

/** Selector attributes for `<path>` being some of a comparison's changes: `comparison.changes.filter(…)`. */
const filteredChanges = path => comparisonChanges(`${path}.callee.object`, `[${path}.callee.property.name='filter']`)

/** A count of some of a comparison's changes: `comparison.changes.filter(…).length`. */
const filteredCount = `MemberExpression[property.name='length']:matches(${filteredChanges('object')})`

/** A count of a comparison's changes, all or some: `comparison.changes.length` or `comparison.changes.filter(…).length`. */
const changeCount = `MemberExpression[property.name='length']:matches(${comparisonChanges('object')}, ${filteredChanges('object')})`

/** Where a value is decided on: a condition, a comparison, a negation or an `if`. */
const decision = ":matches(BinaryExpression, LogicalExpression, UnaryExpression[operator='!'], ConditionalExpression, IfStatement)"

/** Where a value is shown: a template literal or JSX. */
const shown = ':matches(TemplateLiteral, JSXExpressionContainer)'

export const engineContracts = [
  {
    // `before.provenance.definitionDigest !== after.provenance.definitionDigest`
    selector:
      "BinaryExpression[operator=/^[!=]==?$/][left.property.name='definitionDigest'][left.object.property.name='provenance'][right.property.name='definitionDigest'][right.object.property.name='provenance']",
    message: pair,
  },
  {
    // `isDeepStrictEqual(before.provenance.definition, after.provenance.definition)`, or any deep equality over one
    selector:
      "CallExpression:matches([callee.name=/^(isDeepStrictEqual|isDeepEqual|deepEqual|deepStrictEqual|isEqual|sameJson)$/], [callee.property.name=/^(isDeepStrictEqual|isDeepEqual|deepEqual|deepStrictEqual|isEqual)$/]) MemberExpression[property.name='definition'][object.property.name='provenance']",
    message: pair,
  },
  {
    // `const {presentation, ...rest} = definition`: what of a definition affects extraction is the engine's
    // `extraction_definition`, which `engine.pair` applies.
    selector: "VariableDeclarator[init.name=/[dD]efinition$/] > ObjectPattern:has(Property[key.name='presentation']):has(RestElement)",
    message: `${pair} It ignores \`presentation\` itself.`,
  },
  {
    // `comparison.changes.length > 0`, `!comparison.changes.length`: expected variation alone is not a change.
    selector: `${decision} > MemberExpression[property.name='length']:matches(${comparisonChanges('object')})`,
    message: review,
  },
  {
    // `comparison.changes.filter(change => !variedWithin(change)).length ? … : 'nothing changed'`: a count of some
    // changes, decided on, is a review the engine owns.
    selector: `${decision} > ${filteredCount}`,
    message: review,
  },
  {
    // `const changed = comparison.changes.filter(change => change.status !== 'unchanged').length`: such a count is
    // made to be decided on or shown, wherever it goes next.
    selector: `VariableDeclarator > ${filteredCount}`,
    message: review,
  },
  {
    // `${comparison.changes.length} changes`, `<p>{comparison.changes.filter(…).length.toLocaleString()} changes</p>`:
    // a count of changes on screen is the review's, which leaves out expected variation and counts identity changes.
    selector: `${shown} > ${changeCount}, ${shown} > CallExpression > MemberExpression[property.name='toLocaleString'] > ${changeCount}`,
    message: review,
  },
  {
    // `comparison.changes.some(change => change.status !== 'unchanged')`: an identity change is reviewable too.
    selector: `CallExpression[callee.property.name=/^(some|every)$/]:matches(${comparisonChanges('callee.object')}) BinaryExpression[right.value='unchanged']`,
    message: review,
  },
]

/** The ESLint rule entry: `rules: {'no-restricted-syntax': engineContractsRule}`. */
export const engineContractsRule = ['error', ...engineContracts]
