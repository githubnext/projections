// The kit's type roles, framework-free: the names and the class that sets one on any element.

/**
 * The kit's type roles: what a piece of text is, each with its size, weight, font and tone from the theme, so text
 * in every card reads the same way. `title` names a card; `heading` a section inside one, or a group's band; `kind`
 * is the muted word above a title ("Job", "Service"); `label` a key beside its value; `value` the body; `code` an
 * identifier, path or expression; `meta` a secondary fact ("40 min"); `figure` a number set in tabular figures.
 */
export type TypeRole = 'title' | 'heading' | 'kind' | 'label' | 'value' | 'code' | 'meta' | 'figure'

/** The class that sets a type role on any element (`pk-type-<role>`), for markup without the kit's `Text`. */
export const typeRoleClass = (role: TypeRole) => `pk-type-${role}`
