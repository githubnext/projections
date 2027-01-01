import {rendererProtocolVersion, type ComparisonPair} from '@githubnext/projections-host'
import {StatusItem} from '../shell/status-bar.js'
import {msPerSecond} from '../constants.js'

/** The status bar's items: the presented revisions, the comparator, the last extraction's time and the protocol. */
export function InspectorStatus({
  pair,
  before,
  after,
  labelOf,
  lastTiming,
}: {
  pair: ComparisonPair
  before: string
  after: string | undefined
  labelOf: (key: string | undefined) => string | undefined
  lastTiming: number | undefined
}) {
  const sole = after ? labelOf(after) : 'No extraction'
  return (
    <>
      <StatusItem data-pair="" title="The presented revisions">
        {pair.outcome.status === 'compared' ? (
          <>
            <b className="pj:font-semibold">A</b>&nbsp;{labelOf(before)} → <b className="pj:font-semibold">B</b>&nbsp;{labelOf(after)}
          </>
        ) : (
          sole
        )}
      </StatusItem>
      {pair.comparator && (
        <StatusItem data-comparator={pair.comparator.id} title={`Digest ${pair.comparator.digest}`}>
          {pair.comparator.id === 'default' ? 'Default comparator' : `Comparator ${pair.comparator.id}`}
        </StatusItem>
      )}
      {lastTiming !== undefined && (
        <StatusItem title="Time of the last extraction">Extracted in {(lastTiming / msPerSecond).toFixed(1)} s</StatusItem>
      )}
      <span className="pj:flex-1" />
      <StatusItem title="Renderer frame protocol version">Protocol v{rendererProtocolVersion}</StatusItem>
    </>
  )
}
