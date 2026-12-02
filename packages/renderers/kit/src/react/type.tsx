// Text in the kit's type roles (`Text`, `typeRoleClass`) and the quiet text pieces (`Code`, `Slot`, `Tag`).
import type {ElementType, ReactNode} from 'react'
import {identifier as identifierAttributes} from '@githubnext/projections-renderer-sdk/presentation'
import {token, type FontSizeStep, type FontWeightStep} from '@githubnext/projections-renderer-sdk/protocol'
import {toneAttributes, type Tone} from '../tone.js'

const join = (...names: (string | false | undefined)[]) => names.filter(Boolean).join(' ')

/**
 * The kit's type roles: what a piece of text is, each with its size, weight, font and tone from the theme, so text
 * in every card reads the same way. `title` names a card; `heading` a section inside one, or a group's band; `kind`
 * is the muted word above a title ("Job", "Service"); `label` a key beside its value; `value` the body; `code` an
 * identifier, path or expression; `meta` a secondary fact ("40 min"); `figure` a number set in tabular figures.
 */
export type TypeRole = 'title' | 'heading' | 'kind' | 'label' | 'value' | 'code' | 'meta' | 'figure'

/** The class that sets a type role on any element (`pk-type-<role>`), for markup without the kit's `Text`. */
export const typeRoleClass = (role: TypeRole) => `pk-type-${role}`

/**
 * Text in the theme's type. Prefer a role (`variant`: `title`, `heading`, `kind`, `label`, `value`, `code`, `meta`,
 * `figure`; see `TypeRole`), which carries its size, weight, font and tone; `size` and `weight` are for the rare text
 * no role fits, and override the role's. `muted` and `subtle` are for secondary text. The kit's tones (`Tone`) say how
 * much the text asks for attention: `quiet` for a lesser item, `flag` for a domain flag that isn't a change (semibold,
 * whatever `weight` says). Change colors are never a tone (use the kit's status components).
 */
export function Text({
  children,
  variant,
  size,
  weight,
  tone = 'default',
  as: As = 'span',
}: {
  children: ReactNode
  variant?: TypeRole
  size?: FontSizeStep
  weight?: FontWeightStep
  tone?: Tone | 'muted' | 'subtle'
  as?: ElementType
}) {
  const color = tone === 'muted' ? token.color('fg-muted') : tone === 'subtle' ? token.color('fg-subtle') : undefined
  // Without a role, plain text is the body size at normal weight, as before roles.
  const fontSize = size ?? (variant === undefined ? 'md' : undefined)
  const fontWeight = weight ?? (variant === undefined ? 'normal' : undefined)
  return (
    <As
      className={variant === undefined ? 'pk-text' : `pk-text ${typeRoleClass(variant)}`}
      {...(variant === 'code' ? identifierAttributes : {})}
      {...toneAttributes(tone === 'muted' || tone === 'subtle' ? undefined : tone)}
      style={{
        ...(fontSize !== undefined ? {fontSize: token.fontSize(fontSize)} : {}),
        ...(tone === 'flag' || fontWeight === undefined ? {} : {fontWeight: token.fontWeight(fontWeight)}),
        ...(color ? {color} : {}),
      }}
    >
      {children}
    </As>
  )
}

/**
 * Code inside running text or a value: an expression, a path, a version. Set in the monospace font in the color of the
 * text around it, with no fill or edge, so it adds one treatment, not three. `Identifier` is the same for names.
 */
export function Code({children, className}: {children: ReactNode; className?: string}) {
  return (
    <code {...identifierAttributes} className={join('pk-code-inline', className)}>
      {children}
    </code>
  )
}

/**
 * A named blank in a template, such as a matrix value a run's name is spelled from (`Build on os`): its name as code,
 * muted, with no brackets or accent color. `title` says what fills it, for a pointer.
 */
export function Slot({children, title}: {children: ReactNode; title?: string}) {
  return (
    <code {...identifierAttributes} className="pk-slot" title={title}>
      {children}
    </code>
  )
}

/**
 * A quiet categorical label (a lifetime, a kind, a mode): a recessed fill with no edge, in the `label` role. Unlike a
 * `Chip` it isn't selectable and carries no change of its own; use it for a word that classifies the item around it.
 */
export function Tag({children, code = false, title}: {children: ReactNode; code?: boolean; title?: string}) {
  return (
    <span className="pk-tag pk-label" {...(code ? identifierAttributes : {})} title={title}>
      {children}
    </span>
  )
}
