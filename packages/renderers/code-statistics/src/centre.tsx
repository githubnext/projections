/**
 * The total in a donut's hole, in HTML over the drawing rather than SVG text in it, so it keeps the type scale's sizes
 * however small the stage draws the donut: SVG text would shrink with the view box, below the text floor. When the
 * hole is too small for the lines under the total (the noun, and in a comparison what it was), they go first; then the
 * total steps down one size (styles.css, by the donut's width).
 */
export function DonutCentre({value, label, was}: {value: string; label: string; was?: string | undefined}) {
  return (
    <div className="stat-centre" aria-hidden="true">
      <span className="stat-centre-value">{value}</span>
      <span className="stat-centre-label">{label}</span>
      {was !== undefined && <span className="stat-centre-label stat-centre-was">{was}</span>}
    </div>
  )
}
