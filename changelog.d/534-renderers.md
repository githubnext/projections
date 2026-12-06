---
section: renderers
---

- **Dependency injection wraps a container's wide layers into rows** (#534). A layer of more than twelve cards, such as a host's hundreds of framework registrations that nothing in the scanned code injects, was one row thousands of cards wide: a `--png` image of the whole container drew it as a strip 4,000 pixels wide and a few high, at a fifth of its size, with no card readable, and took over a minute to render. Such a layer now wraps into rows of at most six cards, as a graph's wide layers do; a layer of up to twelve keeps its one row, where its arrows route best. Arrows leaving a wrapped layer's upper rows can share a run in the gaps between the cards below them.
