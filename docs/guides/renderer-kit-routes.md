# Renderer kit: routes and arrows

How the graph canvas routes relationships between cards and draws their arrows,
and the routing helpers a renderer that places its own cards uses. The canvas
itself is in [graph canvas and geometry](renderer-kit-graphs.md).

**Edge routing.** Across every graph view (graph, DAG, architecture,
infrastructure, dependencies) as well as dependency injection arrows and
database links, each relationship is **drafted as one clean S** (`sBend`): a
perpendicular stub leaves the source (at least `routeTail`, 8 units), a quarter
circle turns sideways, a straight run crosses the gap perpendicular to the
layers, a second quarter circle turns back, and a straight stub enters the
target perpendicular to its face, finishing with the arrowhead's lead-in
(`arrowHeadReach`). Joins are tangent-continuous, with one inflection and no
doubling back. `orthogonalSpline` builds every route: horizontal and vertical
runs joined by quarter turns of `routeRadius` (20), smaller only where a leg is
too short. Its one named exception is a sideways shift under two turns
(`2 × routeRadius`, decided by `isBriefShift`): a **brief S** (`briefSpline`),
two matching bends of one radius joined by a short slant of at most 10 units, no
longer than two turns along the route. Two quarter turns can't make so small a
shift at the standard radius without pinching into smaller turns, so don't
replace a brief S with two. Any other slant in a route is a defect, and
`link-shape` fails it. `sTurn` only computes one.

A route prefers to turn in the gap immediately after its source (its band to the
next layer) so edges leaving the same card in the same direction share a single
trunk before fanning out straight to their targets. If that band is blocked, it
tries the full span or uses `gappedBend` in the widest gap between
rows—whichever clears every card by at least 8 units. Its horizontal run stays
centered in the band, shifted only for track separation and only as far as both
turns keep their full radius. Only when no single S can reach the target does a
route fall back to ELK's orthogonal path around cards, drawn the same way
(`smoothRoute`); ELK keeps jogs spaced a full turn plus the arrowhead lead-in
from each layer so those turns keep the full radius as well.

Outgoing edges from a card share a single centered port on the exit face—unless
the card has just one outgoing edge whose target port sits directly across on
the exit face (clear of the corners), in which case it leaves straight across.
Incoming edges distribute evenly across the entry face (two enter at the thirds)
in the order of their source positions, inset at least `portInset` (16) from the
corners so arrowheads stay well separated; a lone incoming edge enters at the
center (`spreadPorts`, also used by dependency injection arrows and database
rows at up to `portSpacing` (16) apart to fan links cleanly around a row's
anchor).

When multiple runs would overlap in the same gap, `routeTracks` assigns separate
tracks `trackSpacing` (10) apart (`RouteOptions.track`), one trunk per track,
ordered to minimize crossings (between two edges heading the same way, the one
leaving later turns first) and kept clear of around-card routes. The default
layer gap is `layerGap` (64.5: one tail, two full turns, and the lead-in). If
tracks need more room, layout re-runs with the gap expanded by the deficit—up to
three times, or once for compound graphs (`GraphLayout.layerGap`)—preserving
card order and alignment. Transitions reuse the union's gap across every step
(`GraphLayoutOptions.layerGap`) so cards never jump between steps.

Converging routes are prevented from crossing: one turns earlier or later in its
band, shifts to a later gap, or routes around via a card corridor or ELK's
course. Corridor routes leaving one port the same way jog as one trunk, as
direct routes do, so routes drawn differently out of the same card keep tracks
of their own. Corridors are re-solved after sibling moves, crossing trunks swap
runs, and ports swap only as a last resort; routes leaving the same card never
cross either (`routesCross` and `routeCrossings` treat routes sharing a start or
end point as touching only there). A card with one incoming route that cannot
arrive straight takes it at the center. `GraphLayout.ports` stores each edge's
ports and, for a single S, its band and track (`RoutePorts`), while `tidyRoute`
strips floating-point slivers. Diff mode renders its union layout with the same
routing pipeline.

That polish has a budget for each pass (`passPolishSamples`): each routing pass
weighs routes against the others they may cross only until it has walked its own
budget of route samples testing for crossings. Around hubs hundreds of long
routes share, that work grows with the square of their routes; past its budget,
a pass leaves the rest of its routes as they are: routes it builds take one S
where it is clear and ELK's course elsewhere, and runs sharing a gap still take
tracks of their own in the rule's order. A pass that spends its budget never
starves the passes after it. Every route is still drawn, and ordinary graphs
stay well within every budget.

**Splines and transition morphing.** The spline utilities—`splinePath`,
`interpolateSpline`, `withSegments`, `followEndpoints`, `arrowEnding`,
`inwardNormal`, `sampleSpline`, `cubicPoint`, `lineSpline`, `joinSplines`,
`roundedSpline`, `inflections` (visible changes in turning direction), and
`largestTurn`—drive smooth per-frame edge routing. At every progress value, a
route that is a single S in both endpoints is recomputed live with `sBend`
between the moving cards, carrying its ports, band, and track along. Other
routes morph segment-by-segment by arc position while preserving tangent
continuity; if morphing would clip a card, wiggle, bend further than either
endpoint, or slant a straight run, the route crossfades out and in instead while
anchoring its tail stub and lead-in to its cards so their lengths never distort.
A route between still cards keeps one course that fits every layout. See
`drawnEdge`, `cardBox`.

