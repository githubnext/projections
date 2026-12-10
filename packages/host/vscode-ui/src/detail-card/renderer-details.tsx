import {Fragment} from 'react'
import {detailBlocks, detailChangeLabels, detailSigns} from '@githubnext/projections-host'
import type {DetailsField, DetailsLine, DetailsSection} from '@githubnext/projections-renderer-sdk/protocol'
import {keyed, proseWordDiff} from '@githubnext/projections-renderer-sdk/presentation'
import {Prose} from '../prose.js'
import {ValueChange} from './value-change.js'

/**
 * A passage reworded, as a word diff of its two wordings (`proseWordDiff`): removed words struck in the removed hue,
 * added ones in the added hue (spaced from what they replace, `spaced`), inline code in the code font. Too long to compare, Before's passage then After's.
 */
function Reworded({before, after}: {before: string; after: string}) {
  const runs = proseWordDiff(before, after)
  if (!runs) {
    return (
      <span className="phv-detail-diff">
        <del>
          <Prose>{before}</Prose>
        </del>{' '}
        <ins>
          <Prose>{after}</Prose>
        </ins>
      </span>
    )
  }
  return (
    <span className="phv-detail-diff" data-word-diff="">
      {keyed(runs, run => `${run.op}:${run.code ? 'code' : 'text'}:${run.text}`).map(([key, run]) => {
        const text = run.code ? <code className="phv-code">{run.text}</code> : run.text
        if (run.op === 'same') return <Fragment key={key}>{text}</Fragment>
        if (run.op === 'removed') {
          return (
            <del key={key}>
              <span className="phv-visually-hidden">was </span>
              {text}
            </del>
          )
        }
        return (
          <Fragment key={key}>
            {run.spaced && ' '}
            <ins>
              <span className="phv-visually-hidden">now </span>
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
    <li className="phv-detail-line" data-change={change}>
      <span aria-hidden="true" className="phv-detail-sign">
        {change ? detailSigns[change] : '•'}
      </span>
      <span className="phv-detail-line-text">
        {change && <span className="phv-visually-hidden">{detailChangeLabels[change]}: </span>}
        {line.before === undefined ? <Prose>{line.text}</Prose> : <Reworded before={line.before} after={line.text} />}
      </span>
    </li>
  )
}

/** A named value: its label, and its value plain, or as the kit's value change when it changed. */
function Field({field}: {field: DetailsField}) {
  const code = field.font === 'code'
  const sides = {
    added: {after: field.value},
    removed: {before: field.value},
    modified: {before: field.before, after: field.value},
  }
  return (
    <div className="phv-detail-field" data-change={field.change}>
      <dt className="phv-muted">{field.label}</dt>
      <dd>
        {field.change ? (
          <ValueChange {...sides[field.change]} code={code} />
        ) : (
          <span className="phv-value" data-font={code ? undefined : 'text'}>
            {field.value}
          </span>
        )}
      </dd>
    </div>
  )
}

/**
 * The renderer's own details of the selection (`ProjectionController.rendererDetails`), as detail sections drawn as VS
 * Code draws them: each section's title as its heading, passages as paragraphs (a reworded one as a word diff), runs of
 * lines as a list with each changed line's sign and hue, and runs of fields as a list of names and values. Prose is the
 * protocol's (inline code in backticks), never HTML.
 */
export function RendererDetailSections({sections, id}: {sections: readonly DetailsSection[]; id: string}) {
  return keyed(sections, item => item.title ?? '').map(([key, part], index) => {
    const headingId = `${id}-renderer-${String(index)}`
    return (
      <section
        key={key}
        className="phv-detail-section phv-renderer-details"
        data-renderer-details=""
        {...(part.title ? {'aria-labelledby': headingId} : {'aria-label': 'Details'})}
      >
        {part.title && (
          <h4 id={headingId} className="phv-detail-heading">
            {part.title}
          </h4>
        )}
        {detailBlocks(part.items).map(block => {
          if (block.type === 'passage') {
            const {item} = block
            return (
              <p key={block.key} className="phv-detail-passage">
                {item.before === undefined ? <Prose>{item.text}</Prose> : <Reworded before={item.before} after={item.text} />}
              </p>
            )
          }
          if (block.type === 'lines') {
            return (
              <ul key={block.key} className="phv-detail-lines">
                {block.items.map((line, at) => (
                  <Line key={`${String(at)}:${line.text}`} line={line} />
                ))}
              </ul>
            )
          }
          return (
            <dl key={block.key} className="phv-detail-fields">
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
