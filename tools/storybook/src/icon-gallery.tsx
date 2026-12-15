// The icon stories' gallery: each icon drawn by the renderer kit (`Icon`, and `SvgIcon` in an SVG card's status line) and
// by the host's summary bar, at text sizes and large, in panels that each carry one host theme's real tokens.
import {Fragment, useInsertionEffect, useMemo, type CSSProperties, type ReactNode} from 'react'
import {
  themeStyle,
  type ProjectionController,
  type RendererTheme,
  type SummaryFactTone,
  type SummaryFigure,
} from '@githubnext/projections-host'
import {svgStatusWidth, type ChangeClassification, type StatusPart} from '@githubnext/projections-renderer-kit'
import {Icon, SvgChangeStatus, SvgIcon} from '@githubnext/projections-renderer-kit/react'
import {iconVariants, variantIconNames} from '@githubnext/projections-renderer-sdk/protocol'
import type {IconEntry, IconGroup} from './icon-vocabulary.js'
import {IconStyles} from './icon-styles.js'
import {cardStatusLine, galleryColumns, iconSizes, variantSizes, variantSvgSize} from './constants.js'

const noop = () => undefined

export {iconSizes} from './constants.js'

export interface IconPanel {
  id: string
  title: string
  /** The host's theme, as its view root applies it (`themeStyle`). */
  theme: RendererTheme
  /** The host UI's own root around the panel, in the theme's mode. */
  frame: (content: ReactNode) => ReactNode
}

/** The host's summary bar component (the default UI's or the VS Code UI's). */
export type SummaryBarComponent = (props: {projection: ProjectionController; className?: string}) => ReactNode

const tones: Partial<Record<ChangeClassification, SummaryFactTone>> = {added: 'added', removed: 'removed', modified: 'modified'}

type SummaryState = Pick<
  ProjectionController,
  | 'summary'
  | 'comparing'
  | 'variation'
  | 'summaryFilter'
  | 'setSummaryFilter'
  | 'variedOnly'
  | 'setVariedOnly'
  | 'regeneratedOnly'
  | 'setRegeneratedOnly'
  | 'reducedMotion'
>

/** What the summary bar reads of a projection, with one fact: the icon and two of its word, in its change's tone. */
function summaryOf(entry: IconEntry): ProjectionController {
  const word = entry.label.toLowerCase()
  const figure: SummaryFigure = {
    type: 'fact',
    key: `fact:${entry.name}:${entry.label}`,
    noun: entry.noun ?? {singular: word, plural: word},
    kinds: [],
    count: 2,
    added: 0,
    removed: 0,
    modified: 0,
    icon: entry.name,
    tone: tones[entry.status] ?? 'neutral',
  }
  const state: SummaryState = {
    summary: [figure],
    comparing: false,
    variation: undefined,
    summaryFilter: null,
    setSummaryFilter: noop,
    variedOnly: false,
    setVariedOnly: noop,
    regeneratedOnly: false,
    setRegeneratedOnly: noop,
    reducedMotion: true,
  }
  return state as ProjectionController
}

/** The kit's root, as `mountRenderer` creates it in a renderer frame: its aliases of the theme tokens and its type. */
const Kit = ({children}: {children: ReactNode}) => <div className="pk sb-icon-kit">{children}</div>

/** The status line of an SVG card (`SvgChangeStatus`), worded with the icon's part. */
function CardStatus({part}: {part: StatusPart}) {
  const width = Math.ceil(svgStatusWidth([part])) + cardStatusLine.padding
  return (
    <svg
      className="sb-icon-card"
      width={width}
      height={cardStatusLine.height}
      viewBox={`0 0 ${width} ${cardStatusLine.height}`}
      aria-hidden="true"
    >
      <SvgChangeStatus change={{status: 'unchanged'}} emphasis={1} x={0} y={cardStatusLine.baseline} parts={[part]} />
    </svg>
  )
}

function IconRow({entry, SummaryBar}: {entry: IconEntry; SummaryBar: SummaryBarComponent}) {
  const part: StatusPart = {status: entry.status, glyph: '', icon: entry.name, label: entry.label}
  const projection = useMemo(() => summaryOf(entry), [entry])
  return (
    <tr data-gallery-icon={entry.name} data-gallery-status={entry.status}>
      <th scope="row">
        <code>{entry.name}</code>
      </th>
      {iconSizes.map(size => (
        <td key={size} className="sb-icon-size">
          <Kit>
            <span className={`pk-status-part ${entry.status}`} style={{fontSize: size}} data-gallery-size={size}>
              <Icon name={entry.name} />
            </span>
          </Kit>
        </td>
      ))}
      <td>
        {/* A card's status footer, as the kit's ChangeFooter draws one part. */}
        <Kit>
          <div className="pk-change-footer">
            <span className="pk-status-text">
              <span className={`pk-status-part ${entry.status}`} data-change-status={entry.status}>
                <Icon name={entry.name} />
                <span className="pk-status-word">{entry.label}</span>
              </span>
            </span>
          </div>
        </Kit>
      </td>
      <td>
        <Kit>
          <CardStatus part={part} />
        </Kit>
      </td>
      <td>
        <SummaryBar projection={projection} className="sb-icon-summary" />
      </td>
    </tr>
  )
}

