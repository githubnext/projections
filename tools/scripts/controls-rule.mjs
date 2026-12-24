// A lint rule for controls in a still image (docs/guides/still-images.md, docs/maintainers/linting.md#rules-of-our-own).
// In a still (`RendererEnvironment.medium: 'static'`) nothing can be pressed, so a renderer's `<button onClick>` either
// is the kit's `Control`, which draws its still form there, or sits inside the SDK's `Interactive`, which does the same
// for a control of its own. An item drawn as its own button, which selects it, is the item, not a control: it says so
// with `data-entity-id`, `aria-pressed`, `data-projections-select` or spread selection attributes named for it
// (`{...selectControl(selected)}`, `{...select}`).

/** A JSX attribute's name, as written: `onClick`, `aria-pressed`. */
const attributeName = attribute => (attribute.type === 'JSXAttribute' ? String(attribute.name.name) : undefined)

/** An element's name, as written: `button`, `Interactive`, `kit.Interactive`'s `Interactive`. */
function elementName(name) {
  if (name.type === 'JSXIdentifier') return name.name
  if (name.type === 'JSXMemberExpression') return name.property.name
  return undefined
}

/**
 * Whether a spread attribute is named for selection: `{...selectControl(selected)}`, `{...useSelectControl()(selected)}`,
 * `{...select}`.
 */
function spreadsSelection(attribute) {
  if (attribute.type !== 'JSXSpreadAttribute') return false
  let spread = attribute.argument
  while (spread.type === 'CallExpression') spread = spread.callee
  return spread.type === 'Identifier' && /select/iu.test(spread.name)
}

/** The attributes that make a button an item: its entity, or a selection's pressed state. */
const itemAttributes = new Set(['data-entity-id', 'aria-pressed', 'data-projections-select'])

/** Whether the element is an item drawn as its own button, which a still shows as the item. */
function isItem(opening) {
  return opening.attributes.some(attribute => itemAttributes.has(attributeName(attribute) ?? '') || spreadsSelection(attribute))
}

/**
 * Whether a JSX element is inside an `Interactive` element's children. Inside a `still` prop (`Interactive`'s or
 * `Control`'s) it is the still form, which a still image draws: the element that owns that prop doesn't protect it, but
 * an `Interactive` around that element does.
 */
function insideInteractive(node) {
  let parent = node.parent
  while (parent) {
    if (parent.type === 'JSXElement' && elementName(parent.openingElement.name) === 'Interactive') return true
    // From the prop, past its JSXOpeningElement and the element that owns it.
    if (parent.type === 'JSXAttribute' && attributeName(parent) === 'still') parent = parent.parent.parent
    parent = parent.parent
  }
  return false
}

/** @type {import('eslint').Rule.RuleModule} */
const stillAware = {
  meta: {
    type: 'problem',
    docs: {description: "A button that acts is the kit's Control, or sits inside the SDK's Interactive"},
    messages: {
      bare: "This <button onClick> draws in a still image, where nothing can be pressed: use the kit's Control (with `still` for what it says), or wrap it in the SDK's Interactive. An item that selects itself spreads useSelectControl() instead (docs/guides/still-images.md).",
    },
    schema: [],
  },
  create(context) {
    return {
      JSXOpeningElement(opening) {
        if (opening.name.type !== 'JSXIdentifier' || opening.name.name !== 'button') return
        if (!opening.attributes.some(attribute => attributeName(attribute) === 'onClick')) return
        if (isItem(opening) || insideInteractive(opening.parent)) return
        context.report({node: opening, messageId: 'bare'})
      },
    }
  },
}

export const controlsPlugin = {rules: {'still-aware': stillAware}}
