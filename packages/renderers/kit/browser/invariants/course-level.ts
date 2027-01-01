/** A point of a route's course, in CSS pixels. */
export interface CoursePoint {
  x: number
  y: number
}

/**
 * The points of `course` level with the span from `low` to `high` along `axis`: those inside it, and where each step of
 * the course crosses either end of it, so a sparse course that cuts across the span between its points is still read
 * there.
 */
export function levelWith(course: readonly CoursePoint[], axis: 'x' | 'y', low: number, high: number): CoursePoint[] {
  const across = axis === 'x' ? 'y' : 'x'
  const place = (value: number, at: number): CoursePoint => (axis === 'x' ? {x: value, y: at} : {x: at, y: value})
  const crossings = course.slice(1).flatMap((point, index) => {
    const previous = course[index] ?? point
    return [low, high].flatMap(end => {
      const [from, to] = [previous[axis] - end, point[axis] - end]
      if (from * to >= 0) return []
      return [place(end, previous[across] + ((point[across] - previous[across]) * from) / (from - to))]
    })
  })
  return [...course.filter(point => point[axis] >= low && point[axis] <= high), ...crossings]
}
