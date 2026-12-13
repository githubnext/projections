---
section: behaviour-changes
---

- **`dashes-removed` fails a stroke that shows between a dashed edge's dashes** (#1038). The check now also fails an SVG shape whose dashes (longer than 2px) are drawn over another shape's stroke along the same outline, such as a card's plain border under its removed edge, unless that stroke fades out as the dashes fade in. A custom renderer that draws a kit card's surface under `CardChangeMarks` styles the surface's stroke with `plainBorderStyle(classification, emphasis)`; one that draws its own dashed edge leaves the stroke under it out, or fades it the same way.
