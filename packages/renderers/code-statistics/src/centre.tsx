/** The longest count a donut's hole shows whole (`999,999`); a longer one shows compact (`1.2M`) at every size. */
const longest = 7

/**
 * The total in a donut's hole, in HTML over the drawing rather than SVG text in it, so it keeps the type scale's sizes
 * however small the stage draws the donut: SVG text would shrink with the view box, below the text floor. As the hole
 * narrows, the lines under the total (the noun, and in a comparison what it was) go first, then the total steps down
 * one size, then it shows compact (styles.css, by the donut's width). The whole count is always the summary bar's.
 */
export function DonutCentre({value, compact, label, was}: {value: string; compact: string; label: string; was?: string | undefined}) {
  // A count under a thousand is no longer than its compact form, so it stays whole.
  const whole = value.length <= longest
  const short = compact.length < value.length ? compact : value
  return (
    <div className="stat-centre" aria-hidden="true">
      {whole && short !== value ? (
        <>
          <span className="stat-centre-value stat-centre-whole">{value}</span>
          <span className="stat-centre-value stat-centre-compact">{short}</span>
        </>
      ) : (
        <span className="stat-centre-value">{whole ? value : short}</span>
      )}
      <span className="stat-centre-label">{label}</span>
      {was !== undefined && <span className="stat-centre-label stat-centre-was">{was}</span>}
    </div>
  )
}
