---
section: behaviour-changes
---

- **New `region-insets` renderer check** (#563). A change region whose text runs to several lines must keep at least 2px between its edge and its lines above and below, and 4px before them. A custom renderer that draws a changed row of several lines against its tint's edge now fails it; the kit's `RelationshipItem` passes.