**The round-card exception.** A relationship drawn at both ends of an animation
stays drawn in every frame, moving continuously from one route to the other, but
for one case: where its two layouts route it past a card both draw, on opposite
sides, it fades out on its old route and in on its new one, since any continuous
path from one side to the other would cross the card. The fades check
(`droppedEdges`, run by the harness's `fades.spec.ts` and the kit's
`scrubSuite`) recognizes the case itself, from the routes and cards at progress
0 and 1 (`passesRoundCard`: both routes run past the card from beyond one end of
it to beyond the other, on opposite sides). So such an arrow is never listed in
`known-fades.json`, and an entry it covers must come off the list. A route that
only nears a card isn't covered.

**Arrowheads.** Every kit renderer draws the same arrowhead via
`arrowHead(tip, direction)` and `arrowHeadStyle(color)`: an equilateral triangle
with gently rounded corners (`arrowHeadLength` 8.5 from tip to base,
`arrowHeadCornerRadius` 1.25, drawn as an inner outline with round joins so the
painted tip lands squarely on `tip`). The tip **touches** the outer edge of the
target card's painted border without overlapping it. Because kit cards stroke
their border centered on the box, the tip stops half a border width outside the
box (`cardBorderOutset`, passed to `arrowEnding(points, box, outset)`,
`drawnEdge(…, outset)`, and `boxEdge(…, outset)`, defaulting to the theme stroke
width). Thicker change borders are inset by the difference (`emphasisInset`) so
the border never expands into the arrowhead; `useBorderWidths(ref)` reads the
theme's `--stroke` and `--stroke-strong` widths. Renderers whose cards use an
outer ring pass that ring's width instead (for example, database tables pass the
strong ring width for changed tables in diff mode and zero for a removed table's
inset outline). In diff mode, an SVG item's strong change edge (`pk-diff-shape`)
is inset by `emphasisInset` the same way.

Each head points along the inward normal of the face it meets, and the shaft
stops at the center of the flat base after a collinear straight lead-in
(`arrowHeadLeadIn`, as long as the head itself); routes curve into that lead-in
via `arrowEnding`, never directly into the head, so no route bends right behind
its arrowhead. `GraphCanvas` layers shafts beneath cards and arrowheads in their
own top layer (`.graph-arrowheads` > `.graph-link-head[data-edge-key]` >
`.graph-arrowhead`, carrying `data-direction` and `data-base`) so tightly packed
cards never clip an arrowhead. Change emphasis is applied directly to the shaft
stroke and head fill, never as a duplicate line.

**Card-to-card arrows (`boxEdge`).** For renderers that position cards
themselves, `boxEdge` and `edgeArrowHeadLength` produce card-to-card arrows that
stop at the arrowhead base after the same straight lead-in, with
`EdgeArrowMarker` drawing the matching SVG marker. Downward arrows follow the
same S-bend discipline as graph routes: a single S turning in the gap below the
source (sharing a trunk with sibling arrows), or an S into the nearest clear
corridor between cards, straight down, and an S above the target. The result's
`turns` (and `boxEdgeTurn`) report the turn positions so a renderer can assign
tracks with `routeTracks` and re-route with `tracks`, just as dependency
injection's `routeLinks` does.

**Boundaries round cards.** A renderer that draws regions round its cards (a
dotted outline with a heading, say) passes them to `boxEdge` and `routeBoxEdge`
as `boundaries`, in an options object in place of `style`
(`boxEdge(from, to, obstacles, {style, ports, boundaries})`). Draw each with
`boundaryAround(members, {heading})`, which pads its cards by `boundaryPadding`
(room for an arrowhead, its lead-in and `boundaryGutter` inside the outline) and
reserves the heading's row above them, and returns the outline and heading boxes
to draw and to route by. Arrows then keep to them: they cross an outline only to
leave their source's boundaries or enter their target's, square to it and at
least `boundaryCornerClearance` from its corners; never run along an outline
within `boundaryGutter`; never cross a heading; and go round a boundary that
holds neither end. The renderer checks' `link-craft` measures the same rules in
the drawn document, for any renderer that marks its regions
`data-projections-surface="group"`.

**Gap centring.** Where an arrow runs through the gap between two boundaries'
facing outlines (`boundaryGaps`: one's right side and another's left, or one's
bottom and another's top, with nothing between them), the run lies on the gap's
centre line (`gapCenter`), as far from one outline as the other. Arrows drawn
together that share a gap would lie on one another there. `boxEdge` reports each
arrow's runs through gaps as `gaps`. Pass them to `gapLanes`, which spreads runs
that overlap along a gap evenly about its centre line, `trackSpacing` apart
(closer where the gap is narrower), ordered so their legs in and out cross each
other least. Then re-route each arrow with its lanes as `gapLanes`:

```ts
const gaps = boundaryGaps(boundaries)
const first = wires.map(w => boxEdge(w.from, w.to, obstacles, {ports: w.ports, boundaries}))
const lanes = gapLanes(first.map(edge => edge.gaps), gaps)
const edges = wires.map((w, i) => boxEdge(w.from, w.to, obstacles, {ports: w.ports, boundaries, gapLanes: lanes[i]}))
```

An arrow that drops down a gap onto a card below it should end on the gap's line
too, or it jogs once it leaves the gap. Ports are the renderer's to choose, so
`boxEdge` never moves one, and keeps the legs they fix: an arrow between ports
in line keeps its straight shaft through a gap, centred only by aligning its
ports. `gapAlignedPort(edge.gaps, target)` gives the point on the target's
facing side in line with the arrow's last run through a gap, where that line
meets the side at least `portInset` from its corners. Re-route with it as
`ports.end`, after the lanes:

```ts
const ends = edges.map((edge, i) => gapAlignedPort(edge.gaps, wires[i].to))
```
