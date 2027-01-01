// What the kit-routing extractor reads of a drawn renderer document, in the page. Each function is passed to
// Playwright's `frame.evaluate`, so it is self-contained: it names nothing outside its own body.

/**
 * Every routed relationship the document draws (`data-projections-route`, the kit's route mark, which every renderer
 * that routes relationships puts on each one) with its course sampled every `spacing` layout units in the user units
 * of its outermost `<svg>`, its opacity (its own and every ancestor's in the document), and the graph canvas's edge
 * labels: those placed (`data-edge-label-of`, with their text, from the pill's title) and those left out (`data-edge-labels-hidden`).
 */
export function readDrawing(spacing) {
  const outermost = element => {
    let svg = element.ownerSVGElement
    while (svg?.ownerSVGElement) svg = svg.ownerSVGElement
    return svg
  }
  // Its own opacity and every ancestor's, HTML ones above its <svg> too: how present the page draws it.
  const opacity = element => {
    let value = 1
    for (let node = element; node; node = node.parentElement) value *= Number.parseFloat(getComputedStyle(node).opacity || '1')
    return value
  }
  const svgs = []
  const routes = [...document.querySelectorAll('[data-projections-route]')].flatMap(element => {
    const line = element.querySelector('[data-projections-edge="line"]') ?? element.querySelector('path')
    const svg = line && outermost(line)
    if (!line || !svg || typeof line.getTotalLength !== 'function') return []
    if (!svgs.includes(svg)) svgs.push(svg)
    const toSvg = svg
      .getScreenCTM()
      ?.inverse()
      .multiply(line.getScreenCTM() ?? new DOMMatrix())
    const total = line.getTotalLength()
    const count = Math.max(1, Math.ceil(total / spacing))
    const points = []
    for (let index = 0; index <= count; index++) {
      const at = line.getPointAtLength((total * index) / count)
      const point = toSvg ? new DOMPoint(at.x, at.y).matrixTransform(toSvg) : at
      points.push({x: point.x, y: point.y})
    }
    const attribute = name => element.getAttribute(name) ?? undefined
    return [
      {
        key: attribute('data-edge-key') ?? attribute('data-link-key') ?? attribute('data-entity-id') ?? '',
        relationship: attribute('data-entity-id'),
        from: attribute('data-from') ?? attribute('data-from-id'),
        to: attribute('data-to') ?? attribute('data-to-id'),
        mergedInto: attribute('data-merged-into'),
        drawing: svgs.indexOf(svg),
        opacity: opacity(element),
        points,
      },
    ]
  })
  // A pill's title is its label's whole text, as its tooltip reads it.
  const placed = [...document.querySelectorAll('[data-edge-label-of]')].map(element => ({
    key: element.getAttribute('data-edge-label-of') ?? '',
    text: (element.querySelector('title')?.textContent ?? element.textContent ?? '').replaceAll(/\s+/gu, ' ').trim(),
  }))
  const hidden = [...document.querySelectorAll('[data-edge-labels-hidden]')].flatMap(element =>
    (element.getAttribute('data-edge-labels-hidden') ?? '').split(' ').filter(Boolean),
  )
  // The cards drawn in full, in the same coordinates as the routes' points: what a route passes on one side or the other.
  const cards = [...document.querySelectorAll('.graph-node:not(.graph-group), .hierarchy-row')].flatMap(node => {
    const surface = node.querySelector('.node-surface') ?? node
    const svg = typeof surface.getBBox === 'function' ? outermost(surface) : undefined
    if (!svg || opacity(node) < 0.999) return []
    const box = surface.getBBox()
    const matrix = svg
      .getScreenCTM()
      ?.inverse()
      .multiply(surface.getScreenCTM() ?? new DOMMatrix())
    const corners = [new DOMPoint(box.x, box.y), new DOMPoint(box.x + box.width, box.y + box.height)].map(point =>
      matrix ? point.matrixTransform(matrix) : point,
    )
    const [a, b] = corners
    return [
      {
        id: node.getAttribute('data-entity-id') ?? node.getAttribute('data-graph-synthetic') ?? '',
        drawing: svgs.indexOf(svg),
        left: Math.min(a.x, b.x),
        top: Math.min(a.y, b.y),
        right: Math.max(a.x, b.x),
        bottom: Math.max(a.y, b.y),
      },
    ]
  })
  return {routes, placed, hidden, cards}
}

/** Each routed relationship's opacity, by key, as `readDrawing` reads it: what an animation frame is sampled for. */
export function readOpacities() {
  const opacities = {}
  for (const element of document.querySelectorAll('[data-projections-route]')) {
    const key =
      element.getAttribute('data-edge-key') ?? element.getAttribute('data-link-key') ?? element.getAttribute('data-entity-id') ?? ''
    let value = 1
    for (let node = element; node; node = node.parentElement) value *= Number.parseFloat(getComputedStyle(node).opacity || '1')
    opacities[key] = Math.max(opacities[key] ?? 0, value)
  }
  return opacities
}

/** How present the page draws an element: its own opacity and every ancestor's. For a frame, what it embeds is drawn so. */
export function presence(element) {
  let value = 1
  for (let node = element; node; node = node.parentElement) value *= Number.parseFloat(getComputedStyle(node).opacity || '1')
  return value
}

/**
 * Replaces the canvas's text measure with the kit's estimate outside a browser (`edgeLabelMetrics.advance` per
 * character), so a drawing places its labels as the kit would in Node. Only for comparing the two: an extraction always
 * measures text as the page draws it.
 */
export function estimateText(advance) {
  const measured = CanvasRenderingContext2D.prototype.measureText
  CanvasRenderingContext2D.prototype.measureText = function measureText(text) {
    const metrics = measured.call(this, text)
    return new Proxy(metrics, {get: (target, name) => (name === 'width' ? text.length * advance : Reflect.get(target, name))})
  }
}