function IconTable({group, SummaryBar}: {group: IconGroup; SummaryBar: SummaryBarComponent}) {
  return (
    <table className="sb-icon-table" data-gallery-group={group.title}>
      <caption>{group.title}</caption>
      {/* Minimum widths, so the columns of a panel's tables line up unless a word is longer. */}
      <colgroup>
        <col style={{width: galleryColumns.icon}} />
        {iconSizes.map(size => (
          <col key={size} style={{width: size + galleryColumns.sizePadding}} />
        ))}
        <col style={{width: galleryColumns.cardFooter}} />
        <col style={{width: galleryColumns.svgCard}} />
        <col style={{width: galleryColumns.summaryBar}} />
      </colgroup>
      <thead>
        <tr>
          <th scope="col">Icon</th>
          {iconSizes.map(size => (
            <th key={size} scope="col">
              {size}px
            </th>
          ))}
          <th scope="col">Card footer</th>
          <th scope="col">SVG card</th>
          <th scope="col">Summary bar</th>
        </tr>
      </thead>
      <tbody>
        {group.icons.map(entry => (
          <IconRow key={`${entry.name}:${entry.label}`} entry={entry} SummaryBar={SummaryBar} />
        ))}
      </tbody>
    </table>
  )
}

/**
 * The panels' icon tokens on the document root, where a renderer frame has them (the SDK applies its theme to
 * `<html>`) and where the kit's `SvgIcon` resolves them, set before the gallery mounts and removed after. Every
 * panel of a host has the same icons; the colors stay on each panel.
 */
function RootIconTokens({theme, children}: {theme: RendererTheme; children: ReactNode}) {
  // Inserted as styles are, before any layout effect: the kit's `SvgIcon` reads its icon's tokens as it mounts.
  useInsertionEffect(() => {
    const root = document.documentElement
    const icons = Object.entries(theme.tokens).filter(([name]) => name.startsWith('icon-'))
    for (const [name, value] of icons) root.style.setProperty(`--projections-${name}`, value)
    return () => {
      for (const [name] of icons) root.style.removeProperty(`--projections-${name}`)
    }
  }, [theme])
  return children
}

/** Every icon of `groups` in each panel's theme. */
export function IconGallery({groups, panels, SummaryBar}: {groups: IconGroup[]; panels: IconPanel[]; SummaryBar: SummaryBarComponent}) {
  return (
    <IconStyles>
      <RootIconTokens theme={panels[0]!.theme}>
        <div className="sb-icon-panels">
          {panels.map(panel => (
            <Fragment key={panel.id}>
              {panel.frame(
                <section className="sb-icon-panel" style={themeStyle(panel.theme) as CSSProperties} data-icon-panel={panel.id}>
                  <h2>{panel.title}</h2>
                  {groups.map(group => (
                    <IconTable key={group.title} group={group} SummaryBar={SummaryBar} />
                  ))}
                </section>,
              )}
            </Fragment>
          ))}
        </div>
      </RootIconTokens>
    </IconStyles>
  )
}

/**
 * Every icon the SDK draws in variants (`variantIconNames`), in each variant (`iconVariants`: filled, outline and
 * bare), by the kit's `Icon` (a CSS mask) at each of `variantSizes` and by its `SvgIcon` (an SVG mask), in each
 * panel's theme. Generated from the SDK's lists, so an icon added without its variants shows here as missing.
 */
export function IconVariantGallery({panels}: {panels: IconPanel[]}) {
  const [first] = panels
  if (!first) return null
  return (
    <IconStyles>
      <RootIconTokens theme={first.theme}>
        <div className="sb-icon-panels">
          {panels.map(panel => (
            <Fragment key={panel.id}>
              {panel.frame(
                <section className="sb-icon-panel" style={themeStyle(panel.theme) as CSSProperties} data-icon-panel={panel.id}>
                  <h2>{panel.title}</h2>
                  <table className="sb-icon-table">
                    <thead>
                      <tr>
                        <th scope="col">Icon</th>
                        {iconVariants.map(variant => (
                          <th key={variant} scope="colgroup" colSpan={variantSizes.length + 1}>
                            {variant}
                          </th>
                        ))}
                      </tr>
                    </thead>
                    <tbody>
                      {variantIconNames.map(name => (
                        <tr key={name} data-gallery-icon={name}>
                          <th scope="row">
                            <code>{name}</code>
                          </th>
                          {iconVariants.map(variant => (
                            <Fragment key={variant}>
                              {variantSizes.map(size => (
                                <td key={size} className="sb-icon-size" data-gallery-variant={variant} data-gallery-size={size}>
                                  <Kit>
                                    <span style={{fontSize: size}}>
                                      <Icon name={name} variant={variant} />
                                    </span>
                                  </Kit>
                                </td>
                              ))}
                              <td data-gallery-variant={variant} data-gallery-size="svg">
                                <Kit>
                                  <svg className="sb-icon-card" width={variantSvgSize} height={variantSvgSize} aria-hidden="true">
                                    <SvgIcon name={name} variant={variant} x={0} y={0} size={variantSvgSize} />
                                  </svg>
                                </Kit>
                              </td>
                            </Fragment>
                          ))}
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </section>,
              )}
            </Fragment>
          ))}
        </div>
      </RootIconTokens>
    </IconStyles>
  )
}
