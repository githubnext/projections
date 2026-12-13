import {Fragment} from 'react'
import type {DetailsField, DetailsLine, DetailsSection} from '@githubnext/projections-renderer-sdk/protocol'
import {keyed, proseWordDiff} from '@githubnext/projections-renderer-sdk/presentation'
import {detailBlocks, detailChangeLabels, detailSigns} from '../../details/renderer.js'
import {Prose} from '../prose.js'
import {cn} from '../lib/utils.js'
import {heading, section} from './sections.js'
import {ValueChange} from './values.js'

/** The change hue of a line's text, and of its sign. */
const lineTone = {added: 'pj:text-added', removed: 'pj:text-removed pj:line-through', modified: 'pj:text-foreground'} as const
const signTone = {added: 'pj:text-added', removed: 'pj:text-removed', modified: 'pj:text-modified'} as const
const code = 'ph-code pj:font-mono pj:text-[0.92em]'

/**
 * A passage reworded, as a word diff of its two wordings (`proseWordDiff`): removed words struck in the removed hue,
 * added ones in the added hue (spaced from what they replace, `spaced`), inline code in the code font. Too long to compare, Before's passage then After's.
 */
function Reworded({before, after}: {before: string; after: string}) {
  const runs = proseWordDiff(before, after)
  if (!runs) {
    return (
      <>
        <del className="pj:rounded-sm pj:bg-removed-muted">
          <Prose>{before}</Prose>
        </del>{' '}
        <ins className="pj:rounded-sm pj:bg-added-muted pj:no-underline">
          <Prose>{after}</Prose>
        </ins>
      </>
    )
  }
  return (
    <span data-word-diff="">
      {keyed(runs, run => `${run.op}:${run.code ? 'code' : 'text'}:${run.text}`).map(([key, run]) => {
        const text = run.code ? <code className={code}>{run.text}</code> : run.text
        if (run.op === 'same') return <Fragment key={key}>{text}</Fragment>
        if (run.op === 'removed') {
          return (
            <del key={key} className="pj:rounded-sm pj:bg-removed-muted">
              <span className="pj:sr-only">was </span>
              {text}
            </del>
          )
        }
        return (
          <Fragment key={key}>
            {run.spaced && ' '}
            <ins className="pj:rounded-sm pj:bg-added-muted pj:no-underline">
              <span className="pj:sr-only">now </span>
              {text}
            </ins>
          </Fragment>
        )
      })}
    </span>
  )
}

/** One line of a list: its sign and hue when it changed, a rewording as a word diff of its two wordings. */
function Line({line}: {line: DetailsLine}) {
  const {change} = line
  return (
    <li className="ph-detail-line pj:flex pj:min-w-0 pj:gap-1.5" data-change={change}>
      <span aria-hidden="true" className={cn('pj:w-2 pj:shrink-0 pj:text-center', change ? signTone[change] : 'pj:text-muted-foreground')}>
        {change ? detailSigns[change] : '•'}
      </span>
      <span className={cn('pj:min-w-0 pj:break-words', change && lineTone[change])}>
        {change && <span className="pj:sr-only">{detailChangeLabels[change]}: </span>}
        {line.before === undefined ? <Prose>{line.text}</Prose> : <Reworded before={line.before} after={line.text} />}
      </span>
    </li>
  )
}

/** A named value: its label, and its value plain, or as the kit's value change when it changed. */
function Field({field}: {field: DetailsField}) {
  const mono = field.font === 'code'
  const sides = {
    added: {after: field.value},
    removed: {before: field.value},
    modified: {before: field.before, after: field.value},
  }
  return (
    <div className="ph-detail-field pj:flex pj:min-w-0 pj:flex-col pj:gap-0.5" data-change={field.change}>
      <dt className="pj:text-xs pj:text-muted-foreground">{field.label}</dt>
      <dd className="pj:min-w-0">
        {field.change ? (
          <ValueChange {...sides[field.change]} code={mono} />
        ) : (
          <span className={cn('pj:break-words pj:text-xs', mono && 'pj:font-mono')}>{field.value}</span>
        )}
      </dd>
    </div>
  )
}

/**
 * The renderer's own details of the selection (`ProjectionController.rendererDetails`), as card sections in the
 * host's design: each section's title as its heading, passages as paragraphs (a reworded one as a word diff), runs of
 * lines as a list with each changed line's sign and hue, and runs of fields as a list of names and values. Prose is the
 * protocol's (inline code in backticks), never HTML.
 */
export function RendererDetailSections({sections, id}: {sections: readonly DetailsSection[]; id: string}) {
  return keyed(sections, item => item.title ?? '').map(([key, part], index) => {
    const headingId = `${id}-renderer-${String(index)}`
    return (
      <section
        key={key}
        className={cn('ph-renderer-details', section)}
        data-renderer-details=""
        {...(part.title ? {'aria-labelledby': headingId} : {'aria-label': 'Details'})}
      >
        {part.title && (
          <h4 id={headingId} className={heading}>
            {part.title}
          </h4>
        )}
        {detailBlocks(part.items).map(block => {
          if (block.type === 'passage') {
            const {item} = block
            return (
              <p key={block.key} className="ph-detail-passage pj:min-w-0 pj:break-words pj:text-xs">
                {item.before === undefined ? <Prose>{item.text}</Prose> : <Reworded before={item.before} after={item.text} />}
              </p>
            )
          }
          if (block.type === 'lines') {
            return (
              <ul key={block.key} className="ph-detail-lines pj:flex pj:min-w-0 pj:flex-col pj:gap-1 pj:text-xs">
                {block.items.map((line, at) => (
                  <Line key={`${String(at)}:${line.text}`} line={line} />
                ))}
              </ul>
            )
          }
          return (
            <dl key={block.key} className="ph-detail-fields pj:flex pj:min-w-0 pj:flex-col pj:gap-1.5">
              {block.items.map((field, at) => (
                <Field key={`${String(at)}:${field.label}`} field={field} />
              ))}
            </dl>
          )
        })}
      </section>
    )
  })
}
