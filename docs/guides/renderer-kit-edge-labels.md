# Renderer kit: edge labels

Relationships carry no labels by default: what one is is usually implied by the
cards it joins, its color or the one kind the drawing has. The graph canvas
labels them by one rule, `kindsAmbiguous`: only where relationships of more than
one kind join two cards one way (an Aspire front end that both references and
waits for its API), whose arrows alone would say nothing of which is which. It
counts the kinds as drawn: the diff draws both revisions, and an animated
comparison only what is shown in the frame, so a wait that arrives later labels
its pair as it arrives, and a pair joined by one kind at an end has no label
there.

**One arrow, one pill.** Relationships of such a pair that changed alike are
drawn as one arrow, running between their routes (weighted by how present each
is), with one pill naming each kind once (`references · waits for`,
`edgeLabels`). The arrow is as present as its most present relationship and as
highlighted as its most highlighted, so it lights up in each relationship's
comparison step; each kind's words take their change hue as strongly as their
own relationship is highlighted, and stay muted where the host turns change
highlighting off. Those that changed differently (an unchanged reference beside
a removed wait) keep an arrow each, each labelled with its kind, so neither
takes the other's change. Every pill of a pair is as present as the pair's least
present relationship, so it fades in and out with the ambiguity.

**Each relationship stays itself.** Every relationship an arrow draws keeps its
own element on the arrow (`data-merged-into`, under it), so its selection, hover
ring and annotations find it. Inspecting the arrow lists its relationships in
the footer strip, and choosing one selects it. Pills take no pointer events: a
click or hover on one reaches the arrow under it. The host's filter and find
keep the arrow, and its pill, while any of its relationships matches
(`data-entity-aliases`).

**Words.** The words are the kind's `label` in the `relationshipKinds` of a
vocabulary the extraction declares (`declaredKindLabels`, from
`@githubnext/projections-schemas`), never words made from the kind's identifier;
a pair a kind of which no vocabulary names keeps an arrow each and no label.

**A pill covers only its own arrow.** Every pill has a background: its arrow's
own color mixed into the stage, with a 1 px border a little stronger, the words
in their change hue. On a light pill a quarter of the text color goes into that
hue (`--pk-edge-label-word-share`), so the words keep 4.5:1 on a ground tinted
with their own color; a dark pill's tint is subdued enough for the full hue. A
pill may lie on the arrow it names, never on another arrow or a card, so where
it sits says which arrow it labels.

**Placement.** `placeEdgeLabels` first puts the pill on its route's longest
straight run (`straightRuns`), sliding along it and then trying shorter runs,
then points along its curve from the middle out, each far enough from the
route's ends. A pill keeps `edgeLabelMetrics.gap` from every card and every
other pill, covers no other relationship's line and never crosses a boundary's
outline. A label with no such place gets a second try, against every pill
already placed, so it never pushes one out: centered anywhere on its own arrow,
however far past a short run, clear of the arrow's ends; then hung from a steep
stretch of it with its first letter on the line (`hangShift`), its border kept
off every other line (`edgeLabelMetrics.borderClearance`). Its text is measured
as drawn. A pill is never shrunk: with no place in either try it is left out,
and its relationships keep their own routes, the other pills placed again
against them (`labelLinks`); a note under the drawing counts it, and each
arrow's tooltip names its kind. While animated, a label with no room at either
end of the transition is left out throughout, and one hung at either end hangs
throughout, so it doesn't appear and vanish, or flip between centered and hung,
as cards reflow. A move between views carries each pill along its arrow, and how
far it hangs, from where it was to where it lands. Placement is in layout units,
so a phone-width frame draws the same labels, scaled with the drawing.
