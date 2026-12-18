# Pixel tests

Playwright helpers (`@githubnext/projections-renderer-testing/playwright`) that
judge what a renderer paints from pictures of it rather than from its boxes:
rings, a label's optical alignment and rounded corners.
[Renderer testing](README.md) covers the checks and the rest of the helpers.

## Rings in pixels

`ringGeometry(frame, id, {focused?})` reads a unit's ring geometry (an HTML
unit's border box and radii, or an SVG unit's marked edge: of several marked
shapes, the one with the largest painted box, stroke included, so a straight
line outranks its arrowhead), and
`ringPixelReport(page, frame, geometry, {ring, clear, offset})` compares a
picture of the item with the ring shown and hidden (for example with the SDK's
`style[data-projections-rings]` disabled) along lines across every side and
corner: the ring must start where the item's painted edge starts (within 0.5 CSS
px plus half a device pixel; an SVG ring, the edge's own centered stroke, may
reach half its extra width further out), cover the whole edge band and show on
every line. Only what is drawn where the item's geometry puts its edge counts as
that edge, so neighbors, sub-pixel borders of zoomed-out items and labels drawn
over an outline aren't mistaken for it: a ring may break where the item's own
edge is hidden too (a side hidden at every line isn't measured), a dashed ring
may show only on some lines, and an item under 16 CSS px across (`tinyRingItem`)
need only be ringed. Use them for a renderer's own pixel tests; the harness runs
them for every built-in renderer and an adversarial fixture, and checks that a
ring inside or outside its item is still named.

## Optical alignment

`opticalInsets(page, {surface, ink})` measures how far a label's text (`ink`)
sits from the painted edge of the pill or chip behind it (`surface`, which may
match several elements painted as one, such as a fill and a hover tint), on each
side, in CSS px, from rendered pixels rather than box metrics: pictures with and
without the text give its glyphs' bounds, and without the surface's paint too,
the surface's; antialiased edges count for the part of them that is covered. To
align a pill optically, give it a label that starts with a capital E and ends
with a capital H and check that the space above the E, below it, left of its
stem and right of the H's right stem match. Take it at a device scale of 2 or
more, and divide by the drawing's own scale when it is zoomed or fitted.

## Corners in pixels

`cornerReport(page, target, {label, frame, contrast, minRatio, maxRatio})`
checks a bordered box's rounded corners in pictures of them: the border keeps
its thickness around each curve, within a quarter CSS px plus half a device
pixel of its sides (or between them, where the sides differ), no third color
shows in it and no paint shows outside the curve. That is what a filled band in
a rounded container breaks when it isn't concentric with it: a header, footer or
last changed row with square corners covers the inside of the border's curve,
and one with the container's own radius pokes out past it. Nested radii are the
container's less the inset. The `target` is a locator (an element's border box,
radii and solid borders, its solid outline where it has no border, or an SVG
`rect`'s stroked outline, read by `cornerBox`) or a `CornerBox` of your own. For
a frame its contents draw (a data table's scroll box, whose heading and rows
draw its lines), pass `frame`, the line's width; each corner is measured where
its sides are painted, since a browser may snap a border to whole pixels, and a
box taller than the view is scrolled for its top and then its bottom corners.
Dashed outlines and corners no larger than their border are skipped. Take the
page at a device scale of 2 or more; failing corners' pictures come back in
`pictures`, to attach.

By default a ray reads the border only where it contrasts with what it edges by
40 or more; pass `contrast` to read quieter borders (6 reads the divider on a
raised surface). `minRatio` judges each corner by its arc's mean thickness
instead of ray by ray: the arc must be at least that fraction of its thinner
side and at most `maxRatio` (1.6 by default) of its thicker one. That catches
the thinning a concentric fill still causes, where it dilutes the border's
antialiased pixels: the harness `frames` spec uses
`{contrast: 6, minRatio: 0.93}`.
